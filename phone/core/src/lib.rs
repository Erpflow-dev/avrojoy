//! From a key on the glass to the word being typed. No Android here, so all of it is tested on the PC.

#[cfg(target_os = "android")]
mod android;

use avrojoy_text::bijoy::{Action, builtin_layouts, last_letter};
use avrojoy_text::layout::key_code;
use avrojoy_text::suggest;
use avrojoy_text::typing::{Config, Mode, Mods, Typing, mode_name};

/// Added to a key number when Shift is on. The numbers are those of Windows, as in the typing rules.
pub const SHIFT: u32 = 0x100;
const BACK: u32 = 0x08;
/// So many characters before the cursor does Keyboard.java ask for.
const BEFORE: usize = 40;

/// What the keyboard has to do in the text box, in this order.
#[derive(Debug)]
pub struct Reply {
    /// Finish the word that was underlined before; it is no longer ours.
    pub fresh: bool,
    /// UTF-16 units to delete before the word. Nearly always 0.
    pub delete: usize,
    /// The word being typed, shown underlined. Takes the place of the one before.
    pub word: String,
    /// The word is finished with this key.
    pub over: bool,
    /// False: the keyboard types the key itself.
    pub used: bool,
    /// Suggestions, or the one waiting Bijoy sign.
    pub list: Vec<String>,
    pub chosen: usize,
}

#[derive(Debug, PartialEq)]
pub struct Label {
    pub key: u32,
    pub text: String,
}

pub struct Board {
    typing: Typing,
    /// The underlined word.
    word: Vec<char>,
}

impl Board {
    /// `choices` are the remembered words, as `new_choices` gave them.
    pub fn new(avro: bool, bijoy: bool, choices: &str) -> Board {
        let bijoy = bijoy && Config::default().bijoy;
        let config = Config { avro: avro || !bijoy, bijoy, ..Config::default() };
        Board { typing: Typing::new(config, Mode::Avro(0), 0, suggest::parse_choices(choices)), word: Vec::new() }
    }

