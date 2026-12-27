//! More words for the row above the keys: the rest of a word, a wrong letter put right, the next word.
//! They only ever replace something after a tap.

use avrojoy_text::suggest;
use std::cmp::Reverse;

/// Most common first. Made by tools/words.py from the Google Books Ngram Corpus.
const ENGLISH: &str = include_str!("english.txt");
/// A word and those that come after it most often. Made in the same way.
const PAIRS: &str = include_str!("pairs.txt");
/// Everyday words, roughly in the order in which one needs them. The big word list does not know which are common.
const BANGLA: &str = include_str!("bangla.txt");
/// The big word list has these too. Nobody is offered them, nor longer words made of them.
const RUDE: [&str; 13] =
    ["খানকি", "খানকী", "মাগি", "মাগী", "হারামজাদ", "হারামি", "হারামী", "বেশ্যা", "জারজ", "পোঁদ", "চুদ", "চোদ", "ভোদা"];
/// How many words to offer.
const MOST: usize = 5;
/// For the start of a sentence, and where nothing better is known.
const START: [&str; 3] = ["I", "The", "It"];
const ANYWHERE: [&str; 3] = ["the", "and", "to"];

fn in_word(c: char) -> bool {
    let bangla = matches!(c, '\u{980}'..='\u{9e5}' | '\u{9f0}' | '\u{9f1}' | '\u{200c}' | '\u{200d}');
    bangla || c.is_alphabetic() || matches!(c, '\'' | '’')
}

/// The letters right before the cursor that belong to one word.
pub fn last_word(text: &str) -> &str {
    text[text.trim_end_matches(in_word).len()..].trim_start_matches(['\'', '’']) // a quotation mark is no part of it
}

/// The first few, each only once.
fn first<T: Ord>(mut found: Vec<T>, word: impl Fn(&T) -> String) -> Vec<String> {
    found.sort_unstable();
    let mut out: Vec<String> = Vec::new();
    for w in found.iter().map(word) {
        if out.len() < MOST && !out.contains(&w) && !RUDE.iter().any(|rude| w.starts_with(rude)) {
            out.push(w);
        }
    }
    out
}

/// One letter wrong, missing or too many, or two in the wrong order.
fn slip(a: &str, b: &str) -> bool {
    let same = |(x, y): &(&u8, &u8)| x.eq_ignore_ascii_case(y);
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let front = a.iter().zip(b).take_while(same).count();
    let (a, b) = (&a[front..], &b[front..]);
    let back = a.iter().rev().zip(b.iter().rev()).take_while(same).count();
    match (&a[..a.len() - back], &b[..b.len() - back]) {
        ([_], []) | ([], [_]) | ([_], [_]) => true,
        ([a, b], [c, d]) => same(&(a, d)) && same(&(b, c)),
        _ => false,
    }
}

/// "dont" and "Im" are only written differently.
fn letters(word: &str) -> impl Iterator<Item = u8> {
    word.bytes().filter(|b| *b != b'\'').map(|b| b.to_ascii_lowercase())
}

/// `word` with the capitals of what was typed.
fn dress(typed: &str, word: &str) -> String {
    let capital = |c: char| c.is_uppercase();
    if typed.len() > 1 && typed.contains(capital) && !typed.contains(char::is_lowercase) {
        word.to_uppercase()
    } else if typed.starts_with(capital) {
        word[..1].to_uppercase() + &word[1..]
    } else {
        word.into()
    }
}

/// English words for what stands before the cursor. `mine`: did the person tap this word before?
pub fn english(before: &str, mine: impl Fn(&str) -> bool) -> Vec<String> {
    let typed = last_word(before).replace('’', "'");
    if typed.is_empty() {
        return next(before);
    }
    if before[..before.len() - last_word(before).len()].ends_with(char::is_numeric) {
        return Vec::new(); // 4th
    }
    let long = typed.len();
    let known = ENGLISH.lines().any(|w| w.eq_ignore_ascii_case(&typed));
    let quoted = typed.ends_with('\''); // or the first half of "don't"
    let kind = |w: &str| {
        if !quoted && w.len().abs_diff(long) < 2 && letters(w).eq(letters(&typed)) {
            Some(0)
        } else if w.as_bytes().get(..long).is_some_and(|start| start.eq_ignore_ascii_case(typed.as_bytes())) {
            Some(1)
        } else {
            (long > 2 && !known && !quoted && w.len().abs_diff(long) < 2 && slip(w, &typed)).then_some(2)
        }
    };
    let found = ENGLISH.lines().enumerate().filter_map(|(i, w)| Some((kind(w)?, i, w)));
    let new = found.filter(|(_, _, w)| dress(&typed, w) != typed).map(|(kind, i, w)| (!mine(w), kind, i, w));
    first(new.collect(), |found| dress(&typed, found.3))
}

