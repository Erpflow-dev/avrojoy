//! The fonts on this PC, and which of them the buttons use.

use avrojoy_text::codes::{Kind, kind};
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

/// The font chosen in the ribbon, or the best one.
pub fn chosen(wanted: Kind) -> String {
    let mut text = [0u16; 64];
    let mut size = std::mem::size_of_val(&text) as u32;
    let key = HSTRING::from(SETTINGS);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, setting(wanted), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
    let saved = String::from_utf16_lossy(&text).trim_end_matches('\0').to_string();
    let mut all = choices(wanted);
    if read == WIN32_ERROR(0) && all.contains(&saved) { saved } else { all.swap_remove(0) }
}

pub fn choose(wanted: Kind, font: &str) {
    let text: Vec<u16> = font.encode_utf16().chain([0]).collect();
    let key = HSTRING::from(SETTINGS);
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, setting(wanted), REG_SZ.0, Some(text.as_ptr().cast()), text.len() as u32 * 2) };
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

/// Does the maker allow the font inside a file, in all four styles?
pub fn may_travel(font: &str) -> bool {
    installed(font)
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
    fn asks_windows_about_fonts() {
        assert!(installed("Arial") && !installed("No Such Font"));
        assert!(draws_bangla("Nirmala UI") && !draws_bangla("Arial") && !draws_bangla("SutonnyMJ") && draws_bangla("No Such Font"));
        assert!(may_travel("Arial") && !may_travel("No Such Font"));
        let all = choices(Kind::Unicode);
        assert!(all.contains(&"Nirmala UI".to_string()) && !all.contains(&"Arial".to_string()), "{all:?}");
        assert_eq!(choices(Kind::Bijoy)[0], "SutonnyMJ");
    }
}