    /// The part of `before` in front of our word. None when the word does not stand there any more.
    fn older<'a>(&self, before: &'a str) -> Option<&'a str> {
        let word: String = self.word.iter().collect();
        // Of a long word the app hands over only the end.
        let cut = before.encode_utf16().count() >= BEFORE;
        before.strip_suffix(word.as_str()).or_else(|| (cut && word.ends_with(before)).then_some(""))
    }

    /// Before each key: what stands there now? If it is not what we typed, that word is over, so nothing
    /// that the app or the person wrote is ever erased.
    fn look(&mut self, before: Option<&str>) -> (bool, String) {
        let Some(before) = before else { return (false, String::new()) };
        if let Some(older) = self.older(before) {
            return (false, older.into());
        }
        self.end();
        (true, before.into())
    }

    /// `before` is what stands left of the cursor, the underlined word included. None: the app does not say.
    pub fn key(&mut self, key: u32, before: Option<&str>) -> Reply {
        let (fresh, mut older) = self.look(before);
        if key == BACK && !self.typing.waiting().is_empty() {
            self.typing.drop_waiting(); // the sign is not in the text yet, so only the sign goes
            return self.reply(fresh, 0, false, true);
        }
        let mut out = Vec::new();
        let mut used = self.typing.press(key & !SHIFT, Mods { shift: key & SHIFT != 0, ..Mods::default() }, &mut out);
        let (mut at, mut delete, mut step) = (self.word.len(), 0, 0);
        for a in out {
            match a {
                Action::Text(t) => {
                    for c in t.chars() {
                        self.word.insert(at, c);
                        at += 1;
                    }
                }
                Action::Backspace if at > 0 => {
                    at -= 1;
                    self.word.remove(at);
                }
                // As in a text box, one step goes over a whole letter with its signs.
                Action::Left => {
                    let all: Vec<char> = older.chars().chain(self.word[..at].iter().copied()).collect();
                    step = all.len() - last_letter(&all).unwrap_or(all.len().saturating_sub(1));
                    while at < step {
                        let Some(c) = older.pop() else { break };
                        self.word.insert(0, c);
                        delete += c.len_utf16();
                        at += 1;
                    }
                    at -= step;
                }
                Action::Right => at = (at + step).min(self.word.len()),
                _ => {}
            }
        }
        if key == BACK && !used {
            used = self.word.pop().is_some();
        }
        self.reply(fresh, delete, !used, used)
    }

    /// A tap on suggestion `i`. It also ends the word.
    pub fn pick(&mut self, i: usize, before: Option<&str>) -> Reply {
        let (fresh, _) = self.look(before);
        let Some(word) = self.typing.list().0.get(i).map(|w| w.chars().collect()) else {
            return self.reply(fresh, 0, false, true);
        };
        self.typing.pick(i, &mut Vec::new());
        self.word = word;
        self.typing.forget();
        self.reply(fresh, 0, true, true)
    }

    fn reply(&mut self, fresh: bool, delete: usize, over: bool, used: bool) -> Reply {
        let word = self.word.iter().collect();
        if over {
            self.word.clear();
        }
        let (list, chosen) = match self.typing.waiting() {
            "" => (self.typing.list().0.to_vec(), self.typing.list().1),
            sign => (vec![sign.into()], 0),
        };
        Reply { fresh, delete, word, over, used, list, chosen }
    }

    /// Another box, another keyboard, or the cursor moved: the word is no longer ours.
    pub fn end(&mut self) {
        self.typing.forget();
        self.word.clear();
    }

    fn mode_list(&self) -> Vec<Mode> {
        let phone = |m: &Mode| matches!(m, Mode::English | Mode::Avro(0) | Mode::Bijoy(1));
        self.typing.modes().into_iter().filter(phone).collect()
    }

    /// English and the Bangla keyboards that are on.
    pub fn modes(&self) -> Vec<&'static str> {
        self.mode_list().into_iter().map(mode_name).collect()
    }

    pub fn set_mode(&mut self, i: usize) {
        self.end();
        if let Some(mode) = self.mode_list().get(i) {
            self.typing.set_mode(*mode);
        }
    }

    /// The letter keys of the keyboard in use: rows of (normal, with Shift).
    pub fn rows(&self) -> [Vec<(Label, Label)>; 3] {
        let label = |key, text: &str| Label { key, text: text.into() };
        let Mode::Bijoy(layout) = self.typing.mode() else {
            return ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"].map(|row| {
                let pair = |c: char| (label(c as u32, &c.to_ascii_lowercase().to_string()), label(c as u32 | SHIFT, &c.to_string()));
                row.chars().map(pair).collect()
            });
        };
        let keys = &builtin_layouts()[layout].keys;
        // Two letters of Bijoy lie on keys that a phone has no room for: ঁ on 7, ৎ and ঃ on the backslash.
        ["QWERTYUIOP", "ASDFGHJKL7", "ZXCVBNM\\"].map(|row| {
            let pair = |c: char| {
                let key = key_code(c);
                let normal = if c == '7' { key | SHIFT } else { key };
                (label(normal, &keys[&key].out[(normal != key) as usize]), label(key | SHIFT, &keys[&key].out[1]))
            };
            row.chars().map(pair).collect()
        })
    }

    /// The remembered words as text, once after each new choice.
    pub fn new_choices(&mut self) -> Option<String> {
        self.typing.take_picked().then(|| suggest::format_choices(self.typing.choices()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avrojoy_text::suggest;
    use avrojoy_text::typing::Config;

    const SPACE: u32 = 0x20;
    const BACK: u32 = 0x08;

    /// A text box as Android keeps it: what is finished, and the underlined word behind it.
    struct Phone {
        board: Board,
        done: String,
        word: String,
        /// False: an app that does not tell what stands before the cursor.
        answers: bool,
    }

    impl Phone {
        fn new(mode: &str) -> Phone {
            suggest::preload();
            Phone::with(mode, "")
        }

        fn with(mode: &str, choices: &str) -> Phone {
            let mut board = Board::new(true, true, choices);
            let i = board.modes().iter().position(|m| *m == mode).unwrap();
            board.set_mode(i);
            Phone { board, done: String::new(), word: String::new(), answers: true }
        }

        fn text(&self) -> String {
            format!("{}{}", self.done, self.word)
        }

        fn show(&mut self, r: Reply) -> Reply {
            if r.fresh {
                self.done += &std::mem::take(&mut self.word);
            }
            for _ in 0..r.delete {
                self.done.pop();
            }
            self.word = r.word.clone();
            if r.over || !r.used {
                self.done += &std::mem::take(&mut self.word);
            }
            r
        }

        fn key(&mut self, key: u32) -> Reply {
            let before = self.text();
            let r = self.board.key(key, self.answers.then_some(before.as_str()));
            self.show(r)
        }

        fn pick(&mut self, i: usize) -> Reply {
            let before = self.text();
            let r = self.board.pick(i, self.answers.then_some(before.as_str()));
            self.show(r)
        }

        /// The last reply after these keys.
        fn keys(&mut self, keys: &str) -> Reply {
            keys.chars().map(|c| self.key(code(c))).last().unwrap()
        }
    }

    /// The key of a letter or sign on an American keyboard, with SHIFT where it needs it.
    fn code(c: char) -> u32 {
        match c {
            'a'..='z' => c.to_ascii_uppercase() as u32,
            'A'..='Z' => c as u32 | SHIFT,
            '^' => '6' as u32 | SHIFT,
            ':' => 0xBA | SHIFT,
            ',' => 0xBC,
            _ => panic!("{c}"),
        }
    }

    fn list(r: &Reply) -> Vec<&str> {
        r.list.iter().map(String::as_str).collect()
    }

    #[test]
    fn avro_word() {
        let mut p = Phone::new("Avro Phonetic");
        let r = p.keys("bangla");
        assert_eq!((r.word.as_str(), list(&r), r.chosen, r.used, r.over), ("বাংলা", vec!["বাংলা", "বাঙলা"], 0, true, false));
        assert_eq!((p.done.as_str(), p.word.as_str()), ("", "বাংলা"));
    }

    #[test]
    fn space_ends_the_word() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("ami");
        let r = p.key(SPACE);
        assert_eq!((r.over, r.used, r.list.len()), (true, false, 0));
        assert_eq!((p.done.as_str(), p.word.as_str()), ("আমি", ""));
        // The keyboard types the space itself. The next word is a new one.
        p.done.push(' ');
        p.keys("ami");
        assert_eq!((p.done.as_str(), p.word.as_str()), ("আমি ", "আমি"));
    }

    #[test]
    fn shift_matters() {
        let mut p = Phone::new("Avro Phonetic");
        assert_eq!(p.keys("T").word, "ট");
        assert_eq!(p.keys("t").word, "টত");
    }

    #[test]
    fn signs_of_avro() {
        for (keys, want) in [("ca^d", "চাঁদ"), ("du:kho", "দুঃখ"), ("k,,l", "ক্\u{200c}ল")] {
            let mut p = Phone::new("Avro Phonetic");
            p.keys(keys);
            assert_eq!(p.text(), want, "{keys}");
        }
    }

    #[test]
    fn backspace_goes_back_a_letter() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("bang");
        let r = p.key(BACK);
        assert_eq!((r.word.as_str(), r.used, r.over), ("বান", true, false));
        for _ in 0..3 {
            p.key(BACK);
        }
        assert_eq!(p.text(), "", "the whole word can be taken back");
        assert!(!p.key(BACK).used);
    }

    #[test]
    fn backspace_on_older_text() {
        for mode in Board::new(true, true, "").modes() {
            let mut p = Phone::new(mode);
            p.done = "আমি".into();
            let r = p.key(BACK);
            assert_eq!((r.used, r.word.as_str(), r.delete), (false, "", 0), "{mode}");
            assert_eq!(p.done, "আমি");
        }
    }

    #[test]
    fn tapped_word() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("bangla");
        let r = p.pick(1);
        assert_eq!((r.word.as_str(), r.over, r.used), ("বাঙলা", true, true));
        assert_eq!(p.done, "বাঙলা");
        assert_eq!(p.board.new_choices().as_deref(), Some("bangla\tবাঙলা\n"));
        assert_eq!(p.board.new_choices(), None);
        // The tapped word is finished: the next key starts a new one.
        p.done.push(' ');
        p.keys("ami");
        assert_eq!(p.text(), "বাঙলা আমি");
    }

    #[test]
    fn the_word_that_is_already_there_can_be_tapped() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("bangla");
        let r = p.pick(0);
        assert_eq!((r.word.as_str(), r.over, p.done.as_str()), ("বাংলা", true, "বাংলা"));
    }

    #[test]
    fn a_tap_that_comes_too_late_changes_nothing() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("bangla");
        p.done = std::mem::take(&mut p.word) + " আর";
        let r = p.pick(1);
        assert_eq!((r.fresh, r.word.as_str(), r.delete), (true, "", 0));
        assert_eq!(p.text(), "বাংলা আর");
        assert_eq!(p.board.new_choices(), None);
    }

    #[test]
    fn chosen_again() {
        suggest::preload();
        let mut p = Phone::with("Avro Phonetic", "bangla\tবাঙলা\n");
        let r = p.keys("bangla");
        assert_eq!((r.word.as_str(), r.chosen), ("বাঙলা", 1));
    }

    #[test]
    fn cursor_moved() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("bang");
        let r = p.board.key(code('a'), Some("আমি "));
        assert_eq!((r.fresh, r.word.as_str(), r.delete), (true, "আ", 0));
    }

    #[test]
    fn box_changed_the_text() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("ami");
        let r = p.board.key(code('r'), Some("AMI"));
        assert_eq!((r.fresh, r.word.as_str(), r.delete), (true, "র", 0));
    }

    /// বা|বা: what stands before the cursor is also the end of the word, but the cursor is elsewhere.
    #[test]
    fn cursor_inside_a_word_that_repeats() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("baba");
        let r = p.board.key(code('r'), Some("বা"));
        assert_eq!((r.fresh, r.word.as_str(), r.delete), (true, "র", 0));
    }

    /// The word is longer than what the app hands over, so only its end can be compared.
    #[test]
    fn a_word_longer_than_the_answer() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys(&"ka".repeat(30));
        let all: Vec<u16> = p.text().encode_utf16().collect();
        assert!(all.len() > 40);
        let r = p.board.key(code('k'), Some(&String::from_utf16(&all[all.len() - 40..]).unwrap()));
        assert_eq!((r.fresh, r.word.encode_utf16().count()), (false, all.len() + 1));
    }

    #[test]
    fn box_does_not_answer() {
        let mut p = Phone::new("Avro Phonetic");
        p.answers = false;
        p.keys("ami");
        assert_eq!(p.text(), "আমি");
    }

    #[test]
    fn end_forgets_the_word() {
        let mut p = Phone::new("Avro Phonetic");
        p.keys("ban");
        p.board.end();
        p.done = p.text();
        p.word.clear();
        assert_eq!(p.keys("g").word, "গ");
        assert_eq!(p.text(), "বানগ");
    }

    #[test]
    fn english_is_typed_by_the_keyboard_itself() {
        let mut p = Phone::new("English");
        let r = p.key(code('h'));
        assert_eq!((r.used, r.word.as_str(), r.list.len()), (false, "", 0));
        assert_eq!(p.board.rows()[0][0], (key('Q', "q"), Label { key: 'Q' as u32 | SHIFT, text: "Q".into() }));
        assert_eq!(p.board.rows().map(|r| r.len()), [10, 9, 7]);
    }

    fn key(c: char, text: &str) -> Label {
        Label { key: c as u32, text: text.into() }
    }

    #[test]
    fn bijoy_words() {
        if !Config::default().bijoy {
            return;
        }
        for (keys, want) in [("gfmfv", "আমার"), ("cnfbfv", "সোনার"), ("hfQVf", "বাংলা"), ("kmA", "তর্ম")] {
            let mut p = Phone::new("Bijoy Unicode");
            p.keys(keys);
            assert_eq!(p.text(), want, "{keys}");
        }
    }

    #[test]
    fn bijoy_sign_waits() {
        if !Config::default().bijoy {
            return;
        }
        let mut p = Phone::new("Bijoy Unicode");
        let r = p.keys("d");
        assert_eq!((r.word.as_str(), list(&r), r.used, p.text().as_str()), ("", vec!["ি"], true, ""));
        assert_eq!(p.keys("k").word, "তি");
        // A tap on the waiting sign is no choice.
        p.board.end();
        p.keys("d");
        p.pick(0);
        assert_eq!(p.board.new_choices(), None);
    }

    /// The waiting sign shows above the keys, so Backspace takes the sign and no letter of the text.
    #[test]
    fn backspace_takes_a_waiting_sign() {
        if !Config::default().bijoy {
            return;
        }
        let mut p = Phone::new("Bijoy Unicode");
        p.keys("kfd");
        let r = p.key(BACK);
        assert_eq!((r.used, r.list.len(), p.text().as_str()), (true, 0, "তা"));
        p.key(BACK);
        assert_eq!(p.text(), "ত");
        assert_eq!(p.keys("f").word, "তা");
    }

    #[test]
    fn bijoy_reph_on_older_text() {
        if !Config::default().bijoy {
            return;
        }
        let mut p = Phone::new("Bijoy Unicode");
        p.done = "কম".into();
        let r = p.keys("A");
        assert_eq!((r.delete, r.word.as_str(), p.text().as_str()), (1, "র্ম", "কর্ম"));
        let mut p = Phone::new("Bijoy Unicode");
        p.answers = false;
        assert_eq!(p.keys("A").delete, 0, "nothing is known, so nothing is erased");
    }

    /// Typed letters are not known any more after a Backspace, and older ones never were. `<` is Backspace.
    #[test]
    fn bijoy_reph_goes_before_the_whole_letter() {
        if !Config::default().bijoy {
            return;
        }
        for (older, keys, want) in [
            ("", "jcms<A", "কর্মে"),
            ("", "jmDs<A", "কর্মী"),
            ("", "jgNs<A", "র্ক্ষ"),
            ("কমে", "A", "কর্মে"),
            ("আমি কক্ষে", "A", "আমি কর্ক্ষে"),
            ("ক ", "A", "কর্ "),
        ] {
            let mut p = Phone::new("Bijoy Unicode");
            p.done = older.into();
            for c in keys.chars() {
                p.key(if c == '<' { BACK } else { code(c) });
            }
            assert_eq!(p.text(), want, "{older} {keys}");
        }
    }

    #[test]
    fn backspace_on_a_waiting_sign_keeps_the_key_before_it() {
        if !Config::default().bijoy {
            return;
        }
        let mut p = Phone::new("Bijoy Unicode");
        p.keys("Fd");
        p.key(BACK);
        p.keys("f");
        assert_eq!(p.text(), "আ");
    }

    #[test]
    fn bijoy_letters_on_the_keys() {
        if !Config::default().bijoy {
            return;
        }
        let b = Phone::new("Bijoy Unicode").board;
        let rows = b.rows();
        assert_eq!(rows[1][0], (key('A', "ৃ"), Label { key: 'A' as u32 | SHIFT, text: "র্".into() }));
        assert_eq!(rows[1][3], (key('F', "া"), Label { key: 'F' as u32 | SHIFT, text: "অ".into() }));
        let last = |i: usize| rows[i].last().map(|(a, b)| (a.text.as_str(), b.text.as_str()));
        assert_eq!((last(1), last(2)), (Some(("ঁ", "ঁ")), Some(("ৎ", "ঃ"))));
        assert!(rows.iter().flatten().all(|(a, b)| !a.text.is_empty() && !b.text.is_empty()));
    }

    #[test]
    fn keyboards_that_are_there() {
        assert_eq!(Board::new(true, false, "").modes(), ["English", "Avro Phonetic"]);
        let bijoy = Config::default().bijoy;
        assert_eq!(Board::new(true, true, "").modes().len(), if bijoy { 3 } else { 2 });
        // Never without a Bangla keyboard: the public copy has only Avro.
        let want = if bijoy { "Bijoy Unicode" } else { "Avro Phonetic" };
        assert_eq!(Board::new(false, true, "").modes(), ["English", want]);
    }
}
