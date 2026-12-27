//! Installs, updates and removes Avrojoy for the current Windows user, without administrator rights.

use crate::pack::Pack;
use crate::{files, reg, win};
use avrojoy_text::typing::Config;
use std::cmp::Ordering;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::ops::Range;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};
use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentProcess, IsWow64Process};

/// Where everything goes. Tests have places of their own.
pub struct Places {
    pub app: PathBuf,
    /// The Start menu.
    pub menu: PathBuf,
    pub settings: PathBuf,
    pub root: HKEY,
    /// Closes the running copy; with the Writing Pad or without.
    pub close: fn(bool) -> bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Choice {
    pub avro: bool,
    pub bijoy: bool,
    pub start: bool,
    /// The buttons in Microsoft Word.
    pub word: bool,
}

/// The installed program and what did not work although it is there, or why nothing was installed.
pub type Outcome = std::result::Result<(PathBuf, Vec<String>), String>;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const EXE: &str = "avrojoy.exe";
const FONTS: &str = "fonts.pack";
const LICENCES: &str = "Licences.txt";
/// For a 64-bit Word and a 32-bit one. Both are installed, so it does not matter which one is there.
const WORD: [&str; 2] = ["avrojoy_word64.dll", "avrojoy_word32.dll"];
/// Where tools/word-addon.ps1 puts it.
const WORD_BY_HAND: &str = "avrojoy_word.dll";
const SHORTCUT: &str = "Avrojoy.lnk";

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Avrojoy";
// The same names as in word/src/addin.rs.
const CLASS: &str = "{A993C909-D67A-4BC8-A201-FE08BEAABB63}";
const NAME: &str = r"Software\Classes\Avrojoy.Word";
const ADDIN: &str = r"Software\Microsoft\Office\Word\Addins\Avrojoy.Word";

pub fn places() -> Places {
    let base = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    Places {
        app: base("LOCALAPPDATA").join(r"Programs\Avrojoy"),
        menu: base("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs"),
        settings: base("APPDATA").join("Avrojoy"),
        root: HKEY_CURRENT_USER,
        close: win::close_all,
    }
}

/// The installed version, if there is one, and what is chosen today. On a new PC: what is ticked at first.
pub fn found(p: &Places) -> (Option<String>, Choice) {
    let version = reg::text(p.root, UNINSTALL, "DisplayVersion").filter(|_| p.app.join(EXE).exists());
    let typing = files::parse_settings(&files::read_in(&p.settings, "settings.txt")).typing;
    let word = reg::text(p.root, ADDIN, "FriendlyName").is_some() || version.is_none() && word_is_here();
    // A copy that never had Bijoy also says "off". That was not the person's choice.
    let bijoy = typing.bijoy || Config::default().bijoy && version.is_some() && !has_bijoy(&p.app.join(EXE));
    (version, Choice { avro: typing.avro, bijoy, start: starts_with_windows(p.root, &p.app.join(EXE)), word })
}

/// Are the Bijoy layouts in this program?
fn has_bijoy(exe: &Path) -> bool {
    let mark = ["<Key", "Layout"].concat(); // in one piece it would be in every program, and tools/setup.py looks for it too
    std::fs::read(exe).is_ok_and(|all| all.windows(mark.len()).any(|part| part == mark.as_bytes()))
}

/// Is Microsoft Word on this PC?
pub fn word_is_here() -> bool {
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\Winword.exe";
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].iter().any(|root| reg::text(*root, key, "").is_some())
}

/// Which version is newer?
pub fn compare(a: &str, b: &str) -> Ordering {
    let numbers = |version: &str| version.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    numbers(a).cmp(&numbers(b))
}

/// What the button of Setup says.
pub fn button(installed: Option<&str>, own: &str) -> String {
    match installed.map(|v| compare(v, own)) {
        None => "Install".to_string(),
        Some(Ordering::Equal) => "Reinstall".to_string(),
        Some(Ordering::Less) => "Update".to_string(),
        Some(Ordering::Greater) => format!("Go back to {own}"),
    }
}