fn next(before: &str) -> Vec<String> {
    let text = before.trim_end();
    if !text.is_empty() && text.len() == before.len() {
        return Vec::new(); // right behind a number or a sign
    }
    if text.is_empty() || text.ends_with(['.', '!', '?']) || before.ends_with('\n') {
        return START.map(String::from).into();
    }
    let last = last_word(text);
    let after = PAIRS.lines().filter_map(|l| l.split_once(' ')).find(|(word, _)| word.eq_ignore_ascii_case(last));
    let words = after.into_iter().flat_map(|(_, next)| next.split(' ')).chain(ANYWHERE);
    first(words.enumerate().collect(), |(_, w)| w.to_string())
}

/// Longer Bangla words that begin with `stem`.
pub fn bangla(stem: &str, mine: impl Fn(&str) -> bool) -> Vec<String> {
    if stem.chars().count() < 2 {
        return Vec::new();
    }
    let list = if suggest::loaded() { suggest::starting(stem) } else { Vec::new() };
    let words = |fits: &dyn Fn(&str) -> bool| {
        let common = BANGLA.split_whitespace().enumerate().map(|(i, w)| (i, 0, w));
        // Of the others, short words that many longer ones are made of are the common ones.
        let others = list.iter().map(|(w, longer)| (usize::MAX, 1000 * (longer + 1) / w.len().pow(2), *w));
        let found = common.chain(others).filter(|(_, _, w)| *w != stem && fits(w));
        first(found.map(|(i, points, w)| (!mine(w), i, Reverse(points), w)).collect(), |found| found.3.into())
    };
    let exact = words(&|w| w.starts_with(stem));
    if !exact.is_empty() {
        return exact;
    }
    let sound = suggest::sound(stem);
    if sound.is_empty() {
        return exact; // signs without a letter
    }
    words(&|w| suggest::sound(w).starts_with(&sound))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en(before: &str) -> Vec<String> {
        english(before, |_| false)
    }

    fn bn(stem: &str) -> Vec<String> {
        suggest::preload();
        bangla(stem, |_| false)
    }

    fn has(list: &[String], word: &str) {
        assert!(list.iter().any(|w| w == word), "{word} is not in {list:?}");
    }

    #[test]
    fn word_before_the_cursor() {
        for (text, want) in [
            ("", ""),
            ("how are you", "you"),
            ("how are ", ""),
            ("I don't", "don't"),
            ("I don’t", "don’t"),
            ("(hel", "hel"),
            ("আমি বাং", "বাং"),
            ("আমি।", ""),
            ("ক্\u{200c}ল", "ক্\u{200c}ল"),
            ("চাঁদ", "চাঁদ"),
            ("১২ট", "ট"),
            ("he said 'sug", "sug"),
            ("‘আম", "আম"),
            ("'", ""),
        ] {
            assert_eq!(last_word(text), want, "{text}");
        }
    }

    #[test]
    fn english_rest_of_a_word() {
        has(&en("sug"), "suggest");
        has(&en("Why isn't it showing any suggesti"), "suggestions");
        assert_eq!(en("th")[0], "the");
        has(&en("Git"), "GitHub");
        assert!(!en("the").contains(&"the".into()), "it is already there");
        assert!(en("sug").len() <= 5);
        assert!(en("xqzv").is_empty());
    }

    #[test]
    fn english_keeps_the_capitals() {
        assert_eq!(en("Th")[0], "The");
        assert_eq!(en("TH")[0], "THE");
        assert_eq!(en("T")[0], "The", "one capital starts a word, it does not shout");
        has(&en("amer"), "American");
        assert_eq!(en("china")[0], "China");
        assert_eq!(en("i")[0], "I");
        assert!(!en("The").contains(&"The".into()));
        assert!(!en("CHINA").contains(&"CHINA".into()));
    }

    #[test]
    fn a_closing_quotation_mark_stays() {
        for typed in ["'suggest'", "dogs'", "teh’"] {
            assert!(en(typed).is_empty(), "{typed}");
        }
        assert_eq!(en("don'")[0], "don't");
    }

    #[test]
    fn english_wrong_letter() {
        for (typed, want) in [("teh", "the"), ("recieve", "receive"), ("becuase", "because"), ("dont", "don't"), ("Im", "I'm"), ("freind", "friend"), ("definately", "definitely"), ("tomorow", "tomorrow")] {
            assert_eq!(en(typed).first().map(String::as_str), Some(want), "{typed}");
        }
        assert!(!en("form").contains(&"from".into()), "a right word is not put right");
    }

    #[test]
    fn no_rude_words() {
        for word in ["fuck", "shit", "bitch", "ass", "anal", "cum", "penis", "crap", "damn", "damned", "rape", "hell", "vaginal"] {
            assert!(!ENGLISH.lines().chain(PAIRS.split_whitespace()).any(|w| w == word), "{word}");
        }
    }

    /// খান is a name: nobody who types it wants to see খানকি.
    #[test]
    fn no_rude_bangla_words() {
        for stem in ["খান", "খানক", "মাগ", "হারাম", "বেশ্", "জার", "পোঁ", "চুদ", "চোদ"] {
            for word in bn(stem) {
                assert!(!RUDE.iter().any(|rude| word.starts_with(rude)), "{stem}: {word}");
            }
        }
        has(&bn("খান"), "খানা");
    }

    #[test]
    fn english_next_word() {
        assert_eq!(en("thank ")[0], "you");
        assert_eq!(en("Now update the ")[0], "same");
        assert_eq!(en("How ")[0], "to");
        for start in ["", "It works. ", "Really? ", "It works\n"] {
            assert_eq!(en(start), ["I", "The", "It"], "{start:?}");
        }
        assert!(en("nobody knows this wordxyz ").len() >= 3, "the row is not left empty");
        for close in ["12", "It works.", "Hi!", "www.", "4th", "It works.\u{200d}"] {
            assert!(en(close).is_empty(), "{close:?}: no space, no next word");
        }
        assert!(en("me@").is_empty());
        // Never the same word twice.
        for before in ["the ", "to ", "and ", "of "] {
            let mut all = en(before);
            let n = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), n, "{before}");
        }
    }

    #[test]
    fn my_words_come_first() {
        assert_ne!(en("th")[0], "thought");
        assert_eq!(english("th", |w| w == "thought")[0], "thought");
        assert_eq!(english("Th", |w| w == "thought")[0], "Thought");
        suggest::preload();
        assert_ne!(bn("আম")[0], "আমলা");
        assert_eq!(bangla("আম", |w| w == "আমলা")[0], "আমলা");
    }

    #[test]
    fn bangla_rest_of_a_word() {
        for (stem, want) in [("আম", "আমার"), ("বাং", "বাংলা"), ("ধন্য", "ধন্যবাদ"), ("কেম", "কেমন"), ("সরক", "সরকার"), ("বিদ্যা", "বিদ্যালয়"), ("প্রধানম", "প্রধানমন্ত্রী")] {
            has(&bn(stem), &want.replace("\u{9af}\u{9bc}", "\u{9df}"));
        }
        assert!(bn("আ").is_empty(), "one letter says too little");
        assert!(bn("").is_empty());
        for nothing in ["ঢ়ঢ়ঢ়", "্্", "ঁঁ", "\u{200c}\u{200d}"] {
            assert!(bn(nothing).is_empty(), "{nothing}");
        }
        let list = bn("বাংলা");
        assert!(list.len() <= 5 && !list.contains(&"বাংলা".into()), "{list:?}");
    }

    /// সিক্ষ, as someone writes who does not know which স it is.
    #[test]
    fn bangla_letters_that_sound_the_same() {
        has(&bn("সিক্ষ"), "শিক্ষা");
        // But not while there are words written exactly so.
        assert!(bn("সকা").iter().all(|w| w.starts_with("সকা")), "{:?}", bn("সকা"));
    }

    #[test]
    fn every_offered_word_is_written_as_the_keys_write_it() {
        for word in BANGLA.split_whitespace() {
            assert_eq!(last_word(word), word);
            assert!(!word.contains('\u{9bc}'), "{word}: ড়, ঢ় and য় are one letter each");
        }
        assert!(ENGLISH.lines().all(|w| last_word(w) == w && w.is_ascii()));
        assert!(PAIRS.lines().all(|l| l.split(' ').count() > 1));
    }
}
