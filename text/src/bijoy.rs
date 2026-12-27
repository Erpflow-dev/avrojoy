//! Bijoy typing engine: layout tables + the key-to-text rules (see MECHANICS.md).

use std::collections::HashMap;

pub const QUE_LEN: usize = 20;
const MARK: char = '\u{6}'; // fills the history so old text can't form conjuncts
const ZWNJ: char = '\u{200C}';

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Opt {
    None,
    Delay,
    Xtra,
    MoveL,
    DeInc(i32),
}

impl Opt {
    fn parse(s: Option<&str>) -> Opt {
        match s {
            Some("Delay") => Opt::Delay,
            Some("Xtra") => Opt::Xtra,
            Some("MoveL") => Opt::MoveL,
            Some(s) if s.starts_with("DeInc") => Opt::DeInc(s[5..].parse().unwrap_or(0)),
            _ => Opt::None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: u32,
}

pub struct Key {
    pub out: [String; 2], // normal, shift
    pub opt: [Opt; 2],
}

pub struct Layout {
    pub name: String,
    pub shortcut: Shortcut,
    pub keys: HashMap<u32, Key>,
    pub juks: HashMap<String, String>,
}

/// What the engine wants typed into the focused program, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Text(String),
    Backspace,
    Left,
    Right,
    /// Right Alt was hidden from the program, so send this key together with Alt.
    WithAlt(u32),
    /// A key without a meaning. After it, Alt going up does not open the program's menu.
    Mask,
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Text between `<tag>` and `</tag>` starting at `from`; returns (text, index after the close tag).
fn element<'a>(xml: &'a str, tag: &str, from: usize) -> Option<(&'a str, usize)> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = xml[from..].find(&open)? + from + open.len();
    let e = xml[s..].find(&close)? + s;
    Some((&xml[s..e], e + close.len()))
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let p = format!("{name}=\"");
    let s = tag.find(&p)? + p.len();
    Some(&tag[s..s + tag[s..].find('"')?])
}

// shortcut: hand parser for the fixed KeyLayout XML format the original writes; switch to a real XML crate if layouts from other tools fail to load.
pub fn parse_layout(xml: &str) -> Option<Layout> {
    let name = unescape(element(xml, "Name", 0)?.0);
    let flag = |t: &str| element(xml, t, 0).is_some_and(|(v, _)| v.trim().eq_ignore_ascii_case("true"));
    let shortcut = Shortcut {
        ctrl: flag("Ctrl"),
        alt: flag("Alt"),
        shift: flag("Shift"),
        vk: element(xml, "KeyCode", 0)?.0.trim().parse().ok()?,
    };
    let mut keys = HashMap::new();
    let (keys_xml, _) = element(xml, "Keys", 0)?;
    let mut pos = 0;
    while let Some(s) = keys_xml[pos..].find("<Key ") {
        let s = pos + s;
        let tag_end = s + keys_xml[s..].find('>')?;
        let tag = &keys_xml[s..tag_end];
        let (normal, after) = element(keys_xml, "Normal", tag_end)?;
        let (shift, after) = element(keys_xml, "Shift", after)?;
        if let Some(vk) = attr(tag, "KeyCode").and_then(|v| v.parse().ok()) {
            keys.insert(vk, Key {
                out: [unescape(normal), unescape(shift)],
                opt: [Opt::parse(attr(tag, "Normal_Option")), Opt::parse(attr(tag, "Shift_Option"))],
            });
        }
        pos = after;
    }
    let mut juks = HashMap::new();
    if let Some((juks_xml, _)) = element(xml, "Juks", 0) {
        let mut pos = 0;
        while let Some((seq, after)) = element(juks_xml, "Seq", pos) {
            let Some((out, after)) = element(juks_xml, "Out", after) else { break };
            juks.entry(unescape(seq)).or_insert_with(|| unescape(out));
            pos = after;
        }
    }
    Some(Layout { name, shortcut, keys, juks })
}

/// Where the last letter of a text begins, with its conjunct and signs. None when the text does not end with a consonant.
pub fn last_letter(text: &[char]) -> Option<usize> {
    let consonant = |c: char| matches!(c, 'ক'..='হ' | '\u{9dc}'..='\u{9df}' | 'ৎ');
    let mut at = text.iter().rposition(|&c| !matches!(c, 'ঁ'..='ঃ' | '়' | 'া'..='ৌ' | 'ৗ'))?;
    while at >= 2 && text[at - 1] == '্' && consonant(text[at - 2]) {
        at -= 2;
    }
    consonant(text[at]).then_some(at)
}

pub struct Engine {
    pub layouts: Vec<Layout>,
    /// Active layout, None = English (keys pass through).
    pub cur: Option<usize>,
    /// Last Bangla layout used, restored by a tray click.
    pub def: usize,
    que: Vec<char>,
    /// What really stands before the text cursor, as far as known. `que` follows the original and can differ.
    typed: Vec<char>,
    delay_key: bool,
    delay_timer: i32,
    delay_out: String,
    last_delay_out: String,
}

impl Engine {
    pub fn new(layouts: Vec<Layout>) -> Self {
        Engine {
            layouts,
            cur: None,
            def: 0,
            que: vec![MARK; QUE_LEN],
            typed: Vec::new(),
            delay_key: false,
            delay_timer: 0,
            delay_out: String::new(),
            last_delay_out: String::new(),
        }
    }

