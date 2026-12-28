//! The fonts on this PC, and which of them the buttons use.

use crate::window;
use avrojoy_text::codes::{Kind, kind};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::process::Command;
use windows::Win32::Foundation::{LPARAM, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontIndirectW, DEFAULT_CHARSET, DeleteDC, DeleteObject, ENUMLOGFONTEXW, EnumFontFamiliesExW, GGI_MARK_NONEXISTING_GLYPHS,
    GetGlyphIndicesW, GetOutlineTextMetricsW, HDC, LOGFONTW, OUTLINETEXTMETRICW, SelectObject, TEXTMETRICW,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW};
use windows::core::{HSTRING, PCWSTR};

pub const SETTINGS: &str = r"Software\Avrojoy\Word";

/// Fonts that are on the PC, the best one first.
pub fn choices(wanted: Kind) -> Vec<String> {
    let first: &[&str] = match wanted {
        Kind::Unicode => &["SutonnyOMJ", "Kalpurush", "Nikosh", "SolaimanLipi", "Siyam Rupali"],
        Kind::Bijoy => &["SutonnyMJ"],
    };
    // These draw English as well, so `kind` leaves them out. Every Windows has one of them.
    let both = |f: &String| wanted == Kind::Unicode && matches!(f.as_str(), "Nirmala UI" | "Vrinda" | "Shonar Bangla");
    let mut found: Vec<String> = families("").into_iter().filter(|f| kind(f) == Some(wanted) || both(f)).collect();
    found.sort_by_key(|f| (both(f), first.iter().position(|x| x == f).unwrap_or(first.len()), f.clone()));
    found.dedup();
    if found.is_empty() {
        found.push(first[0].to_string());
    }
    found
}

fn setting(wanted: Kind) -> PCWSTR {
    match wanted {
        Kind::Unicode => windows::core::w!("BanglaFont"),
        Kind::Bijoy => windows::core::w!("BijoyFont"),
    }
}

fn saved(name: PCWSTR) -> Option<String> {
    let mut text = [0u16; 64];
    let mut size = std::mem::size_of_val(&text) as u32;
    let key = HSTRING::from(SETTINGS);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
    (read == WIN32_ERROR(0)).then(|| String::from_utf16_lossy(&text).trim_end_matches('\0').to_string())
}

fn save(name: PCWSTR, text: &str) {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let key = HSTRING::from(SETTINGS);
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_SZ.0, Some(text.as_ptr().cast()), text.len() as u32 * 2) };
}

/// The font chosen in the ribbon, or the best one.
pub fn chosen(wanted: Kind) -> String {
    let mut all = choices(wanted);
    saved(setting(wanted)).filter(|font| all.contains(font)).unwrap_or_else(|| all.swap_remove(0))
}

pub fn choose(wanted: Kind, font: &str) {
    save(setting(wanted), font);
}

const WHEN_OPENED: PCWSTR = windows::core::w!("CheckWhenOpened");

/// Look at the fonts of every file that is opened? Yes, until the person says no.
pub fn when_opened() -> bool {
    saved(WHEN_OPENED).as_deref() != Some("no")
}

pub fn set_when_opened(on: bool) {
    save(WHEN_OPENED, if on { "yes" } else { "no" });
}

/// The fonts that came with Avrojoy and can be added.
pub fn packed() -> Vec<String> {
    let file = window::own_file().and_then(|own| File::open(own.with_file_name("fonts.pack")).ok());
    file.map(|f| families_in(BufReader::new(f))).unwrap_or_default()
}

/// The families in the list at the start of `fonts.pack`, as tools/setup.py writes it.
fn families_in(list: impl BufRead) -> Vec<String> {
    let mut lines = list.lines().map_while(Result::ok);
    if lines.next().as_deref() != Some("AVROJOY FONTS 1") {
        return Vec::new();
    }
    let family = |line: String| match line.split('\t').collect::<Vec<_>>()[..] {
        ["unicode" | "bijoy", family, ..] => Some(family.to_string()),
        _ => None,
    };
    let mut out: Vec<String> = lines.take_while(|l| !l.is_empty()).filter_map(family).collect();
    out.dedup();
    out
}

/// Adds fonts that came with Avrojoy. Returns those that are still not there.
pub fn install<'a>(names: &[&'a str]) -> Vec<&'a str> {
    if let Some(own) = window::own_file() {
        let _ = Command::new(own.with_file_name("avrojoy.exe")).args(["--install-fonts", &names.join("|")]).status();
    }
    names.iter().copied().filter(|f| !installed(f)).collect()
}

