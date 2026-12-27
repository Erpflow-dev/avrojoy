//! Bangla fonts: is one there, how does it look, add it, remove it.
//! Ours are recognised by their names, so fonts that were on the PC before are never touched.

use crate::pack::{Face, Family, Pack};
use crate::{reg, win, win::wide};
use avrojoy_text::codes::Kind;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, WM_FONTCHANGE};

/// Where fonts live: a folder, and the registry key with their list.
pub struct Place {
    pub dir: PathBuf,
    pub root: HKEY,
}

const KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";
/// How the names of our files begin.
const OURS: &str = "Avrojoy-";

/// The fonts of this Windows user, or of everyone where Windows has no others.
pub fn place() -> Place {
    place_for(win::build())
}

/// Before Windows 10 version 1809 a font is there for all users, and only an administrator may add one.
fn for_everyone(build: u32) -> bool {
    build < 17763
}

fn place_for(build: u32) -> Place {
    let base = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    if for_everyone(build) {
        Place { dir: base("WINDIR").join("Fonts"), root: HKEY_LOCAL_MACHINE }
    } else {
        Place { dir: base("LOCALAPPDATA").join(r"Microsoft\Windows\Fonts"), root: HKEY_CURRENT_USER }
    }
}

/// Adds families and tells every program. Returns what went wrong, by font. `step` hears which one is next.
/// Where only an administrator may do it, Windows asks the person once.
pub fn add_all(pack: &Pack, families: &[&Family], step: impl Fn(usize)) -> Vec<String> {
    if families.is_empty() {
        return Vec::new();
    }
    if for_everyone(win::build()) {
        let names: Vec<&str> = families.iter().map(|f| f.name.as_str()).collect();
        // The other copy of this program tells only whether all went well.
        return match win::run_as_administrator(&format!("--add-fonts \"{}\"", names.join("|"))) {
            None => vec!["Windows was not allowed to add the fonts".to_string()],
            Some(_) => names.into_iter().filter(|name| !have(name)).map(String::from).collect(),
        };
    }
    let place = place();
    let mut problems = Vec::new();
    for (i, family) in families.iter().enumerate() {
        step(i);
        if let Err(e) = add(&place, pack, family) {
            problems.push(format!("{}: {e}", family.name));
        }
    }
    tell();
    problems
}

/// For the copy that runs as administrator: names with `|` between them. Only fonts from our own file.
pub fn add_named(place: &Place, pack: &Pack, names: &str) -> Result<(), String> {
    let families: Option<Vec<&Family>> = names.split('|').map(|name| pack.families.iter().find(|f| f.name == name)).collect();
    let families = families.ok_or("This font is not in the file")?;
    let problem = |f: &&Family| add(place, pack, f).err().map(|e| format!("{}: {e}", f.name));
    let problems: Vec<String> = families.iter().filter_map(problem).collect();
    tell();
    if problems.is_empty() { Ok(()) } else { Err(problems.join("; ")) }
}

/// Removes the fonts that Avrojoy added, for uninstall. Returns the files that stay.
pub fn remove_all() -> Vec<PathBuf> {
    let place = place();
    if for_everyone(win::build()) {
        win::run_as_administrator("--remove-fonts");
        return added(&place);
    }
    let left = remove_added(&place);
    tell();
    left
}

/// Can Windows use a font with this name, whoever added it? A font that was removed, but is still in the list, does
/// not count.
pub fn have(family: &str) -> bool {
    unsafe extern "system" fn found(_: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, out: LPARAM) -> i32 {
        unsafe { *(out as *mut bool) = true };
        0
    }
    let mut font = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (to, c) in font.lfFaceName[..31].iter_mut().zip(family.encode_utf16()) {
        *to = c;
    }
    let mut out = false;
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if !family.is_empty() {
            EnumFontFamiliesExW(dc, &font, Some(found), &raw mut out as LPARAM, 0);
        }
        if out {
            let font = CreateFontIndirectW(&font);
            let old = SelectObject(dc, font);
            // Some fonts of Windows have a path in another form, such as \SYSTEMROOT\FONTS\VGASYS.FON.
            out = file_of(dc).is_none_or(|file| !file.is_absolute() || file.exists());
            SelectObject(dc, old);
            DeleteObject(font);
        }
        DeleteDC(dc);
    }
    out
}

