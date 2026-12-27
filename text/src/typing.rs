//! Both keyboards behind one door: which one is on, the shortcuts, and the one rule for the text
//! cursor. Whenever the cursor may have moved, both engines forget what they typed, so nothing
//! that was already in the document is ever erased.

use crate::avro::{Avro, Options};
use crate::bijoy::{Action, Engine, Shortcut, builtin_layouts};
use crate::{layout, suggest};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    English,
    /// 0 = Phonetic, then the fixed layouts in `layout::all()` order.
    Avro(usize),
    /// 0 = Classic, 1 = Unicode.
    Bijoy(usize),
}

pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::English => "English",
        Mode::Avro(0) => "Avro Phonetic",
        Mode::Avro(1) => "Probhat",
        Mode::Avro(2) => "National (Jatiya)",
        Mode::Avro(3) => "Munir Optima",
        Mode::Avro(4) => "Bornona",
        Mode::Avro(_) => "Avro Easy",
        Mode::Bijoy(0) => "Bijoy Classic",
        Mode::Bijoy(_) => "Bijoy Unicode",
    }
}

/// The keys held down while another key is pressed.
#[derive(Clone, Copy, Default)]
pub struct Mods {
    pub shift: bool,
    pub caps: bool,
    pub lctrl: bool,
    pub rctrl: bool,
    pub lalt: bool,
    pub ralt: bool,
    pub win: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub avro: bool,
    pub bijoy: bool,
    /// Avro, Bijoy Classic, Bijoy Unicode.
    pub shortcuts: [Shortcut; 3],
    pub suggest: bool,
    pub autocorrect: bool,
    /// Every window remembers its own keyboard.
    pub per_window: bool,
}

impl Default for Config {
    fn default() -> Self {
        let ctrl_alt = |vk| Shortcut { ctrl: true, alt: true, shift: false, vk };
        Config {
            avro: true,
            bijoy: cfg!(bijoy),
            shortcuts: [Shortcut { vk: 0x7B, ..Default::default() }, ctrl_alt(0x42), ctrl_alt(0x56)],
            suggest: true,
            autocorrect: true,
            per_window: false,
        }
    }
}

const RIGHT_ALT: u32 = 0xA5;

/// Ctrl, Alt, Shift, Win, Caps Lock or Num Lock.
fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0xA0..=0xA5)
}

pub struct Typing {
    config: Config,
    mode: Mode,
    /// Last Bangla mode and last Avro layout, for `toggle` and the Avro shortcut.
    last: Mode,
    last_avro: usize,
    avro: Avro,
    /// Only while Bijoy is installed.
    bijoy: Option<Engine>,
    choices: HashMap<String, String>,
    picked: bool,
    /// The window in front, and the modes of the others (oldest first).
    window: isize,
    windows: Vec<(isize, Mode)>,
    /// Right Alt is down and the program doesn't know it.
    alt_hidden: bool,
    /// The shortcut key that is still down.
    held: Option<u32>,
}

impl Typing {
    /// Starts in English.
    pub fn new(config: Config, last: Mode, last_avro: usize, choices: HashMap<String, String>) -> Self {
        let bijoy = config.bijoy.then(|| Engine::new(builtin_layouts()));
        Typing {
            config,
            mode: Mode::English,
            last,
            last_avro,
            avro: Avro::default(),
            bijoy,
            choices,
            picked: false,
            window: 0,
            windows: Vec::new(),
            alt_hidden: false,
            held: None,
        }
    }

