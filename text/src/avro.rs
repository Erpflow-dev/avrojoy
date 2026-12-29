// SPDX-License-Identifier: MPL-2.0
//! Avro's key rules: the memory of the current word, its suggestion list, and what each key types.
//! From Avro's 0x60f674 / 0x60da24 (phonetic) and 0x5e8de0 (fixed layouts).

use crate::bijoy::Action;
use crate::layout::{self, Layout};
use crate::{phonetic, suggest};
use std::collections::HashMap;

/// Settings and remembered picks the rules need. The caller keeps them and saves them.
pub struct Options<'a> {
    pub autocorrect: bool,
    /// False until the word list is loaded, so a key never waits for it.
    pub suggest: bool,
    /// English word -> the Bangla word picked last time (Avro's SaveCandidate, default YES).
    pub choices: &'a mut HashMap<String, String>,
    /// Set to true when `choices` changed.
    pub picked: bool,
}

#[derive(Default)]
pub struct Avro {
    /// The English letters of the word being typed right now.
    english: String,
    /// What we already typed for this word; one Backspace erases one of these.
    sent: Vec<char>,
    /// Suggestion list for the word and the picked entry.
    list: Vec<String>,
    sel: usize,
    /// Fixed layouts: recent text typed (Avro keeps 100 characters) and the vowel-forming flag.
    fixed: Vec<char>,
    vowel: bool,
    /// `fixed` began right after Space, Enter or Tab.
    after_space: bool,
}

/// How many characters to erase and what to type so `old` becomes `new`.
fn diff(old: &[char], new: &[char]) -> (usize, String) {
    let same = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    (old.len() - same, new[same..].iter().collect())
}

/// Erase and type only the part that differs.
fn replace(old: &[char], new: &[char], out: &mut Vec<Action>) {
    let (erase, add) = diff(old, new);
    out.extend((0..erase).map(|_| Action::Backspace));
    if !add.is_empty() {
        out.push(Action::Text(add));
    }
}

/// Punctuation Avro cuts off both ends of a word before the dictionary search (0x60c9e0).
const PUNCT: &str = "!\"#%&'()*+,-./:;<=>?@[\\]^_`{|}~";

/// The suggestion list for an English word, in Avro's order (0x60edb8): the autocorrect result,
/// the classic result if different, then dictionary words with the punctuation put back (0x60ece0).
/// A remembered choice is picked first, else the first entry.
fn build_list(english: &str, autocorrect: bool, suggest: bool, choices: &HashMap<String, String>) -> (Vec<String>, usize) {
    let mut list = vec![phonetic::convert(english, autocorrect)];
    if !suggest {
        return (list, 0);
    }
    let core = english.trim_matches(|c| PUNCT.contains(c));
    let start = english.len() - english.trim_start_matches(|c| PUNCT.contains(c)).len();
    let (pre, post) = (phonetic::parse(&english[..start]), phonetic::parse(&english[start + core.len()..]));
    let dict = suggest::words(core).into_iter().map(|w| format!("{pre}{w}{post}"));
    for w in std::iter::once(phonetic::parse(english)).chain(dict) {
        if !list.contains(&w) {
            list.push(w);
        }
    }
    let sel = choices.get(english).and_then(|c| list.iter().position(|w| w == c)).unwrap_or(0);
    (list, sel)
}

/// Avro's "PipeToDot" setting, default YES (0x6109cc): Shift+\ types '.' instead of '|'.
const PIPE_TO_DOT: bool = true;

/// The character a key gives on a US keyboard, the way Avro reads keys (0x60da24).
/// Letters are capital when Shift XOR Caps Lock (0x5163d8); other keys follow Shift only.
fn key_char(vk: u32, shift: bool, caps: bool) -> Option<char> {
    let pick = |plain: char, shifted: char| Some(if shift { shifted } else { plain });
    match vk {
        0x41..=0x5A => {
            let c = char::from_u32(vk).unwrap();
            Some(if shift != caps { c } else { c.to_ascii_lowercase() })
        }
        0x30..=0x39 => {
            let i = (vk - 0x30) as usize;
            pick(b"0123456789"[i] as char, b")!@#$%^&*("[i] as char)
        }
        0x60..=0x69 => char::from_u32(vk - 0x60 + '0' as u32),
        0x6A => Some('*'),
        0x6B => Some('+'),
        0x6D => Some('-'),
        0x6E => Some('.'),
        0x6F => Some('/'),
        0xBA => pick(';', ':'),
        0xBB => pick('=', '+'),
        0xBC => pick(',', '<'),
        0xBD => pick('-', '_'),
        0xBE => pick('.', '>'),
        0xBF => pick('/', '?'),
        0xC0 => pick('`', '~'),
        0xDB => pick('[', '{'),
        0xDC => pick('\\', if PIPE_TO_DOT { '.' } else { '|' }),
        0xDD => pick(']', '}'),
        0xDE => pick('\'', '"'),
        _ => None,
    }
}