    pub fn set_layout(&mut self, cur: Option<usize>) {
        if let Some(i) = cur {
            self.def = i;
        }
        self.cur = cur;
    }

    /// Forget what was typed, because the text cursor may have moved. Keeps the layout choice.
    pub fn forget(&mut self) {
        self.que = vec![MARK; QUE_LEN];
        self.typed.clear();
        self.delay_key = false;
        self.delay_timer = 0;
        self.delay_out.clear();
        self.last_delay_out.clear();
    }

    fn trim_que(&mut self) {
        let n = self.que.len().saturating_sub(QUE_LEN);
        self.que.drain(..n);
    }

    fn reque(&mut self, text: &str) {
        self.que.extend(text.chars());
        self.trim_que();
    }

    /// Put `text` into the history `back` characters before its end (for MoveL keys).
    fn reque_before(&mut self, text: &str, back: usize) {
        let at = self.que.len().saturating_sub(back);
        self.que.splice(at..at, text.chars());
        self.trim_que();
    }

    /// A sign that is typed but stays back until its letter comes, or "".
    pub fn waiting(&self) -> &str {
        if self.delay_key && self.delay_timer == 5 { &self.delay_out } else { "" }
    }

    /// Follows what was sent to the program.
    fn remember(&mut self, sent: &[Action]) {
        for a in sent {
            match a {
                Action::Text(t) => self.typed.extend(t.chars()),
                Action::Backspace => drop(self.typed.pop()),
                _ => self.typed.clear(),
            }
        }
        let old = self.typed.len().saturating_sub(QUE_LEN);
        self.typed.drain(..old);
    }

    /// The last letter with its conjunct and signs. None when not known.
    fn last_letter(&self) -> Option<String> {
        last_letter(&self.typed).map(|at| self.typed[at..].iter().collect())
    }

    /// Takes back the sign that waits. The keys before it still count.
    pub fn drop_waiting(&mut self) {
        let sign = self.waiting().chars().count();
        self.que.truncate(self.que.len().saturating_sub(sign));
        self.delay_key = false;
        self.delay_timer = 0;
        self.delay_out.clear();
        self.last_delay_out.clear();
    }

    fn right(&self, n: usize) -> String {
        self.que[self.que.len().saturating_sub(n)..].iter().collect()
    }

    /// Layout shortcut check. Returns Some(new layout) when `vk` with these modifiers toggles one.
    pub fn shortcut(&mut self, vk: u32, ctrl: bool, alt: bool, shift: bool) -> Option<Option<usize>> {
        let i = self.layouts.iter().position(|l| l.shortcut == Shortcut { ctrl, alt, shift, vk })?;
        if self.cur == Some(i) {
            self.def = i;
            self.cur = None;
        } else {
            self.set_layout(Some(i));
            self.que = vec![MARK; QUE_LEN];
            self.typed.clear();
        }
        Some(self.cur)
    }