/// Everything is written completely before anything changes, so a failure leaves the old version working.
/// `program`: how long the program is at the start of the Setup file.
pub fn install(p: &Places, setup: &Path, program: u64, choice: Choice) -> Outcome {
    let exe = p.app.join(EXE);
    let work = || {
        let pack = Pack::open(setup, program)?;
        let end = std::fs::metadata(setup)?.len() - 16;
        std::fs::create_dir_all(&p.app)?;
        let mut names = vec![EXE, FONTS, LICENCES];
        names.extend(WORD.iter().filter(|_| choice.word));
        replace(p, &names, |name, to| match name {
            EXE => copy(setup, 0..program, to),
            FONTS => copy(setup, program..end, to),
            _ => unpack(&pack, name, to),
        })
    };
    work().map_err(|e| say(&e))?;
    let keyboards = || {
        let mut settings = files::parse_settings(&files::read_in(&p.settings, "settings.txt"));
        (settings.typing.avro, settings.typing.bijoy) = (choice.avro, choice.bijoy);
        files::write_in(&p.settings, "settings.txt", &files::format_settings(&settings))
    };
    // The program is in its place. A part that fails now is told, and does not stop the others.
    let parts = [
        ("The entry in Installed apps", tell_windows(p, &exe)),
        ("Your choice of keyboards", keyboards()),
        ("The Start menu", std::fs::create_dir_all(&p.menu).and_then(|()| shortcut(&exe, &p.menu.join(SHORTCUT)))),
        ("Start with Windows", start_with_windows(p.root, &exe, choice.start)),
        ("The buttons in Word", tell_word(p, choice.word)),
    ];
    let problems = parts.into_iter().filter_map(|(part, done)| Some(format!("{part}: {}", say(&done.err()?)))).collect();
    Ok((exe, problems))
}

/// Writes new files, closes the running copy and swaps them in together. Either all are new, or all are old.
fn replace(p: &Places, names: &[&str], write: impl Fn(&str, &Path) -> Result<()>) -> Result<()> {
    let paths = |name: &str| ["", "new", "old"].map(|end| if end.is_empty() { p.app.join(name) } else { p.app.join(name).with_extension(end) });
    let mut swapped = Vec::new();
    let mut work = || {
        for name in names {
            write(name, &paths(name)[1])?;
        }
        (p.close)(false);
        for name in names {
            let [file, new, old] = paths(name);
            // Word may still use the one before. Windows deletes no such file, but gives it another name.
            // shortcut: room for two in use, enough for one Word that stays open through any number of updates
            let older = old.with_extension("older");
            let _ = gone(&older);
            gone(&old).or_else(|e| if old.is_file() { std::fs::rename(&old, &older) } else { Err(e) })?;
            // Windows allows this for a program that runs.
            let there = file.exists();
            if there {
                std::fs::rename(&file, &old)?;
            }
            swapped.push((file.clone(), old, there));
            std::fs::rename(new, file)?;
        }
        Ok(())
    };
    let done = work();
    for (file, old, there) in swapped.iter().rev() {
        match (&done, there) {
            (Ok(()), _) => drop(std::fs::remove_file(old)), // one in use goes with the next update
            (Err(_), true) => drop(std::fs::rename(old, file)),
            (Err(_), false) => drop(std::fs::remove_file(file)),
        }
    }
    if done.is_err() {
        names.iter().for_each(|name| drop(std::fs::remove_file(&paths(name)[1])));
    }
    done
}

