//! The three small text files in %APPDATA%\Avrojoy. Settings writes settings.txt; the bar writes
//! state.txt and choices.txt. A damaged line falls back to its default.

use avrojoy_text::bijoy::Shortcut;
use avrojoy_text::typing::{Config, Mode};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Theme {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Settings {
    pub typing: Config,
    pub theme: Theme,
}

/// What the bar remembers for its next start.
#[derive(Clone, PartialEq, Debug)]
pub struct State {
    /// Where the bar is, in pixels. None = its first place.
    pub at: Option<(i32, i32)>,
    pub shown: bool,
    /// The "still running in the tray" message was shown once.
    pub told: bool,
    pub last: Mode,
    pub last_avro: usize,
}

impl Default for State {
    fn default() -> Self {
        State { at: None, shown: true, told: false, last: Mode::Avro(0), last_avro: 0 }
    }
}

const THEMES: [(&str, Theme); 3] = [("auto", Theme::Auto), ("light", Theme::Light), ("dark", Theme::Dark)];
const KEYS: [&str; 3] = ["key_avro", "key_classic", "key_unicode"];

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim()))
}

/// Changes `to` only when the value is 0 or 1.
fn set(to: &mut bool, value: &str) {
    match value {
        "0" => *to = false,
        "1" => *to = true,
        _ => {}
    }
}

/// Another keyboard that is on has the same shortcut as keyboard `i`.
pub fn taken(t: &Config, i: usize) -> bool {
    let on = [t.avro, t.bijoy, t.bijoy];
    on[i] && (0..3).any(|other| other != i && on[other] && t.shortcuts[other] == t.shortcuts[i])
}

pub fn parse_settings(text: &str) -> Settings {
    let mut s = Settings::default();
    let d = Config::default();
    let t = &mut s.typing;
    for (k, v) in lines(text) {
        match k {
            "avro" => set(&mut t.avro, v),
            "bijoy" => set(&mut t.bijoy, v),
            "suggest" => set(&mut t.suggest, v),
            "autocorrect" => set(&mut t.autocorrect, v),
            "per_window" => set(&mut t.per_window, v),
            "theme" => s.theme = THEMES.iter().find(|(name, _)| *name == v).map_or(Theme::Auto, |(_, t)| *t),
            _ => {
                if let (Some(i), Some(key)) = (KEYS.iter().position(|name| *name == k), parse_shortcut(v)) {
                    t.shortcuts[i] = key;
                }
            }
        }
    }
    t.bijoy &= d.bijoy; // a copy without the layout files has no Bijoy
    if !t.avro && !t.bijoy {
        (t.avro, t.bijoy) = (d.avro, d.bijoy);
    }
    if (0..3).any(|i| taken(t, i)) {
        t.shortcuts = d.shortcuts;
    }
    s
}

pub fn format_settings(s: &Settings) -> String {
    let t = &s.typing;
    let theme = THEMES.iter().find(|(_, x)| *x == s.theme).map_or("auto", |(name, _)| name);
    let keys: String = KEYS.iter().zip(&t.shortcuts).map(|(k, v)| format!("{k}={}\n", shortcut_text(v))).collect();
    format!(
        "avro={}\nbijoy={}\n{keys}suggest={}\nautocorrect={}\nper_window={}\ntheme={theme}\n",
        t.avro as u8, t.bijoy as u8, t.suggest as u8, t.autocorrect as u8, t.per_window as u8
    )
}

fn parse_mode(text: &str) -> Option<Mode> {
    let (kind, i) = text.split_once(' ')?;
    let i = i.parse().ok()?;
    match kind {
        "avro" if i <= avrojoy_text::layout::all().len() => Some(Mode::Avro(i)),
        "bijoy" if i <= 1 => Some(Mode::Bijoy(i)),
        _ => None,
    }
}

pub fn parse_state(text: &str) -> State {
    let mut s = State::default();
    for (k, v) in lines(text) {
        match k {
            "at" => s.at = v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))),
            "shown" => set(&mut s.shown, v),
            "told" => set(&mut s.told, v),
            "last" => s.last = parse_mode(v).unwrap_or(s.last),
            "last_avro" => {
                if let Some(Mode::Avro(i)) = parse_mode(&format!("avro {v}")) {
                    s.last_avro = i;
                }
            }
            _ => {}
        }
    }
    s
}