/// The file of the font that is chosen in `dc`. None when Windows cannot tell: before Windows 8.
fn file_of(dc: HDC) -> Option<PathBuf> {
    #[repr(C)]
    #[derive(Default)]
    struct Chosen {
        size: u32,
        flags: u32,
        number: u32,
        font: u32,
        files: u32,
        face: u16,
        slanted: u16,
    }
    #[repr(C)]
    struct FileInfo {
        written: u64,
        size: u64,
        path: [u16; 1024],
    }
    unsafe {
        let choice = win::function("gdi32.dll", c"GetFontRealizationInfo")?;
        let file = win::function("gdi32.dll", c"GetFontFileInfo")?;
        let choice: unsafe extern "system" fn(HDC, *mut Chosen) -> i32 = std::mem::transmute(choice);
        let file: unsafe extern "system" fn(u32, u32, *mut FileInfo, usize, *mut usize) -> i32 = std::mem::transmute(file);
        let mut chosen = Chosen { size: size_of::<Chosen>() as u32, ..Default::default() };
        let mut info = FileInfo { written: 0, size: 0, path: [0; 1024] };
        if choice(dc, &mut chosen) == 0 || file(chosen.font, 0, &mut info, size_of::<FileInfo>(), &mut 0) == 0 {
            return None;
        }
        let end = info.path.iter().position(|&c| c == 0)?;
        (end > 0).then(|| String::from_utf16_lossy(&info.path[..end]).into())
    }
}

/// The name of our registry value for one of our files.
fn value(file: &Path) -> String {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    format!("Avrojoy {} (TrueType)", name.strip_prefix(OURS).unwrap_or(&name))
}

/// Adds every style of a family, or none. `tell` lets open programs know afterwards.
fn add(place: &Place, pack: &Pack, family: &Family) -> Result<(), String> {
    for (i, face) in family.faces.iter().enumerate() {
        if let Err(e) = add_one(place, pack, face) {
            for done in &family.faces[..i] {
                remove(place, &place.dir.join(format!("{OURS}{}", done.file)));
            }
            return Err(e.to_string());
        }
    }
    Ok(())
}

fn add_one(place: &Place, pack: &Pack, face: &Face) -> std::io::Result<()> {
    let data = pack.load(face)?;
    let file = place.dir.join(format!("{OURS}{}", face.file));
    if reg::text(place.root, KEY, &value(&file)).is_some() && std::fs::read(&file).is_ok_and(|old| old == data) {
        return Ok(());
    }
    std::fs::create_dir_all(&place.dir)?;
    let new = file.with_extension("new");
    let path = wide(&file.display().to_string());
    let done = std::fs::write(&new, data).and_then(|()| {
        unsafe { RemoveFontResourceW(path.as_ptr()) }; // an older one of ours
        std::fs::rename(&new, &file)
    });
    if let Err(e) = done {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    let done = match unsafe { AddFontResourceW(path.as_ptr()) } {
        0 => Err(std::io::Error::other("Windows does not take this font")),
        _ => reg::set_text(place.root, KEY, &value(&file), &file.display().to_string()),
    };
    if done.is_err() {
        remove(place, &file);
    }
    done
}

/// Tells all programs that the list of fonts changed. Posted, because sending waits for programs that hang.
fn tell() {
    unsafe { PostMessageW(HWND_BROADCAST, WM_FONTCHANGE, 0, 0) };
}

/// The files that Avrojoy added.
pub fn added(place: &Place) -> Vec<PathBuf> {
    let files = std::fs::read_dir(&place.dir).into_iter().flatten().flatten();
    let ours = files.filter(|f| f.file_name().to_string_lossy().starts_with(OURS) && f.file_type().is_ok_and(|t| t.is_file()));
    ours.map(|f| f.path()).collect()
}

/// False when another program has it open. Then it stays, complete and usable.
fn remove(place: &Place, file: &Path) -> bool {
    let path = wide(&file.display().to_string());
    unsafe { RemoveFontResourceW(path.as_ptr()) };
    if std::fs::remove_file(file).is_err() && file.exists() {
        unsafe { AddFontResourceW(path.as_ptr()) };
        return false;
    }
    let _ = reg::remove_value(place.root, KEY, &value(file));
    true
}

/// Removes only the fonts that Avrojoy added. Returns those that are still in use.
pub fn remove_added(place: &Place) -> Vec<PathBuf> {
    let mut left = added(place);
    left.retain(|file| !remove(place, file));
    if !left.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(500)); // Windows itself may still be looking at one
        left.retain(|file| !remove(place, file));
    }
    left
}