pub fn installed(font: &str) -> bool {
    !families(font).is_empty()
}

/// Names of the font families on the PC; with a name, only that one.
fn families(name: &str) -> Vec<String> {
    unsafe extern "system" fn one(font: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, out: LPARAM) -> i32 {
        let font = unsafe { &(*font.cast::<ENUMLOGFONTEXW>()).elfLogFont.lfFaceName };
        let name = String::from_utf16_lossy(font);
        let name = name.split('\0').next().unwrap_or_default();
        if !name.starts_with('@') {
            unsafe { &mut *(out.0 as *mut Vec<String>) }.push(name.to_string());
        }
        1
    }
    let mut out: Vec<String> = Vec::new();
    let font = logfont(name);
    with_dc(|dc| unsafe { EnumFontFamiliesExW(dc, &font, Some(one), LPARAM(&raw mut out as isize), 0) });
    out
}

fn logfont(name: &str) -> LOGFONTW {
    let mut font = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (to, from) in font.lfFaceName[..31].iter_mut().zip(name.encode_utf16()) {
        *to = from;
    }
    font
}

fn with_dc<T>(work: impl FnOnce(HDC) -> T) -> T {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let out = work(dc);
        let _ = DeleteDC(dc);
        out
    }
}

fn with_font<T>(font: &LOGFONTW, work: impl FnOnce(HDC) -> T) -> T {
    with_dc(|dc| unsafe {
        let font = CreateFontIndirectW(font);
        let old = SelectObject(dc, font.into());
        let out = work(dc);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        out
    })
}

/// Can text in this font show Bangla? True when that cannot be found out.
pub fn draws_bangla(font: &str) -> bool {
    match kind(font) {
        Some(kind) => kind == Kind::Unicode,
        None if !installed(font) => true,
        None => with_font(&logfont(font), |dc| {
            let mut glyph = 0u16;
            unsafe { GetGlyphIndicesW(dc, windows::core::w!("ক"), 1, &mut glyph, GGI_MARK_NONEXISTING_GLYPHS) };
            glyph != 0xFFFF
        }),
    }
}

/// Word puts these inside a file, but on a PC without them it draws with another font all the same. Tried with Word 2021.
fn ignored_inside(font: &str) -> bool {
    font.to_lowercase().starts_with("nikosh")
}

/// Does the font work from inside a file, and does its maker allow that in all four styles?
pub fn may_travel(font: &str) -> bool {
    installed(font)
        && !ignored_inside(font)
        && [(400, 0), (700, 0), (400, 1), (700, 1)].into_iter().all(|(weight, italic)| {
            with_font(&LOGFONTW { lfWeight: weight, lfItalic: italic, ..logfont(font) }, |dc| {
                let mut about = OUTLINETEXTMETRICW::default();
                let size = std::mem::size_of_val(&about) as u32;
                unsafe { GetOutlineTextMetricsW(dc, size, Some(&mut about)) != 0 && about.otmfsType & 2 == 0 }
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_fonts_that_came_with_avrojoy() {
        let list = b"AVROJOY FONTS 1\nunicode\tNikosh\tNikosh.ttf\t9\t5\nunicode\tNikosh\tNikoshBold.ttf\t9\t5\nbijoy\tSutonnyMJ\tS.ttf\t9\t5\ntext\t\tLicences.txt\t9\t5\n\n\xff\xfe\n";
        assert_eq!(families_in(&list[..]), ["Nikosh", "SutonnyMJ"]);
        assert!(families_in(&b"something else\nunicode\tNikosh\ta\t1\t1\n\n"[..]).is_empty());
    }

    #[test]
    fn asks_windows_about_fonts() {
        assert!(installed("Arial") && !installed("No Such Font"));
        assert!(draws_bangla("Nirmala UI") && !draws_bangla("Arial") && !draws_bangla("SutonnyMJ") && draws_bangla("No Such Font"));
        assert!(may_travel("Arial") && !may_travel("No Such Font"));
        assert!(ignored_inside("Nikosh") && ignored_inside("nikoshBAN") && !ignored_inside("Kalpurush"));
        let all = choices(Kind::Unicode);
        assert!(all.contains(&"Nirmala UI".to_string()) && !all.contains(&"Arial".to_string()), "{all:?}");
        assert_eq!(choices(Kind::Bijoy)[0], "SutonnyMJ");
    }
}