/// Fixed layouts read Shift for OEM keys only; letters, digits and , - . = use Shift XOR Caps Lock
/// (Avro's key-name quirk, 0x58b9b4).
fn layout_shift(vk: u32, shift: bool, caps: bool) -> bool {
    if matches!(vk, 0xBA | 0xBF | 0xC0 | 0xDB | 0xDC | 0xDD | 0xDE) { shift } else { shift != caps }
}

// Windows virtual keys.
const BACK: u32 = 0x08;
const TAB: u32 = 0x09;
const ENTER: u32 = 0x0D;
const ESC: u32 = 0x1B;
const SPACE: u32 = 0x20;
const UP: u32 = 0x26;
const DOWN: u32 = 0x28;
const INSERT: u32 = 0x2D;
const DELETE: u32 = 0x2E;

impl Avro {
    /// The word is finished.
    fn clear(&mut self) {
        self.english.clear();
        self.sent.clear();
        self.list.clear();
        self.sel = 0;
    }

    /// The text cursor may have moved: what we typed is no longer just left of it, so never erase it.
    pub fn forget(&mut self) {
        self.clear();
        self.fixed.clear();
        self.vowel = false;
        self.after_space = false;
    }

    /// A space or a number goes to the program itself: the word ends, and the next vowel is a letter, not a sign.
    pub fn pass(&mut self) {
        self.clear();
        self.fixed.clear();
        self.vowel = true;
        self.after_space = true;
    }

    /// Suggestions for the word and the picked one.
    pub fn list(&self) -> (&[String], usize) {
        (&self.list, self.sel)
    }

    /// Type the picked entry in place of what was sent for this word.
    fn show(&mut self, out: &mut Vec<Action>) {
        let new: Vec<char> = self.list[self.sel].chars().collect();
        replace(&self.sent, &new, out);
        self.sent = new;
    }

    fn retype(&mut self, o: &Options, out: &mut Vec<Action>) {
        (self.list, self.sel) = build_list(&self.english, o.autocorrect, o.suggest, o.choices);
        self.show(out);
    }

    /// Types suggestion `i` in place of the word. Avro remembers it right away (0x60fbc0).
    pub fn pick(&mut self, i: usize, o: &mut Options, out: &mut Vec<Action>) {
        if i >= self.list.len() || self.english.is_empty() {
            return;
        }
        self.sel = i;
        self.show(out);
        let pick = &self.list[i];
        if o.choices.get(&self.english) != Some(pick) {
            o.choices.insert(self.english.clone(), pick.clone());
            o.picked = true;
        }
    }

    /// Avro Phonetic. True when the key is used up and must not reach the program.
    pub fn phonetic_key(&mut self, vk: u32, shift: bool, caps: bool, o: &mut Options, out: &mut Vec<Action>) -> bool {
        let listed = self.list.len() > 1 && !self.english.is_empty();
        if listed && matches!(vk, UP | DOWN | TAB) {
            // Up/Down (and Tab) move through the suggestions (0x60f674, 0x60da24).
            let n = self.list.len();
            self.pick(if vk == UP { (self.sel + n - 1) % n } else { (self.sel + 1) % n }, o, out);
            return true;
        }
        if vk == ESC {
            // Esc closes the list and ends the word; used up only while the list shows.
            self.clear();
            return listed;
        }
        if vk == BACK {
            if self.english.chars().count() > 1 {
                self.english.pop();
                self.retype(o, out);
                return true;
            }
            // One letter left: erase all but one character; the real Backspace removes the last (0x60cd80).
            out.extend((1..self.sent.len()).map(|_| Action::Backspace));
            self.clear();
            return false;
        }
        if let Some(c) = key_char(vk, shift, caps) {
            self.english.push(c);
            self.retype(o, out);
            return true;
        }
        if vk == INSERT {
            return true; // Avro swallows Insert in Bangla mode (0x60da24).
        }
        if matches!(vk, SPACE | ENTER | TAB | DELETE) || (0x21..=0x28).contains(&vk) {
            // Space, Enter, Tab, Delete, PgUp/PgDn/End/Home and arrows end the word (0x60f8a8).
            self.clear();
        }
        false
    }