    /// One key press (no Ctrl/Alt) with the active layout. Returns None to let the key through untouched.
    pub fn key(&mut self, vk: u32, shift: bool, out: &mut Vec<Action>) -> Option<()> {
        let li = self.cur?;
        match vk {
            8 => self.reque("\u{6}"),
            13 => self.reque("\r\n"),
            32 if !self.layouts[li].keys.contains_key(&32) => self.reque(" "),
            _ => {}
        }
        let start = out.len();
        let Some(key) = self.layouts[li].keys.get(&vk) else {
            self.typed.clear();
            return None;
        };
        let side = shift as usize;
        let (text, opt) = (key.out[side].clone(), key.opt[side]);
        // Typing the letter again is safer than the arrow keys, which leave the cell in Excel.
        let retype = if opt == Opt::MoveL { self.last_letter() } else { None };

        match opt {
            Opt::DeInc(n) if !self.delay_key && self.delay_timer == 4 => {
                // a link key right after a delayed vowel sign: take the sign back, it is re-typed after the next letter
                self.delay_key = true;
                self.delay_timer = 4 + n;
                out.push(Action::Backspace);
            }
            Opt::MoveL => match &retype {
                Some(letter) => out.extend(letter.chars().map(|_| Action::Backspace)),
                None => out.push(Action::Left),
            },
            _ => {}
        }
        if opt == Opt::Delay {
            if self.delay_timer == 5 {
                self.last_delay_out = std::mem::take(&mut self.delay_out);
            }
            self.delay_key = true;
            self.delay_timer = 5;
            self.delay_out = text.clone();
            self.reque(&text);
        } else {
            if opt == Opt::MoveL {
                self.reque_before(&text, if shift { 2 } else { 1 });
            } else {
                self.reque(&text);
            }
            out.push(Action::Text(format!("{text}{}", retype.as_deref().unwrap_or_default())));
            if self.delay_timer > 0 {
                self.delay_timer -= 1;
            }
        }
        if opt == Opt::MoveL && retype.is_none() {
            out.push(Action::Right);
        }
        if opt == Opt::Xtra {
            self.reque("\u{200C}");
        }

        if !self.layouts[li].juks.is_empty() {
            let mut n: i32 = 5;
            loop {
                let seq = self.right(n as usize);
                if let Some(rep) = self.layouts[li].juks.get(&seq).cloned() {
                    if self.delay_timer == 5 {
                        n -= 1; // the delayed sign was never typed, so one less to erase
                    }
                    if self.delay_key && self.delay_timer == 4 && seq == format!("{}{text}", self.delay_out) {
                        n -= 1; // the same for two signs without a letter between them
                        self.last_delay_out.clear();
                        self.delay_out.clear();
                    }
                    if self.delay_timer == 3 {
                        self.last_delay_out.clear();
                        self.delay_out.clear();
                    }
                    if seq.contains(ZWNJ) {
                        n -= 1; // the joiner lives only in the history
                    }
                    for _ in 0..n.max(0) {
                        out.push(Action::Backspace);
                    }
                    if !rep.ends_with(self.last_delay_out.as_str()) {
                        if self.delay_key && !self.last_delay_out.is_empty() && self.delay_timer == 5 {
                            self.delay_key = false;
                            out.push(Action::Text(std::mem::take(&mut self.last_delay_out)));
                        } else if self.delay_key && self.delay_timer == 4 {
                            self.delay_key = false;
                            out.push(Action::Text(std::mem::take(&mut self.delay_out)));
                        }
                    } else {
                        self.last_delay_out.clear();
                        if self.delay_timer == 4 {
                            out.push(Action::Text(std::mem::take(&mut self.delay_out)));
                        }
                    }
                    out.push(Action::Text(rep.clone()));
                    self.reque(&rep);
                    self.delay_key = false;
                    self.delay_timer = 0;
                }
                n -= 1;
                if n < 2 {
                    break;
                }
            }
        }
        if self.delay_key && self.delay_timer == 4 {
            let d = self.delay_out.clone();
            self.reque(&d);
            out.push(Action::Text(d));
            self.delay_key = false;
        }
        self.remember(&out[start..]);
        Some(())
    }
}

/// The bundled layouts: Classic (0) and Unicode (1). Empty in a copy without the layout files.
pub fn builtin_layouts() -> Vec<Layout> {
    #[cfg(bijoy)]
    let files = [include_str!("../layouts/01 Bijoy Classic.xml"), include_str!("../layouts/03 Unicode.xml")];
    #[cfg(not(bijoy))]
    let files: [&str; 0] = [];
    files.into_iter().filter_map(parse_layout).collect()
}

#[cfg(all(test, bijoy))]
mod tests {
    use super::*;