/// A line of Bangla in a font that need not be installed: how much ink each pixel gets, row by row.
pub fn sample(font: &[u8], family: &str, kind: Kind, (width, height): (i32, i32), letters: i32) -> Option<Vec<u8>> {
    let text = match kind {
        Kind::Unicode => "আমার সোনার বাংলা",
        Kind::Bijoy => "Avgvi †mvbvi evsjv",
    };
    let mut count = 0;
    unsafe {
        let loaded = AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, null(), &raw mut count);
        if loaded.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let head = BITMAPINFOHEADER { biSize: 40, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut dots = null_mut();
        let picture = CreateDIBSection(dc, &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut dots, null_mut(), 0);
        let (charset, quality) = (DEFAULT_CHARSET as u32, ANTIALIASED_QUALITY as u32); // the symbol character set would draw Wingdings
        let hfont = CreateFontW(-letters, 0, 0, 0, 400, 0, 0, 0, charset, 0, 0, quality, 0, wide(family).as_ptr());
        let old = (SelectObject(dc, picture), SelectObject(dc, hfont));
        // Windows takes another font without a word when it does not know this one.
        let mut name = [0u16; 64];
        let length = GetTextFaceW(dc, name.len() as i32, name.as_mut_ptr()).max(1) as usize - 1;
        let mut out = None;
        if !dots.is_null() && String::from_utf16_lossy(&name[..length]).eq_ignore_ascii_case(family) {
            SetTextColor(dc, 0xFFFFFF);
            SetBkMode(dc, TRANSPARENT as i32);
            let mut all = RECT { left: 0, top: 0, right: width, bottom: height };
            DrawTextW(dc, wide(text).as_ptr(), -1, &mut all, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_NOCLIP);
            GdiFlush();
            out = Some(std::slice::from_raw_parts(dots.cast::<u32>(), (width * height) as usize).iter().map(|&p| p as u8).collect());
        }
        SelectObject(dc, old.0);
        SelectObject(dc, old.1);
        DeleteObject(hfont);
        DeleteObject(picture);
        DeleteDC(dc);
        RemoveFontMemResourceEx(loaded);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::tests::make;
    use crate::reg::{self, tests::Root};
    use std::os::windows::fs::OpenOptionsExt;

    const FREE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../fonts/free/");

    fn font(file: &str) -> Vec<u8> {
        std::fs::read(format!("{FREE}{file}")).unwrap()
    }

    /// A font folder and a registry key of their own, and a pack.
    struct Test {
        root: Root,
        dir: PathBuf,
    }

    impl Test {
        fn new(name: &str) -> Test {
            let dir = std::env::temp_dir().join(format!("avrojoy-fonts-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            assert!(!have("MuktiNarrow"), "MuktiNarrow is on this PC already, so this test cannot tell anything");
            Test { root: Root::new(), dir }
        }

        fn place(&self) -> Place {
            Place { dir: self.dir.join("Fonts"), root: self.root.key }
        }

        fn pack(&self, files: &[(&str, &str, &str, &[u8])]) -> Pack {
            let file = self.dir.join("test.pack");
            std::fs::write(&file, make(files)).unwrap();
            Pack::open(&file, 0).unwrap()
        }

        fn values(&self) -> Vec<(String, String)> {
            reg::texts(self.root.key, KEY)
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            remove_added(&self.place());
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn sample_is_drawn_without_installing() {
        let jamrul = font("JamrulNormal.ttf");
        let size = (300, 40);
        let ink = |p: &[u8]| p.iter().map(|&b| b as u32).sum::<u32>();
        let picture = sample(&jamrul, "Jamrul", Kind::Unicode, size, 24).unwrap();
        assert_eq!(picture.len(), 300 * 40);
        assert!(ink(&picture) > 10_000);
        assert_eq!(sample(&jamrul, "No such font", Kind::Unicode, size, 24), None, "another font in its place");
        assert_eq!(sample(&jamrul[..jamrul.len() / 2], "Jamrul", Kind::Unicode, size, 24), None);
        assert_ne!(sample(&font("mitra.ttf"), "Mitra Mono", Kind::Unicode, size, 24).unwrap(), picture);
    }

    #[test]
    fn older_windows_has_fonts_only_for_everyone() {
        assert_eq!([7601, 17762, 17763, 26300].map(for_everyone), [true, true, false, false]);
        assert!(crate::win::build() >= 7600);
        assert!(place_for(7601).dir.ends_with("Fonts") && place_for(7601).root == HKEY_LOCAL_MACHINE);
        assert!(place_for(26300).dir.ends_with(r"Microsoft\Windows\Fonts") && place_for(26300).root == HKEY_CURRENT_USER);
    }

    #[test]
    fn only_fonts_from_the_pack_are_added_by_name() {
        let t = Test::new("names");
        let pack = t.pack(&[("unicode", "MuktiNarrow", "muktinarrow.ttf", b"no font"), ("unicode", "Other", "other.ttf", b"no font")]);
        for names in ["MuktiNarrow|No such font", "", "|", r"..\MuktiNarrow", "MuktiNarrow|"] {
            assert_eq!(add_named(&t.place(), &pack, names), Err("This font is not in the file".to_string()), "{names}");
        }
        assert!(!t.place().dir.exists(), "nothing was tried");
        assert!(add_named(&t.place(), &pack, "MuktiNarrow|Other").unwrap_err().contains("Other: "), "both were tried");
    }

    #[test]
    fn knows_the_fonts_of_windows() {
        assert!(have("Segoe UI") && have("segoe ui") && !have("No such font") && !have(""));
        assert!(have("System"), "its file has a path of another form");
    }

    #[test]
    #[ignore = "adds a font to Windows for a moment"]
    fn a_font_comes_and_goes() {
        let (t, mukti) = (Test::new("comes"), font("muktinarrow.ttf"));
        let (place, pack) = (t.place(), t.pack(&[("unicode", "MuktiNarrow", "muktinarrow.ttf", &mukti)]));
        let file = place.dir.join("Avrojoy-muktinarrow.ttf");
        for _ in 0..2 {
            add(&place, &pack, &pack.families[0]).unwrap();
            assert!(have("MuktiNarrow"));
            assert_eq!(t.values(), [("Avrojoy muktinarrow (TrueType)".to_string(), file.display().to_string())]);
            assert_eq!((std::fs::read(&file).unwrap(), added(&place)), (mukti.clone(), vec![file.clone()]));
        }
        assert!(remove_added(&place).is_empty());
        assert!(!have("MuktiNarrow") && t.values().is_empty() && added(&place).is_empty() && !file.exists());
    }

    #[test]
    #[ignore = "adds a font to Windows for a moment"]
    fn other_fonts_are_never_touched() {
        let t = Test::new("others");
        let (place, pack) = (t.place(), t.pack(&[("unicode", "MuktiNarrow", "muktinarrow.ttf", &font("muktinarrow.ttf"))]));
        let theirs = place.dir.join("muktinarrow.ttf");
        std::fs::create_dir_all(&place.dir).unwrap();
        std::fs::write(&theirs, b"theirs").unwrap();
        reg::set_text(place.root, KEY, "MuktiNarrow (TrueType)", "muktinarrow.ttf").unwrap();
        add(&place, &pack, &pack.families[0]).unwrap();
        assert_eq!(t.values().len(), 2);
        assert!(remove_added(&place).is_empty());
        assert_eq!(std::fs::read(&theirs).unwrap(), b"theirs");
        assert_eq!(t.values(), [("MuktiNarrow (TrueType)".to_string(), "muktinarrow.ttf".to_string())]);
    }

    /// Windows can keep a removed font in its list for some minutes, when a program still draws with it. Loading it twice
    /// has the same effect.
    #[test]
    #[ignore = "adds a font to Windows for a moment"]
    fn a_font_without_its_file_is_not_there() {
        let (t, mukti) = (Test::new("ghost"), font("muktinarrow.ttf"));
        let (place, pack) = (t.place(), t.pack(&[("unicode", "MuktiNarrow", "muktinarrow.ttf", &mukti)]));
        let path = wide(&place.dir.join("Avrojoy-muktinarrow.ttf").display().to_string());
        add(&place, &pack, &pack.families[0]).unwrap();
        assert_eq!(unsafe { AddFontResourceW(path.as_ptr()) }, 1);
        assert!(remove_added(&place).is_empty());
        let gone = !have("MuktiNarrow");
        add(&place, &pack, &pack.families[0]).unwrap();
        let back = have("MuktiNarrow");
        unsafe { RemoveFontResourceW(path.as_ptr()) };
        assert_eq!((gone, back), (true, true));
    }

    #[test]
    #[ignore = "adds a font to Windows for a moment"]
    fn a_font_in_use_stays_complete() {
        let (t, mukti) = (Test::new("in-use"), font("muktinarrow.ttf"));
        let (place, pack) = (t.place(), t.pack(&[("unicode", "MuktiNarrow", "muktinarrow.ttf", &mukti)]));
        add(&place, &pack, &pack.families[0]).unwrap();
        let file = added(&place).remove(0);
        let in_use = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap(); // others may only read
        assert_eq!(remove_added(&place), std::slice::from_ref(&file));
        assert_eq!((std::fs::read(&file).unwrap(), t.values().len(), have("MuktiNarrow")), (mukti, 1, true));
        drop(in_use);
        assert!(remove_added(&place).is_empty() && t.values().is_empty() && !file.exists());
    }

    #[test]
    #[ignore = "adds a font to Windows for a moment"]
    fn a_family_that_fails_halfway_leaves_nothing() {
        let (t, mukti) = (Test::new("halfway"), font("muktinarrow.ttf"));
        let (place, pack) = (t.place(), t.pack(&[("unicode", "MuktiNarrow", "one.ttf", &mukti), ("unicode", "MuktiNarrow", "two.ttf", &mukti)]));
        std::fs::create_dir_all(place.dir.join("Avrojoy-two.ttf").join("in the way")).unwrap();
        assert!(add(&place, &pack, &pack.families[0]).is_err());
        assert!(!place.dir.join("Avrojoy-one.ttf").exists() && t.values().is_empty() && !have("MuktiNarrow"));
        // Windows does not take the second file.
        let pack = t.pack(&[("unicode", "MuktiNarrow", "one.ttf", &mukti), ("unicode", "MuktiNarrow", "three.ttf", b"no font")]);
        assert!(add(&place, &pack, &pack.families[0]).is_err());
        assert!(!place.dir.join("Avrojoy-one.ttf").exists() && !place.dir.join("Avrojoy-three.ttf").exists() && t.values().is_empty());
    }
}