fn copy(from: &Path, part: Range<u64>, to: &Path) -> Result<()> {
    let mut file = File::open(from)?;
    file.seek(SeekFrom::Start(part.start))?;
    let mut out = File::create(to)?;
    let length = part.end - part.start;
    if std::io::copy(&mut file.take(length), &mut out)? != length {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    out.sync_all()
}

fn unpack(pack: &Pack, name: &str, to: &Path) -> Result<()> {
    let face = pack.others.iter().find(|f| f.file == name).ok_or(ErrorKind::InvalidData)?;
    let mut out = File::create(to)?;
    out.write_all(&pack.load(face)?)?;
    out.sync_all()
}

/// Removes a file. It is fine when it is not there.
fn gone(file: &Path) -> Result<()> {
    std::fs::remove_file(file).or_else(|e| if e.kind() == ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

/// Adds or removes the buttons in Word later, from the files beside the program.
pub fn word_buttons(p: &Places, on: bool) -> std::result::Result<(), String> {
    let add = || {
        let pack = Pack::open(&p.app.join(FONTS), 0)?;
        let keep_open = Places { app: p.app.clone(), menu: p.menu.clone(), settings: p.settings.clone(), root: p.root, close: |_| false };
        replace(&keep_open, &WORD, |name, to| unpack(&pack, name, to))
    };
    let done = if on { add() } else { Ok(()) };
    done.and_then(|()| tell_word(p, on)).map_err(|e| say(&e))
}

/// Registers the buttons for Word, as `DllRegisterServer` does, or removes them.
fn tell_word(p: &Places, on: bool) -> Result<()> {
    // A 32-bit Word on a 64-bit Windows looks in a place of its own.
    let classes = [(r"Software\Classes\CLSID", WORD[0]), (r"Software\Classes\Wow6432Node\CLSID", WORD[1])];
    let classes = if windows_is_64_bit() { &classes[..] } else { &[(classes[0].0, WORD[1])] };
    let _ = std::fs::remove_file(p.app.join(WORD_BY_HAND));
    if !on {
        for (key, _) in classes {
            reg::remove_key(p.root, &format!(r"{key}\{CLASS}"))?;
        }
        reg::remove_key(p.root, NAME)?;
        reg::remove_key(p.root, ADDIN)?;
        // One that Word has open stays until the next time. Nothing loads it any more.
        WORD.iter().for_each(|name| drop(std::fs::remove_file(p.app.join(name))));
        return Ok(());
    }
    for (key, file) in classes {
        let key = format!(r"{key}\{CLASS}");
        reg::set_text(p.root, &key, "", "Avrojoy for Word")?;
        reg::set_text(p.root, &format!(r"{key}\InprocServer32"), "", &p.app.join(file).display().to_string())?;
        reg::set_text(p.root, &format!(r"{key}\InprocServer32"), "ThreadingModel", "Apartment")?;
        reg::set_text(p.root, &format!(r"{key}\ProgID"), "", "Avrojoy.Word")?;
    }
    reg::set_text(p.root, &format!(r"{NAME}\CLSID"), "", CLASS)?;
    reg::set_text(p.root, ADDIN, "FriendlyName", "Avrojoy")?;
    reg::set_text(p.root, ADDIN, "Description", "Bijoy and Unicode Bangla in Word")?;
    reg::set_number(p.root, ADDIN, "LoadBehavior", 3) // load when Word starts
}

fn windows_is_64_bit() -> bool {
    let mut other = 0; // a 32-bit program on a 64-bit Windows
    unsafe { IsWow64Process(GetCurrentProcess(), &mut other) };
    cfg!(target_pointer_width = "64") || other != 0
}

/// The entry in Windows' Installed apps.
fn tell_windows(p: &Places, exe: &Path) -> Result<()> {
    let size: u64 = std::fs::read_dir(&p.app)?.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    let exe = exe.display();
    let texts = [
        ("DisplayName", "Avrojoy".to_string()),
        ("DisplayVersion", VERSION.to_string()),
        ("Publisher", "Avrojoy".to_string()),
        ("DisplayIcon", exe.to_string()),
        ("InstallLocation", p.app.display().to_string()),
        ("UninstallString", format!("\"{exe}\" --uninstall")),
        ("QuietUninstallString", format!("\"{exe}\" --uninstall --quiet")),
    ];
    for (name, text) in texts {
        reg::set_text(p.root, UNINSTALL, name, &text)?;
    }
    for (name, number) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", (size / 1024) as u32)] {
        reg::set_number(p.root, UNINSTALL, name, number)?;
    }
    Ok(())
}

fn shortcut(program: &Path, link: &Path) -> Result<()> {
    let work = || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(program))?;
        shell.SetDescription(windows::core::w!("Types Bangla with Avro and Bijoy"))?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    };
    work().map_err(|e: windows::core::Error| Error::other(e.message()))
}