    /// Types `keys` (lowercase = normal, uppercase = Shift) and applies the actions to a text buffer.
    fn type_keys(layout: usize, keys: &str) -> String {
        let mut e = Engine::new(builtin_layouts());
        e.set_layout(Some(layout));
        let mut text: Vec<char> = Vec::new();
        let mut caret = 0;
        for c in keys.chars() {
            let mut acts = Vec::new();
            let vk = c.to_ascii_uppercase() as u32;
            if e.key(vk, c.is_ascii_uppercase(), &mut acts).is_none() {
                text.insert(caret, c);
                caret += 1;
            }
            for a in acts {
                match a {
                    Action::Text(t) => t.chars().for_each(|ch| {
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

    #[test]
    fn layouts_load() {
        let l = builtin_layouts();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].name, "Bijoy Classic");
        assert_eq!(l[0].shortcut, Shortcut { ctrl: true, alt: true, shift: false, vk: 66 });
        assert_eq!(l[1].shortcut.vk, 86);
        assert_eq!(l[0].juks.len(), 433);
        assert_eq!(l[1].keys[&68].opt[0], Opt::Delay);
        assert_eq!(l[1].keys[&71].opt[0], Opt::DeInc(2));
        assert_eq!(l[0].keys[&71].out[0], "&");
    }

    #[test]
    fn unicode_words() {
        assert_eq!(type_keys(1, "jf"), "কা");
        assert_eq!(type_keys(1, "dk"), "তি"); // i-sign typed first, lands after ta
        assert_eq!(type_keys(1, "cj"), "কে");
        assert_eq!(type_keys(1, "djgk"), "ক্তি"); // i-sign before a conjunct
        assert_eq!(type_keys(1, "gf"), "আ"); // link + aa = independent aa
        assert_eq!(type_keys(1, "jmA"), "কর্ম"); // reph moves before ma
        assert_eq!(type_keys(1, "gfdm"), "আমি");
        assert_eq!(type_keys(1, "hfQVf"), "বাংলা");
    }

    /// Arrow keys leave the cell in Excel, and step over one letter or a whole conjunct, as each program likes.
    #[test]
    fn reph_needs_no_arrow_keys() {
        let mut e = Engine::new(builtin_layouts());
        e.set_layout(Some(1));
        let mut acts = Vec::new();
        for (vk, shift) in [(74, false), (77, false), (65, true)] {
            e.key(vk, shift, &mut acts); // j m A
        }
        assert_eq!(acts[2..], [Action::Backspace, Action::Text("র্ম".into())]);
        assert_eq!(type_keys(1, "jmfA"), "কর্মা"); // also after the vowel sign
        assert_eq!(type_keys(1, "jgNA"), "র্ক্ষ"); // before the whole conjunct
        assert_eq!(type_keys(1, "hdmA"), "বর্মি"); // with an i-sign typed first
        // Odd orders, where the history of the original differs from the text: nothing else may be erased.
        for keys in ["aZA", "DAA", "mcfA"] {
            let shown = type_keys(1, &format!("fff{keys}"));
            assert!(shown.starts_with("াাা"), "{keys}: {shown}");
        }
        // Nothing known about the letter before the cursor: as before.
        e.forget();
        acts.clear();
        e.key(65, true, &mut acts);
        assert_eq!(acts, [Action::Left, Action::Text("র্".into()), Action::Right]);
    }

    #[test]
    fn classic_conjunct() {
        // Classic writes SutonnyMJ codes: g + f gives "Av" (independent aa)
        assert_eq!(type_keys(0, "gf"), "Av");
        assert_eq!(type_keys(0, "j"), "K");
        assert_eq!(type_keys(0, "gfdm"), "Avwg"); // "আমি" in SutonnyMJ codes
    }

    #[test]
    fn shortcut_toggles() {
        let mut e = Engine::new(builtin_layouts());
        assert_eq!(e.shortcut(86, true, true, false), Some(Some(1)));
        assert_eq!(e.shortcut(86, true, true, false), Some(None));
        assert_eq!(e.def, 1);
        assert_eq!(e.shortcut(66, true, false, false), None);
    }

    #[test]
    fn forget_stops_joining() {
        let mut e = Engine::new(builtin_layouts());
        e.set_layout(Some(0));
        let mut acts = Vec::new();
        for vk in [74, 71] {
            e.key(vk, false, &mut acts); // j g
        }
        e.forget();
        acts.clear();
        e.key(74, false, &mut acts); // j again, now a new letter
        assert_eq!(acts, [Action::Text("K".into())]);
    }
}