    pub fn configure(&mut self, config: Config) {
        if config.bijoy != self.config.bijoy {
            self.bijoy = config.bijoy.then(|| Engine::new(builtin_layouts()));
        }
        self.config = config;
        self.forget();
        if !self.installed(self.mode) {
            self.set_mode(Mode::English);
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Last Bangla mode and last Avro layout, to keep for the next start.
    pub fn last(&self) -> (Mode, usize) {
        (self.last, self.last_avro)
    }

    /// English, then every installed mode.
    pub fn modes(&self) -> Vec<Mode> {
        let avro = if self.config.avro { layout::all().len() + 1 } else { 0 };
        let bijoy = self.bijoy.as_ref().map_or(0, |e| e.layouts.len());
        std::iter::once(Mode::English).chain((0..avro).map(Mode::Avro)).chain((0..bijoy).map(Mode::Bijoy)).collect()
    }

    fn installed(&self, mode: Mode) -> bool {
        self.modes().contains(&mode)
    }

    /// Does nothing when that keyboard is not installed.
    pub fn set_mode(&mut self, mode: Mode) {
        if !self.installed(mode) {
            return;
        }
        self.forget();
        self.mode = mode;
        if mode != Mode::English {
            self.last = mode;
        }
        if let Mode::Avro(i) = mode {
            self.last_avro = i;
        }
        if let (Mode::Bijoy(i), Some(e)) = (mode, &mut self.bijoy) {
            e.set_layout(Some(i));
        }
    }

    /// Between English and the last Bangla mode.
    pub fn toggle(&mut self) {
        let to = match self.mode {
            Mode::English if self.installed(self.last) => self.last,
            Mode::English => self.modes().get(1).copied().unwrap_or(Mode::English),
            _ => Mode::English,
        };
        self.set_mode(to);
    }

    /// The window now in front. Another window than before starts afresh.
    pub fn window(&mut self, window: isize) {
        if window == self.window {
            return;
        }
        self.forget();
        self.alt_hidden = false; // its release may go to the other window
        if self.config.per_window {
            self.windows.retain(|(w, _)| *w != self.window);
            self.windows.push((self.window, self.mode));
            if self.windows.len() > 100 {
                self.windows.remove(0); // shortcut: keeps the newest 100 windows, raise it if someone uses more
            }
            let mode = self.windows.iter().find(|(w, _)| *w == window).map_or(Mode::English, |(_, m)| *m);
            self.set_mode(mode);
        }
        self.window = window;
    }

    /// The text cursor may have moved: nothing typed so far may be erased any more.
    pub fn forget(&mut self) {
        self.avro.forget();
        if let Some(e) = &mut self.bijoy {
            e.forget();
        }
    }

    /// Suggestions for the word being typed and the picked one.
    pub fn list(&self) -> (&[String], usize) {
        self.avro.list()
    }

    pub fn choices(&self) -> &HashMap<String, String> {
        &self.choices
    }

    /// True while a new pick is not saved yet.
    pub fn picks_waiting(&self) -> bool {
        self.picked
    }

    /// True once after a suggestion was picked, so the caller saves the picks.
    pub fn take_picked(&mut self) -> bool {
        std::mem::take(&mut self.picked)
    }

    /// The fixed Avro layout in use, if it has letters on right Alt.
    fn right_alt_layout(&self) -> Option<&'static layout::Layout> {
        let Mode::Avro(i @ 1..) = self.mode else { return None };
        layout::all().get(i - 1).filter(|l| l.has_altgr())
    }

    /// The mode a shortcut leads to.
    fn shortcut(&self, vk: u32, m: Mods) -> Option<Mode> {
        if m.win || m.ralt || self.alt_hidden {
            return None;
        }
        let pressed = Shortcut { ctrl: m.lctrl || m.rctrl, alt: m.lalt, shift: m.shift, vk };
        let modes = [Mode::Avro(self.last_avro), Mode::Bijoy(0), Mode::Bijoy(1)];
        let mode = (0..3).find(|&i| self.config.shortcuts[i] == pressed && self.installed(modes[i])).map(|i| modes[i])?;
        let on = mode == self.mode || matches!((mode, self.mode), (Mode::Avro(_), Mode::Avro(_)));
        Some(if on { Mode::English } else { mode })
    }

    /// One key going down. True = hide it from the program; `out` is what to type instead.
    pub fn press(&mut self, vk: u32, m: Mods, out: &mut Vec<Action>) -> bool {
        if vk == RIGHT_ALT && self.right_alt_layout().is_some() {
            self.alt_hidden = true;
            return true;
        }
        if is_modifier(vk) {
            return false;
        }
        if self.held == Some(vk) {
            return true; // Windows repeats a key that is held down
        }
        if let Some(mode) = self.shortcut(vk, m) {
            self.held = Some(vk);
            self.set_mode(mode);
            return true;
        }
        if self.mode == Mode::English {
            return false;
        }
        let altgr = self.right_alt_layout().is_some() && (self.alt_hidden || m.ralt || (m.lctrl && m.lalt));
        if m.win || (!altgr && (m.lctrl || m.rctrl || m.lalt || m.ralt)) {
            self.forget();
            return false;
        }
        let used = match self.mode {
            Mode::English => false,
            Mode::Avro(0) => {
                let suggest = self.config.suggest && suggest::loaded();
                let mut o = Options { autocorrect: self.config.autocorrect, suggest, choices: &mut self.choices, picked: false };
                let used = self.avro.phonetic_key(vk, m.shift, m.caps, &mut o, out);
                self.picked |= o.picked;
                used
            }
            Mode::Avro(i) => self.avro.fixed_key(vk, m.shift, m.caps, altgr, &layout::all()[i - 1], out),
            Mode::Bijoy(_) => self.bijoy.as_mut().is_some_and(|e| e.key(vk, m.shift, out).is_some()),
        };
        // The engines follow Space and Backspace themselves, and Avro also Enter and Tab. Any other key
        // that goes to the program may move the cursor or type something we don't know about.
        let avro = matches!(self.mode, Mode::Avro(_));
        if !used && !matches!(vk, 0x20 | 0x08) && !(avro && matches!(vk, 0x0D | 0x09)) {
            self.forget();
        }
        if self.alt_hidden && !used && !matches!(vk, 0x20 | 0x0D | 0x08) {
            // The program must see this key together with Alt, as in right Alt+F4.
            out.push(Action::WithAlt(vk));
            return true;
        }
        used
    }

    /// One key going up. True when the program never saw it go down.
    pub fn release(&mut self, vk: u32) -> bool {
        if vk == RIGHT_ALT {
            return std::mem::take(&mut self.alt_hidden);
        }
        let held = self.held == Some(vk);
        if held {
            self.held = None;
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F12: u32 = 0x7B;
    const RIGHT_ALT: u32 = 0xA5;

    fn text(s: &str) -> Action {
        Action::Text(s.into())
    }

    fn mods() -> Mods {
        Mods::default()
    }

    fn ctrl_alt() -> Mods {
        Mods { lctrl: true, lalt: true, ..mods() }
    }

    fn typing(config: Config) -> Typing {
        Typing::new(config, Mode::Avro(0), 0, HashMap::new())
    }

    fn started(mode: Mode) -> Typing {
        let mut t = typing(Config::default());
        t.window(1);
        t.set_mode(mode);
        assert_eq!(t.mode(), mode);
        t
    }

    fn press(t: &mut Typing, vk: u32, m: Mods) -> (bool, Vec<Action>) {
        let mut out = Vec::new();
        let hide = t.press(vk, m, &mut out);
        (hide, out)
    }

    /// Types lowercase letters and spaces into a simulated text box.
    fn screen(t: &mut Typing, keys: &str) -> String {
        let (mut text, mut caret) = (Vec::new(), 0usize);
        for c in keys.chars() {
            let (hide, mut acts) = press(t, c.to_ascii_uppercase() as u32, mods());
            if !hide {
                acts.push(Action::Text(c.into()));
            }
            for a in acts {
                match a {
                    Action::Text(s) => s.chars().for_each(|ch| {
                        text.insert(caret, ch);
                        caret += 1;
                    }),
                    Action::Backspace if caret > 0 => {
                        caret -= 1;
                        text.remove(caret);
                    }
                    Action::Left => caret = caret.saturating_sub(1),
                    Action::Right => caret = (caret + 1).min(text.len()),
                    _ => {}
                }
            }
        }
        text.into_iter().collect()
    }

    /// Arrows, Home, End, Page Up, Page Down, Delete, Tab, Enter, Esc.
    const MOVERS: [u32; 12] = [0x25, 0x26, 0x27, 0x28, 0x24, 0x23, 0x21, 0x22, 0x2E, 0x09, 0x0D, 0x1B];

    /// (mode, keys that leave something to join, next key, its Shift, what it must type once the memory
    /// is cleared). With the memory kept, every row erases letters, so each row catches the bug.
    type Join = (Mode, &'static [u32], u32, bool, &'static str);
    const JOINS: &[Join] = &[
        (Mode::Avro(0), &[0x4B], 0x48, false, "হ"),  // k | h
        (Mode::Avro(5), &[0x4B], 0x5A, true, "র্"),  // Avro Easy: K | Shift+Z (reph)
        #[cfg(bijoy)]
        (Mode::Bijoy(0), &[74, 71], 74, false, "K"), // j g | j
        #[cfg(bijoy)]
        (Mode::Bijoy(1), &[71], 70, false, "া"),     // g | f
    ];

    #[test]
    fn moving_the_cursor_ends_the_word() {
        type Move = (String, Box<dyn Fn(&mut Typing)>);
        let mut moves: Vec<Move> = MOVERS
            .iter()
            .map(|&vk| (format!("key {vk:#x}"), Box::new(move |t: &mut Typing| drop(press(t, vk, Mods::default()))) as _))
            .collect();
        for (name, m) in [
            ("Ctrl+A", Mods { lctrl: true, ..mods() }),
            ("Alt+A", Mods { lalt: true, ..mods() }),
            ("Win+A", Mods { win: true, ..mods() }),
        ] {
            moves.push((name.into(), Box::new(move |t| assert_eq!(press(t, 0x41, m), (false, vec![]), "{name}"))));
        }
        moves.push(("click".into(), Box::new(|t| t.forget())));
        moves.push(("new window".into(), Box::new(|t| t.window(2))));
        moves.push(("English and back".into(), Box::new(|t| {
            let mode = t.mode();
            t.set_mode(Mode::English);
            t.set_mode(mode);
        })));

        for &(mode, first, next, shift, want) in JOINS {
            let start = || {
                let mut t = started(mode);
                for &vk in first {
                    press(&mut t, vk, mods());
                }
                t
            };
            let next = |t: &mut Typing| press(t, next, Mods { shift, ..mods() }).1;
            let kept = next(&mut start());
            assert!(kept.contains(&Action::Backspace), "{mode:?} has nothing to join: {kept:?}");
            let mut same = start();
            same.window(1);
            assert_eq!(next(&mut same), kept, "{mode:?}: the same window keeps the word");
            for (name, go) in &moves {
                let mut t = start();
                go(&mut t);
                assert_eq!(next(&mut t), [text(want)], "{mode:?} after {name}");
            }
        }
    }

    /// A comma in Bijoy, F3 (find next) or letters sent by another program (0xE7) go straight to the
    /// program, so what the engine remembers is no longer next to the cursor.
    #[test]
    fn keys_nobody_uses_end_the_word() {
        for &(mode, first, next, shift, want) in JOINS {
            for other in [0xBC, 0x72, 0xE7] {
                let mut t = started(mode);
                for &vk in first {
                    press(&mut t, vk, mods());
                }
                if press(&mut t, other, mods()).0 {
                    continue; // Avro types the comma itself
                }
                assert_eq!(press(&mut t, next, Mods { shift, ..mods() }).1, [text(want)], "{mode:?} after {other:#x}");
            }
        }
    }

    /// After Space, Enter and Tab a fixed Avro layout starts the next word with a full vowel.
    #[test]
    fn full_vowel_starts_a_word() {
        for vk in [0x20, 0x0D, 0x09] {
            let mut t = started(Mode::Avro(1)); // Probhat
            press(&mut t, vk, mods());
            assert_eq!(press(&mut t, 0x41, mods()).1, [text("আ")], "after {vk:#x}");
        }
    }

    #[test]
    fn shortcuts_from_every_mode() {
        let keys = [(F12, mods(), Mode::Avro(0)), (0x42, ctrl_alt(), Mode::Bijoy(0)), (0x56, ctrl_alt(), Mode::Bijoy(1))];
        for from in typing(Config::default()).modes() {
            for &(vk, m, to) in keys.iter().filter(|k| cfg!(bijoy) || k.2 == Mode::Avro(0)) {
                let mut t = started(from);
                assert_eq!(press(&mut t, vk, m), (true, vec![]));
                let same = matches!((from, to), (Mode::Avro(_), Mode::Avro(_))) || from == to;
                assert_eq!(t.mode(), if same { Mode::English } else { to }, "{from:?} -> {to:?}");
            }
        }
        // F12 brings back the Avro layout used last; the bar brings back the last Bangla mode.
        let mut t = started(Mode::Avro(3));
        t.toggle();
        assert_eq!(t.mode(), Mode::English);
        press(&mut t, F12, mods());
        assert_eq!(t.mode(), Mode::Avro(3));
        t.toggle();
        t.toggle();
        assert_eq!(t.mode(), Mode::Avro(3));
        // The other Ctrl counts too; Right Alt, Win or an extra Shift do not.
        for (m, hit) in [
            (Mods { rctrl: true, lalt: true, ..mods() }, cfg!(bijoy)),
            (Mods { lctrl: true, ralt: true, ..mods() }, false),
            (Mods { win: true, ..ctrl_alt() }, false),
            (Mods { shift: true, ..ctrl_alt() }, false),
        ] {
            let mut t = started(Mode::English);
            assert_eq!(press(&mut t, 0x42, m).0, hit);
        }
    }

    #[test]
    fn installed_choices() {
        let mut t = typing(Config { avro: true, bijoy: false, ..Config::default() });
        t.set_mode(Mode::Avro(0));
        assert!(!press(&mut t, 0x42, ctrl_alt()).0);
        assert_eq!(t.mode(), Mode::Avro(0));
        assert!(!t.modes().iter().any(|m| matches!(m, Mode::Bijoy(_))));
        t.set_mode(Mode::Bijoy(0));
        assert_eq!(t.mode(), Mode::Avro(0));
        assert!(t.modes().iter().all(|m| !mode_name(*m).is_empty()));
    }

    #[test]
    #[cfg(bijoy)]
    fn installed_bijoy_only() {
        let only = Config { avro: false, ..Config::default() };
        let mut t = typing(only.clone());
        assert!(!press(&mut t, F12, mods()).0);
        assert_eq!(t.modes(), [Mode::English, Mode::Bijoy(0), Mode::Bijoy(1)]);
        t.toggle();
        assert_eq!(t.mode(), Mode::Bijoy(0));

        let mut t = started(Mode::Avro(2));
        t.configure(only);
        assert_eq!(t.mode(), Mode::English);
        t.toggle();
        assert_eq!(t.mode(), Mode::Bijoy(0));
        t.configure(Config { bijoy: false, ..Config::default() });
        assert_eq!(t.mode(), Mode::English);
    }

    #[test]
    fn held_shortcut_switches_once() {
        let mut t = started(Mode::English);
        for _ in 0..5 {
            assert_eq!(press(&mut t, F12, mods()), (true, vec![]));
        }
        assert_eq!(t.mode(), Mode::Avro(0));
        assert!(t.release(F12), "the program never saw it go down");
        assert!(!t.release(F12));
        press(&mut t, F12, mods());
        assert_eq!(t.mode(), Mode::English);
    }

    #[test]
    fn right_alt_letters_hide_alt() {
        let taka = [text("৳")];
        let mut t = started(Mode::Avro(2)); // National
        assert_eq!(press(&mut t, RIGHT_ALT, mods()), (true, vec![]));
        assert_eq!(press(&mut t, 0x34, mods()), (true, taka.to_vec()));
        assert_eq!(press(&mut t, 0x73, mods()), (true, vec![Action::WithAlt(0x73)])); // right Alt+F4
        assert_eq!(press(&mut t, 0x20, mods()), (false, vec![]));
        assert!(t.release(RIGHT_ALT));
        assert!(!t.release(RIGHT_ALT));
        assert_eq!(press(&mut t, 0x34, ctrl_alt()).1, taka, "left Ctrl+Alt works like right Alt");

        for mode in [Mode::English, Mode::Avro(0), Mode::Avro(4)] {
            assert!(!press(&mut started(mode), RIGHT_ALT, mods()).0, "{mode:?} has no right Alt letters");
        }

        let mut t = started(Mode::Avro(2));
        press(&mut t, RIGHT_ALT, mods());
        t.window(2); // its release may have gone elsewhere
        assert_eq!(press(&mut t, 0x34, mods()).1, [text("৪")]);
    }

    #[test]
    fn each_window_keeps_its_mode() {
        for (per_window, second) in [(true, Mode::English), (false, Mode::Avro(0))] {
            let mut t = typing(Config { per_window, ..Config::default() });
            t.window(1);
            t.set_mode(Mode::Avro(0));
            t.window(2);
            assert_eq!(t.mode(), second);
            t.window(1);
            assert_eq!(t.mode(), Mode::Avro(0));
        }
    }

    #[test]
    fn avro_types_words() {
        assert_eq!(screen(&mut started(Mode::Avro(0)), "ami banglay"), "আমি বাংলা\u{9df}");
    }

    #[test]
    #[cfg(bijoy)]
    fn bijoy_types_words() {
        assert_eq!(screen(&mut started(Mode::Bijoy(1)), "gfdm"), "আমি");
        assert_eq!(screen(&mut started(Mode::Bijoy(0)), "gfdm"), "Avwg");
    }
}