/// Removes everything except the settings and the fonts. True: this very program is still there, because it
/// runs. `remove_self` takes it away.
pub fn uninstall(p: &Places) -> std::result::Result<bool, String> {
    let all = |name: &str| ["", "old", "older", "new"].map(|end| if end.is_empty() { p.app.join(name) } else { p.app.join(name).with_extension(end) });
    let word: Vec<PathBuf> = WORD.into_iter().chain([WORD_BY_HAND]).flat_map(all).collect();
    // First a look at all of them: Windows opens no file for writing that a program has loaded.
    let in_use = |file: &PathBuf| file.exists() && File::options().write(true).open(file).is_err();
    if word.iter().any(in_use) || word.iter().any(|file| gone(file).is_err()) {
        return Err("Word is using its Avrojoy buttons. Close Word, then try again.".to_string());
    }
    (p.close)(true);
    let work = || {
        tell_word(p, false)?;
        reg::remove_value(p.root, RUN, "Avrojoy")?;
        gone(&p.menu.join(SHORTCUT))?;
        for file in [FONTS, LICENCES].into_iter().flat_map(all) {
            gone(&file)?;
        }
        reg::remove_key(p.root, UNINSTALL)
    };
    work().map_err(|e| say(&e))?;
    for file in all(EXE) {
        let _ = gone(&file);
    }
    let _ = std::fs::remove_dir(&p.app); // only when nothing else is in it
    Ok(p.app.join(EXE).exists())
}

/// A program that runs cannot remove itself, so Windows' command line does it a moment later.
/// Only names inside the folder above, so that no letter in the name of a person can break the line.
pub fn remove_self(p: &Places) {
    let Some(above) = p.app.parent() else { return };
    let line = r"/c for /l %i in (1,1,30) do @((if not exist Avrojoy\avrojoy.exe (rmdir Avrojoy 2>nul & exit)) & del /q Avrojoy\avrojoy.exe Avrojoy\avrojoy.old >nul 2>nul & ping -n 2 127.0.0.1 >nul)";
    let _ = Command::new("cmd.exe").raw_arg(line).current_dir(above).creation_flags(CREATE_NO_WINDOW).spawn();
}

fn quoted(program: &Path) -> String {
    format!("\"{}\"", program.display())
}

pub fn starts_with_windows(root: HKEY, program: &Path) -> bool {
    reg::text(root, RUN, "Avrojoy").is_some_and(|text| text.eq_ignore_ascii_case(&quoted(program)))
}

pub fn start_with_windows(root: HKEY, program: &Path, on: bool) -> Result<()> {
    if on { reg::set_text(root, RUN, "Avrojoy", &quoted(program)) } else { reg::remove_value(root, RUN, "Avrojoy") }
}