pub fn format_state(s: &State) -> String {
    let at = s.at.map(|(x, y)| format!("at={x},{y}\n")).unwrap_or_default();
    let last = match s.last {
        Mode::Bijoy(i) => format!("bijoy {i}"),
        Mode::Avro(i) => format!("avro {i}"),
        Mode::English => "avro 0".into(),
    };
    format!("{at}shown={}\ntold={}\nlast={last}\nlast_avro={}\n", s.shown as u8, s.told as u8, s.last_avro)
}

/// English, tab, Bangla on each line, as in the Avro app.
pub fn parse_choices(text: &str) -> HashMap<String, String> {
    let pairs = text.lines().filter_map(|l| l.split_once('\t')).filter(|(a, b)| !a.is_empty() && !b.is_empty());
    pairs.map(|(a, b)| (a.into(), b.into())).collect()
}

pub fn format_choices(c: &HashMap<String, String>) -> String {
    let mut lines: Vec<String> = c.iter().map(|(a, b)| format!("{a}\t{b}\n")).collect();
    lines.sort_unstable();
    lines.concat()
}

/// "Ctrl+Alt+B", "F12". None for a key that would block normal typing.
pub fn parse_shortcut(text: &str) -> Option<Shortcut> {
    let mut s = Shortcut::default();
    for part in text.split('+').map(|p| p.trim().to_ascii_uppercase()) {
        if s.vk != 0 {
            return None; // the key comes last
        }
        match part.as_str() {
            "CTRL" => s.ctrl = true,
            "ALT" => s.alt = true,
            "SHIFT" => s.shift = true,
            _ => {
                let b = part.as_bytes();
                s.vk = match (b, part.strip_prefix('F').and_then(|n| n.parse::<u32>().ok())) {
                    ([c], _) if c.is_ascii_alphanumeric() => *c as u32,
                    (_, Some(n @ 1..=24)) => 0x6F + n,
                    _ => return None,
                };
            }
        }
    }
    let function_key = (0x70..=0x87).contains(&s.vk);
    (s.vk != 0 && (s.ctrl || s.alt || function_key)).then_some(s)
}

pub fn shortcut_text(s: &Shortcut) -> String {
    let mut text = String::new();
    for (on, name) in [(s.ctrl, "Ctrl+"), (s.alt, "Alt+"), (s.shift, "Shift+")] {
        if on {
            text += name;
        }
    }
    match s.vk {
        vk @ 0x70..=0x87 => text + &format!("F{}", vk - 0x6F),
        vk => text + &char::from_u32(vk).unwrap_or('?').to_string(),
    }
}

fn dir() -> std::io::Result<PathBuf> {
    let base = std::env::var_os("APPDATA").ok_or(std::io::ErrorKind::NotFound)?;
    Ok(Path::new(&base).join("Avrojoy"))
}