    /// Fixed layouts (Avro's clsGenericLayoutModern, 0x5e8de0). True when the key is used up.
    pub fn fixed_key(&mut self, vk: u32, shift: bool, caps: bool, altgr: bool, l: &Layout, out: &mut Vec<Action>) -> bool {
        if matches!(vk, SPACE | ENTER | TAB) {
            self.pass();
            return false;
        }
        if vk == BACK {
            if self.fixed.pop().is_none() {
                self.after_space = false; // it erases the space itself
            }
            self.vowel = self.fixed.last().map_or(self.after_space, |c| layout::starts_vowel(*c));
            if self.fixed.is_empty() {
                return false;
            }
            out.push(Action::Backspace);
            return true;
        }
        let numpad = (0x60..=0x6F).contains(&vk);
        let text = if numpad && caps { None } else { l.text(vk, layout_shift(vk, shift, caps), altgr) };
        let Some(text) = text else {
            self.forget();
            return false;
        };
        let old = self.fixed.clone();
        layout::compose(&mut self.fixed, text, &mut self.vowel);
        replace(&old, &self.fixed, out);
        let extra = self.fixed.len().saturating_sub(100);
        self.fixed.drain(..extra);
        self.after_space &= extra == 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout;

    fn text(s: &str) -> Action {
        Action::Text(s.into())
    }

    struct Pad {
        avro: Avro,
        choices: HashMap<String, String>,
        picked: bool,
        text: Vec<char>,
    }

    impl Pad {
        fn new() -> Self {
            suggest::preload();
            Pad { avro: Avro::default(), choices: HashMap::new(), picked: false, text: Vec::new() }
        }

        /// One phonetic key without Shift, applied to the simulated text.
        fn press(&mut self, vk: u32) -> (bool, Vec<Action>) {
            let mut out = Vec::new();
            let mut o = Options { autocorrect: true, suggest: true, choices: &mut self.choices, picked: false };
            let used = self.avro.phonetic_key(vk, false, false, &mut o, &mut out);
            self.picked |= o.picked;
            self.apply(&out);
            (used, out)
        }

        fn fixed(&mut self, vk: u32) -> bool {
            let mut out = Vec::new();
            let used = self.avro.fixed_key(vk, false, false, false, &layout::all()[0], &mut out);
            self.apply(&out);
            used
        }

        fn apply(&mut self, out: &[Action]) {
            for a in out {
                match a {
                    Action::Text(t) => self.text.extend(t.chars()),
                    Action::Backspace => drop(self.text.pop()),
                    _ => panic!("Avro only types and erases"),
                }
            }
        }

        fn word(&mut self, english: &str) {
            for c in english.to_ascii_uppercase().chars() {
                self.press(c as u32);
            }
        }

        fn shown(&self) -> String {
            self.text.iter().collect()
        }
    }

    #[test]
    fn diff_keeps_common_start() {
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert_eq!(diff(&c("আম"), &c("আমি")), (0, "\u{9bf}".to_string()));
        assert_eq!(diff(&c("আমি"), &c("অ")), (3, "অ".to_string()));
    }

    #[test]
    fn keys() {
        assert_eq!(key_char(0x41, false, false), Some('a'));
        assert_eq!(key_char(0x4F, true, false), Some('O'));
        assert_eq!(key_char(0x4F, false, true), Some('O'));
        assert_eq!(key_char(0x4F, true, true), Some('o'));
        assert_eq!(key_char(0x31, true, true), Some('!'));
        assert_eq!(key_char(0xDC, true, false), Some('.'));
        assert_eq!(key_char(0x20, false, false), None);
        assert!(layout_shift(0x31, false, true));
        assert!(!layout_shift(0xBA, false, true));
    }

    #[test]
    fn list_starts_with_autocorrect() {
        let none = HashMap::new();
        let (list, _) = build_list("airport", true, true, &none);
        assert_eq!(list[0], phonetic::parse("eyarpOrrT"));
        assert!(list.contains(&phonetic::parse("airport")));
        let (one, _) = build_list("ami", true, false, &none);
        assert_eq!(one, vec![phonetic::parse("ami")]);
    }

    #[test]
    fn letters_replace_the_tail() {
        let mut p = Pad::new();
        assert_eq!(p.press(0x4B), (true, vec![text("ক")])); // k
        assert_eq!(p.press(0x48), (true, vec![Action::Backspace, text("খ")])); // h
    }

    #[test]
    fn down_picks_and_remembers() {
        let mut p = Pad::new();
        p.word("sikkha");
        assert_eq!(p.shown(), "সিক্ষা");
        assert_eq!(p.avro.list().1, 0);
        let at = p.avro.list().0.iter().position(|w| w == "শিক্ষা").expect("the word list has it");
        for _ in 0..at {
            assert!(p.press(0x28).0, "Down is used up while the list shows");
        }
        assert_eq!(p.shown(), "শিক্ষা");
        assert_eq!(p.choices["sikkha"], "শিক্ষা");
        assert!(p.picked);

        p.avro.forget();
        p.text.clear();
        p.word("sikkha");
        assert_eq!(p.shown(), "শিক্ষা", "the pick is remembered");
        assert_eq!(p.avro.list().1, at);
    }

    #[test]
    fn backspace_takes_one_english_letter() {
        let mut p = Pad::new();
        p.word("kh");
        assert!(p.press(0x08).0);
        assert_eq!(p.shown(), "ক");
        let (used, out) = p.press(0x08);
        assert!(!used, "the real Backspace removes the last letter");
        assert_eq!(out, []);
        assert_eq!(p.avro.list().0.len(), 0);
    }

    #[test]
    fn fixed_layout_joins() {
        let mut p = Pad::new();
        for vk in [0x4B, 0xBF, 0x49] {
            assert!(p.fixed(vk)); // Probhat: K, hasanta, I
        }
        assert_eq!(p.shown(), "কই");
        assert!(!p.fixed(0x20), "Space goes through");
        p.text.clear();
        p.fixed(0x41);
        assert_eq!(p.shown(), "আ", "a full vowel at the start of a word");
    }
}