fn say(e: &Error) -> String {
    const IN_USE: i32 = 32;
    match e.kind() {
        _ if e.raw_os_error() == Some(IN_USE) => say(&ErrorKind::PermissionDenied.into()),
        ErrorKind::StorageFull => "There is not enough room on the disk. Avrojoy needs 50 MB.".to_string(),
        ErrorKind::PermissionDenied => "Windows does not let Setup change a file of Avrojoy. Close Word and the Writing Pad, then try again.".to_string(),
        ErrorKind::UnexpectedEof | ErrorKind::InvalidData => "This Setup file is not complete. Download it again.".to_string(),
        _ => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Theme;
    use crate::pack::tests::{make, setup};
    use crate::reg::tests::Root;
    use std::fs;
    use windows::Win32::System::Com::STGM;
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};

    /// A made-up PC: folders with an awkward name and a registry key of its own.
    struct Pc {
        dir: PathBuf,
        places: Places,
        _root: Root,
    }

    impl Pc {
        fn new(name: &str) -> Pc {
            let dir = std::env::temp_dir().join(format!("avrojoy-install-{name}-{}", std::process::id())).join("আমার & ঘর");
            let root = Root::new();
            fs::create_dir_all(dir.join("menu")).unwrap();
            let places = Places { app: dir.join("app"), menu: dir.join("menu"), settings: dir.join("settings"), root: root.key, close: |_| false };
            Pc { dir, places, _root: root }
        }

        /// A Setup file with this program, and its length.
        fn setup(&self, program: &[u8]) -> (PathBuf, u64) {
            let pack = make(&[
                ("unicode", "Mukti", "mukti.ttf", b"font"),
                ("text", "", "Licences.txt", b"free"),
                ("word", "", "avrojoy_word64.dll", &[program, b" 64"].concat()),
                ("word", "", "avrojoy_word32.dll", &[program, b" 32"].concat()),
            ]);
            let file = self.dir.join("setup.exe");
            fs::write(&file, setup(program, &pack)).unwrap();
            (file, program.len() as u64)
        }

        fn install(&self, program: &[u8], choice: Choice) -> Outcome {
            let (file, length) = self.setup(program);
            install(&self.places, &file, length, choice)
        }

        fn read(&self, name: &str) -> Option<Vec<u8>> {
            fs::read(self.places.app.join(name)).ok()
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.places.app).into_iter().flatten().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        }

        fn text(&self, key: &str, name: &str) -> Option<String> {
            reg::text(self.places.root, key, name)
        }

        /// The program that the Start menu opens.
        fn shortcut(&self) -> Option<PathBuf> {
            let file = self.places.menu.join("Avrojoy.lnk");
            file.exists().then(|| unsafe {
                let _ = CoInitializeEx(None, Default::default());
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.cast::<IPersistFile>().unwrap().Load(&HSTRING::from(file.as_path()), STGM(0)).unwrap();
                let mut path = [0u16; 512];
                link.GetPath(&mut path, std::ptr::null_mut(), 0).unwrap();
                PathBuf::from(String::from_utf16_lossy(&path).trim_end_matches('\0'))
            })
        }
    }

    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.dir.parent().unwrap());
        }
    }

    const WITH_BIJOY: &[u8] = b"a program with <KeyLayout> in it";
    const PROGRAM: [&str; 3] = ["Licences.txt", "avrojoy.exe", "fonts.pack"];
    const NOTHING: Choice = Choice { avro: true, bijoy: false, start: false, word: false };

    #[test]
    fn install_update_and_uninstall() {
        let pc = Pc::new("all");
        assert_eq!(found(&pc.places).0, None);
        let exe = pc.places.app.join("avrojoy.exe");
        let choice = Choice { start: true, ..NOTHING };
        let program = [WITH_BIJOY, &[7; 1000]].concat();
        assert_eq!(pc.install(&program, choice), Ok((exe.clone(), Vec::new())));
        assert_eq!((pc.read("avrojoy.exe"), pc.read("Licences.txt")), (Some(program), Some(b"free".to_vec())));
        assert_eq!(pc.names(), PROGRAM);
        let pack = Pack::open(&pc.places.app.join("fonts.pack"), 0).unwrap();
        assert_eq!(pack.load(&pack.families[0].faces[0]).unwrap(), b"font");
        let settings = files::parse_settings(&files::read_in(&pc.places.settings, "settings.txt"));
        assert_eq!((settings.typing.avro, settings.typing.bijoy), (true, false));
        assert_eq!(pc.shortcut(), Some(exe.clone()));
        assert_eq!(pc.text(RUN, "Avrojoy"), Some(format!("\"{}\"", exe.display())));
        assert_eq!(found(&pc.places), (Some(VERSION.to_string()), choice));
        assert_eq!(pc.text(UNINSTALL, "UninstallString"), Some(format!("\"{}\" --uninstall", exe.display())));

        // An update keeps what the person set in between.
        let mut mine = settings.clone();
        (mine.typing.suggest, mine.theme) = (false, Theme::Dark);
        files::write_in(&pc.places.settings, "settings.txt", &files::format_settings(&mine)).unwrap();
        let bijoy = Config::default().bijoy; // false in a copy without the Bijoy layouts
        let choice = Choice { bijoy, start: false, ..choice };
        pc.install(&[8; 900], choice).unwrap();
        assert_eq!((pc.read("avrojoy.exe"), pc.names()), (Some(vec![8; 900]), PROGRAM.map(String::from).to_vec()));
        let settings = files::parse_settings(&files::read_in(&pc.places.settings, "settings.txt"));
        assert_eq!((settings.typing.suggest, settings.theme, settings.typing.bijoy), (false, Theme::Dark, bijoy));
        assert_eq!((pc.text(RUN, "Avrojoy"), found(&pc.places).1), (None, choice));

        assert_eq!(uninstall(&pc.places), Ok(false));
        assert!(!pc.places.app.exists() && pc.shortcut().is_none());
        assert_eq!((pc.text(UNINSTALL, "DisplayName"), found(&pc.places).0), (None, None));
        assert!(files::read_in(&pc.places.settings, "settings.txt").contains("theme=dark"));
        assert_eq!(uninstall(&pc.places), Ok(false), "nothing there is fine");
    }

    #[test]
    fn bijoy_is_ticked_after_a_copy_that_never_had_it() {
        let pc = Pc::new("bijoy");
        pc.install(b"from GitHub", NOTHING).unwrap();
        assert_eq!(found(&pc.places).1.bijoy, Config::default().bijoy);
        pc.install(WITH_BIJOY, NOTHING).unwrap();
        assert!(!found(&pc.places).1.bijoy, "here the person turned it off");
    }

    #[test]
    fn the_buttons_in_word() {
        let pc = Pc::new("word");
        let dll = |bits: &str| pc.places.app.join(format!("avrojoy_word{bits}.dll")).display().to_string();
        let server = |classes: &str| pc.text(&format!(r"Software\Classes\{classes}CLSID\{CLASS}\InprocServer32"), "");
        let on = || {
            assert_eq!((server(""), server(r"Wow6432Node\")), (Some(dll("64")), Some(dll("32"))));
            assert_eq!(pc.text(ADDIN, "FriendlyName").as_deref(), Some("Avrojoy"));
            assert_eq!(pc.text(r"Software\Classes\Avrojoy.Word\CLSID", "").as_deref(), Some(CLASS));
            assert!(found(&pc.places).1.word);
        };
        let off = || {
            assert_eq!((server(""), server(r"Wow6432Node\"), pc.text(ADDIN, "FriendlyName")), (None, None, None));
            assert_eq!((pc.names(), found(&pc.places).1.word), (PROGRAM.map(String::from).to_vec(), false));
        };
        // The one that tools/word-addon.ps1 puts there goes away.
        fs::create_dir_all(&pc.places.app).unwrap();
        fs::write(pc.places.app.join("avrojoy_word.dll"), b"older").unwrap();
        pc.install(b"one", Choice { word: true, ..NOTHING }).unwrap();
        on();
        assert_eq!(pc.names(), ["Licences.txt", "avrojoy.exe", "avrojoy_word32.dll", "avrojoy_word64.dll", "fonts.pack"]);
        assert_eq!((pc.read("avrojoy_word64.dll"), pc.read("avrojoy_word32.dll")), (Some(b"one 64".to_vec()), Some(b"one 32".to_vec())));
        pc.install(b"two", NOTHING).unwrap();
        off();
        word_buttons(&pc.places, true).unwrap();
        on();
        assert_eq!(pc.read("avrojoy_word64.dll"), Some(b"two 64".to_vec()));
        word_buttons(&pc.places, false).unwrap();
        off();
        word_buttons(&pc.places, true).unwrap();
        uninstall(&pc.places).unwrap();
        assert_eq!((server(""), server(r"Wow6432Node\"), pc.text(ADDIN, "FriendlyName"), pc.places.app.exists()), (None, None, None, false));
    }

    #[test]
    fn nothing_is_removed_while_word_uses_its_buttons() {
        use std::os::windows::fs::OpenOptionsExt;
        let pc = Pc::new("in-use");
        pc.install(b"one", Choice { word: true, ..NOTHING }).unwrap();
        let open = fs::OpenOptions::new().read(true).share_mode(1).open(pc.places.app.join("avrojoy_word64.dll")).unwrap();
        assert_eq!(uninstall(&pc.places), Err("Word is using its Avrojoy buttons. Close Word, then try again.".to_string()));
        assert!(found(&pc.places).0.is_some() && pc.read("avrojoy.exe").is_some());
        drop(open);
        // After an update Word still has the old file, really loaded. The new one must stay as well.
        let old = pc.places.app.join("avrojoy_word64.old");
        fs::copy(std::env::current_exe().unwrap(), &old).unwrap();
        let loaded = unsafe { LoadLibraryExW(win::wide(&old.display().to_string()).as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES) };
        assert!(!loaded.is_null());
        assert!(uninstall(&pc.places).is_err());
        assert!(pc.read("avrojoy_word64.dll").is_some(), "nothing may be removed");
        unsafe { FreeLibrary(loaded) };
        assert_eq!(uninstall(&pc.places), Ok(false));
    }

    #[test]
    fn a_part_that_fails_is_told_and_can_be_removed() {
        let pc = Pc::new("part");
        fs::remove_dir(&pc.places.menu).unwrap();
        assert_eq!(pc.install(b"one", NOTHING).unwrap().1, Vec::<String>::new());
        assert!(pc.shortcut().is_some(), "a missing Start menu folder is made");

        let pc = Pc::new("part-2");
        fs::remove_dir(&pc.places.menu).unwrap();
        fs::write(&pc.places.menu, b"a file in the way").unwrap();
        let problems = pc.install(b"one", Choice { word: true, start: true, ..NOTHING }).unwrap().1;
        assert!(problems.len() == 1 && problems[0].starts_with("The Start menu: "), "{problems:?}");
        let (version, choice) = found(&pc.places);
        assert_eq!((version.as_deref(), choice.word, choice.start), (Some(VERSION), true, true), "the rest is done");
        assert_eq!(uninstall(&pc.places), Ok(false));
    }

    #[test]
    fn the_program_goes_when_it_has_ended() {
        use std::os::windows::fs::OpenOptionsExt;
        let pc = Pc::new("self");
        fs::rename(pc.dir.join("menu"), pc.dir.join("Avrojoy")).unwrap();
        let empty = PathBuf::new;
        let places = Places { app: pc.dir.join("Avrojoy"), menu: empty(), settings: empty(), root: pc.places.root, close: |_| false };
        let exe = places.app.join("avrojoy.exe");
        fs::write(&exe, b"runs").unwrap();
        let runs = fs::OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        remove_self(&places);
        std::thread::sleep(std::time::Duration::from_millis(1500));
        assert!(exe.exists());
        drop(runs);
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if !places.app.exists() {
                return;
            }
        }
        panic!("the program is still there");
    }

    #[test]
    fn updates_again_while_word_stays_open() {
        let pc = Pc::new("twice");
        let choice = Choice { word: true, ..NOTHING };
        pc.install(b"one", choice).unwrap();
        let buttons = pc.places.app.join("avrojoy_word64.dll");
        // Word opens the file like this: nobody may delete it, but it may get another name.
        let exe = std::env::current_exe().unwrap();
        fs::copy(exe, &buttons).unwrap();
        let word = unsafe { LoadLibraryExW(win::wide(&buttons.display().to_string()).as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES) };
        assert!(!word.is_null());
        for program in [b"two", b"six"] {
            assert_eq!(pc.install(program, choice).map(|done| done.1), Ok(Vec::new()));
            assert_eq!(pc.read("avrojoy_word64.dll"), Some([program, &b" 64"[..]].concat()));
        }
        assert!(uninstall(&pc.places).is_err(), "Word still uses it");
        unsafe { FreeLibrary(word) };
        pc.install(b"end", choice).unwrap();
        assert_eq!(pc.names().len(), 5, "nothing old is left: {:?}", pc.names());
        assert_eq!((uninstall(&pc.places), pc.places.app.exists()), (Ok(false), false));
    }

    #[test]
    fn a_failed_update_keeps_the_old_version() {
        let pc = Pc::new("failed");
        pc.install(b"old", Choice { word: true, ..NOTHING }).unwrap();
        reg::set_text(pc.places.root, UNINSTALL, "DisplayVersion", "0.0.1").unwrap();
        let pack = pc.read("fonts.pack");
        // A folder in the way: of a new file, and of the old one that has to move aside.
        for name in ["avrojoy.new", "fonts.new", "avrojoy_word32.new", "avrojoy_word32.old", "avrojoy.old"] {
            let way = pc.places.app.join(name);
            fs::create_dir_all(way.join("x")).unwrap();
            assert!(pc.install(b"new", Choice { word: true, ..NOTHING }).is_err(), "{name}");
            assert_eq!((pc.read("avrojoy.exe").as_deref(), pc.read("avrojoy_word64.dll").as_deref()), (Some(&b"old"[..]), Some(&b"old 64"[..])), "{name}");
            assert_eq!((pc.read("fonts.pack"), found(&pc.places).0.as_deref()), (pack.clone(), Some("0.0.1")), "{name}");
            fs::remove_dir_all(way).unwrap();
            assert_eq!(pc.names().len(), 5, "{name}: {:?}", pc.names());
        }
        // A Setup file that was cut off while it was downloaded.
        let (file, _) = pc.setup(b"new");
        assert!(install(&pc.places, &file, 1 << 30, NOTHING).is_err());
        assert_eq!(pc.read("avrojoy.exe").as_deref(), Some(&b"old"[..]));
    }

    #[test]
    fn uninstall_leaves_foreign_files() {
        let pc = Pc::new("foreign");
        pc.install(b"one", NOTHING).unwrap();
        fs::write(pc.places.app.join("my notes.txt"), b"mine").unwrap();
        uninstall(&pc.places).unwrap();
        assert_eq!(pc.names(), ["my notes.txt"]);
    }

    #[test]
    fn button_text() {
        assert_eq!(button(None, "0.2.0"), "Install");
        assert_eq!(button(Some("0.2.0"), "0.2.0"), "Reinstall");
        assert_eq!(button(Some("0.1.9"), "0.2.0"), "Update");
        assert_eq!(button(Some("0.10.0"), "0.2.0"), "Go back to 0.2.0"); // 10 is more than 2
        assert_eq!(button(Some("odd"), "0.2.0"), "Update");
    }

    #[test]
    fn problems_in_plain_words() {
        assert_eq!(say(&Error::from_raw_os_error(112)), "There is not enough room on the disk. Avrojoy needs 50 MB.");
        assert_eq!(say(&Error::from_raw_os_error(5)), "Windows does not let Setup change a file of Avrojoy. Close Word and the Writing Pad, then try again.");
        assert_eq!(say(&Error::from_raw_os_error(32)), say(&Error::from_raw_os_error(5)), "another program has the file open");
        assert_eq!(say(&ErrorKind::UnexpectedEof.into()), "This Setup file is not complete. Download it again.");
    }

    #[test]
    #[ignore = "starts the real program for some seconds"]
    fn closes_the_bar_and_settings() {
        use std::process::Command;
        use std::time::{Duration, Instant};
        assert!(win::find_bar().is_null(), "Avrojoy is running. This test would close it.");
        let pc = Pc::new("close");
        let start = |role: &[&str]| Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/release/avrojoy.exe")).args(role).env("APPDATA", &pc.dir).spawn().unwrap();
        let (mut bar, mut settings, mut pad) = (start(&[]), start(&["--settings"]), start(&["--pad"]));
        std::thread::sleep(Duration::from_secs(3));
        let begin = Instant::now();
        assert!(win::close_all(false));
        assert!(begin.elapsed() < Duration::from_secs(3));
        assert!(bar.try_wait().unwrap().is_some_and(|s| s.success()) && settings.try_wait().unwrap().is_some_and(|s| s.success()));
        assert!(pad.try_wait().unwrap().is_none(), "the text in the Writing Pad would be lost");
        assert!(!win::close_all(true), "no bar this time");
        assert!(pad.try_wait().unwrap().is_some());
    }
}