pub fn read_in(dir: &Path, name: &str) -> String {
    std::fs::read(dir.join(name)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

pub fn write_in(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(tmp, dir.join(name))
}

/// The whole file, or "" when it is missing or unreadable.
pub fn read(name: &str) -> String {
    dir().map(|d| read_in(&d, name)).unwrap_or_default()
}

/// Swaps in a complete new file, so a crash never leaves half of one.
pub fn write(name: &str, text: &str) -> std::io::Result<()> {
    write_in(&dir()?, name, text)
}

/// Texts that still have to be written, oldest first.
static WAITING: Mutex<Vec<(PathBuf, &str, String)>> = Mutex::new(Vec::new());
/// One writer at a time, so the newest text lands last.
static WRITING: Mutex<()> = Mutex::new(());

fn save_in(dir: PathBuf, name: &'static str, text: String) {
    WAITING.lock().unwrap().push((dir, name, text));
    let _ = std::thread::Builder::new().spawn(finish_saving);
}

/// Writes on a helper thread: while the bar's own thread waits for a slow disk, so does every key.
/// Nothing to tell the person when it fails: the only loss is a remembered place or pick.
pub fn save(name: &'static str, text: String) {
    if let Ok(dir) = dir() {
        save_in(dir, name, text);
    }
}

/// Writes what is still waiting, after a writer that is busy.
pub fn finish_saving() {
    let _one = WRITING.lock().unwrap();
    let all = std::mem::take(&mut *WAITING.lock().unwrap());
    for (dir, name, text) in all {
        let _ = write_in(&dir, name, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_of_a_keyboard_that_is_off_is_free() {
        let avro = |text| parse_settings(text).typing.shortcuts[0];
        let b = parse_shortcut("Ctrl+Alt+B").unwrap();
        assert_eq!(avro("bijoy=0\nkey_avro=Ctrl+Alt+B\n"), b);
        if Config::default().bijoy {
            assert_eq!(avro("key_avro=Ctrl+Alt+B\n"), Config::default().shortcuts[0], "Bijoy Classic has it");
        }
    }

    #[test]
    fn saving_never_waits_for_the_disk() {
        let dir = std::env::temp_dir().join(format!("avrojoy-save-{}", std::process::id()));
        let slow_disk = WRITING.lock().unwrap();
        let (done, wait) = std::sync::mpsc::channel();
        let d = dir.clone();
        std::thread::spawn(move || {
            save_in(d.clone(), "a.txt", "old".into());
            save_in(d, "a.txt", "new".into());
            done.send(()).unwrap();
        });
        let quick = wait.recv_timeout(std::time::Duration::from_secs(1)).is_ok();
        drop(slow_disk);
        assert!(quick, "it waited for the disk");
        finish_saving();
        assert_eq!(read_in(&dir, "a.txt"), "new");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn settings_round_trip() {
        let key = |ctrl, alt, shift, vk| Shortcut { ctrl, alt, shift, vk };
        let s = Settings {
            typing: Config {
                avro: true,
                bijoy: false,
                shortcuts: [key(false, false, true, 0x87), key(true, false, false, 0x39), key(true, true, true, 0x5A)],
                suggest: false,
                autocorrect: false,
                per_window: true,
            },
            theme: Theme::Dark,
        };
        assert_eq!(parse_settings(&format_settings(&s)), s);
        assert_eq!(parse_settings(&format_settings(&Settings::default())), Settings::default());

        let bijoy = if Config::default().bijoy { Mode::Bijoy(1) } else { Mode::Avro(2) };
        let st = State { at: Some((-250, 7)), shown: false, told: true, last: bijoy, last_avro: 3 };
        assert_eq!(parse_state(&format_state(&st)), st);
        assert_eq!(parse_state(&format_state(&State::default())), State::default());

        let c: HashMap<String, String> = [("sikkha", "শিক্ষা"), ("ami", "আমি")].map(|(a, b)| (a.into(), b.into())).into();
        assert_eq!(parse_choices(&format_choices(&c)), c);
    }

    #[test]
    fn shortcuts_as_text() {
        let d = Config::default().shortcuts;
        assert_eq!(d.map(|s| shortcut_text(&s)), ["F12", "Ctrl+Alt+B", "Ctrl+Alt+V"]);
        assert_eq!(parse_shortcut("ctrl + alt + b"), Some(d[1]));
        // A plain letter or Shift+letter would make that letter impossible to type.
        for bad in ["", "Ctrl+", "Ctrl", "B", "Shift+B", "F0", "F25", "Ctrl+Alt+BB", "Ctrl+F1+F2", "Ctrl+ঘ"] {
            assert_eq!(parse_shortcut(bad), None, "{bad}");
        }
    }

    #[test]
    fn damaged_settings_use_defaults() {
        let d = Settings::default();
        let both_off = "avro=0\nbijoy=0";
        let equal = "key_avro=Ctrl+Alt+K\nkey_classic=Ctrl+Alt+V";
        for bad in ["", "\0\0\0", "avro=", "avro=yes", "key_avro=Ctrl+", "theme=blue", both_off, "no such line=1"] {
            assert_eq!(parse_settings(bad), d, "{bad:?}");
        }
        if d.typing.bijoy {
            assert_eq!(parse_settings(equal), d, "two Bijoy keyboards with the same shortcut");
        }
        // One bad line does not spoil the good ones.
        assert!(!parse_settings("theme=blue\nsuggest=0\r\n").typing.suggest);

        for bad in ["", "last=avro 99", "last_avro=99", "last=bijoy 9", "at=5", "at=a,b", "shown="] {
            assert_eq!(parse_state(bad), State::default(), "{bad:?}");
        }
        assert_eq!(parse_choices("no tab\na\tb\n\t\n"), HashMap::from([("a".into(), "b".into())]));
    }

    #[test]
    fn write_replaces_the_whole_file() {
        let dir = std::env::temp_dir().join(format!("avrojoy-files-{}", std::process::id()));
        assert_eq!(read_in(&dir, "x.txt"), "");
        write_in(&dir, "x.txt", &"long ".repeat(1000)).unwrap();
        write_in(&dir, "x.txt", "short").unwrap();
        assert_eq!(read_in(&dir, "x.txt"), "short");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file left");
        // A broken letter loses that letter, not the whole list of picks.
        std::fs::write(dir.join("x.txt"), b"a\tb\nc\xff\td\n").unwrap();
        assert_eq!(parse_choices(&read_in(&dir, "x.txt"))["a"], "b");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
