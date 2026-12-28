//! Finds Bangla writing that will not look right, and how to repair it. Works without Word.

use crate::story::{Char, Class, Edit, Looks, Story, only_font};
use avrojoy_text::codes::{self, Kind, kind, old_codes, own_codes};
use avrojoy_text::suggest::known;

/// One place to repair, with what stands there and what will.
#[derive(Clone, Debug, PartialEq)]
pub struct Repair {
    pub edit: Edit,
    pub before: String,
    pub after: String,
}

fn bangla(c: char) -> bool {
    ('\u{980}'..='\u{9ff}').contains(&c)
}

fn text(part: &[Char]) -> String {
    part.iter().map(|c| c.c).collect()
}

/// What Bijoy codes say in Unicode. None when a code has no known meaning.
fn read(part: &[Char]) -> Option<String> {
    let groups = codes::to_unicode(&part.iter().map(|c| c.c).collect::<Vec<_>>());
    groups.iter().all(|g| g.known).then(|| groups.into_iter().map(|g| g.text).collect())
}

/// A word of the list, or one with a common ending: the list has বাংলা but not বাংলায় or বাংলার.
fn real(word: &str) -> bool {
    const ENDINGS: [&str; 12] = ["র", "\u{9c7}র", "\u{9df}", "\u{9c7}", "কে", "তে", "রা", "দের", "টি", "টা", "ও", "ই"];
    known(word) || ENDINGS.iter().any(|e| word.strip_suffix(e).is_some_and(|stem| stem.chars().count() > 1 && known(stem)))
}

/// Bijoy text marked with a font that shows it as English letters. `doubt`: only the places where it may as well be
/// one English word; without it only the others.
pub fn wrong_font(story: &Story, bijoy: &str, doubt: bool) -> Vec<Repair> {
    let open = |c: &Char| c.class == Class::Text && kind(&story.pieces[c.piece].font) != Some(Kind::Bijoy) && !own_codes(&story.pieces[c.piece].font);
    // English words have no such signs, and no capital behind a small letter.
    let odd = |w: &[Char]| w.iter().any(|c| !c.c.is_ascii()) || w.windows(2).any(|p| p[0].c.is_ascii_lowercase() && p[1].c.is_ascii_uppercase());
    let mut out = Vec::new();
    for part in story.chars.chunk_by(|a, b| open(a) && open(b)).filter(|p| open(&p[0]) && !p.iter().any(|c| bangla(c.c))) {
        let (mut words, mut found, mut long, mut clear) = (0, 0, false, false);
        for word in part.split(|c| c.c.is_whitespace()).filter(|w| w.iter().any(|c| c.c.is_alphabetic()) && !w.iter().any(|c| c.c.is_ascii_digit())) {
            words += 1;
            if read(word).is_some_and(|b| real(b.trim_matches(|c| !bangla(c)))) {
                found += 1;
                // Short English words often read as a Bangla word ("is" as রং), longer ones almost never.
                long |= word.iter().filter(|c| !"().,:;-/'\"[]{}!?*".contains(c.c)).count() >= 4;
                clear |= odd(word);
            }
        }
        if long && found * 2 > words && (clear || found > 1) != doubt {
            let start = part.iter().take_while(|c| c.c.is_whitespace()).count();
            let part = &part[start..];
            let edit = only_font(part, (Some(bijoy.to_string()), None, Looks::Keep));
            out.push(Repair { edit, before: text(part), after: read(part).unwrap_or_default() });
        }
    }
    out
}

/// Unicode Bangla marked with a font that cannot draw it.
pub fn no_bangla(story: &Story, font: &str, draws: impl Fn(&str) -> bool) -> Vec<Repair> {
    let lost: Vec<bool> = story.pieces.iter().map(|p| !draws(&p.bangla)).collect();
    let bad = |c: &Char| c.class == Class::Text && bangla(c.c) && lost[c.piece];
    let parts = story.chars.chunk_by(|a, b| bad(a) && bad(b)).filter(|p| bad(&p[0]));
    parts.map(|p| Repair { edit: only_font(p, (None, Some(font.to_string()), Looks::Keep)), before: text(p), after: text(p) }).collect()
}

/// Typing slips with one clear answer.
pub fn slips(story: &Story) -> Vec<Repair> {
    let mut out = Vec::new();
    for part in story.chars.chunk_by(|a, b| a.class == b.class).filter(|p| p[0].class == Class::Text) {
        let at = |i: usize| part.get(i).map_or(' ', |c| c.c);
        let mut i = 0;
        while i < part.len() {
            let (length, new) = match (at(i), at(i + 1)) {
                ('অ', '\u{9be}') => (2, "আ".to_string()),
                ('\u{9c7}', '\u{9be}') => (2, "\u{9cb}".into()),
                ('\u{9c7}', '\u{9d7}') => (2, "\u{9cc}".into()),
                ('ড', '\u{9bc}') => (2, "\u{9dc}".into()),
                ('ঢ', '\u{9bc}') => (2, "\u{9dd}".into()),
                ('য', '\u{9bc}') => (2, "\u{9df}".into()),
                (a @ ('\u{9be}'..='\u{9cd}' | '\u{9d7}'), b) if a == b => (2, a.into()),
                ('|', next) if i > 0 && bangla(at(i - 1)) && next.is_whitespace() => (1, "।".into()),
                (':', next) if i > 0 && bangla(at(i - 1)) && bangla(next) && known(&around(part, i, 1, "\u{983}")) => (1, "\u{983}".into()),
                ('\u{983}', _) if i == 0 || !bangla(at(i - 1)) || ('০'..='৯').contains(&at(i - 1)) => (1, ":".into()),
                _ => (0, String::new()),
            };
            if length > 0 {
                let font = Some(story.pieces[part[i].piece].bangla.clone()); // named again: Word gives a lone । a Hindi font
                let edit = Edit { text: Some(new.clone()), careful: true, ..only_font(&part[i..i + length], (None, font, Looks::Keep)) };
                out.push(Repair { edit, before: around(part, i, length, &text(&part[i..i + length])), after: around(part, i, length, &new) });
            }
            i += length.max(1);
        }
    }
    out
}

/// The Bangla word around `length` characters at `at`, with `middle` in their place.
fn around(part: &[Char], at: usize, length: usize, middle: &str) -> String {
    let letter = |c: &&Char| bangla(c.c) && !('০'..='৯').contains(&c.c);
    let start = at - part[..at].iter().rev().take_while(letter).count();
    let end = at + length + part[at + length..].iter().take_while(letter).count();
    text(&part[start..at]) + middle + &text(&part[at + length..end])
}

/// Every font really used, and in how many places.
pub fn fonts(stories: &[Story]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for story in stories {
        let font = |c: &Char| if bangla(c.c) { &story.pieces[c.piece].bangla } else { &story.pieces[c.piece].font };
        let seen = |c: &&Char| c.class == Class::Text && !c.c.is_whitespace();
        for part in story.chars.iter().filter(seen).collect::<Vec<_>>().chunk_by(|a, b| font(a) == font(b)) {
            match out.iter_mut().find(|f| f.0 == *font(part[0])) {
                Some(f) => f.1 += 1,
                None => out.push((font(part[0]).clone(), 1)),
            }
        }
    }
    out
}

/// The Bangla fonts in the list that Word keeps for a file, without those that Word takes from inside the file.
/// A font in the list need not be used anywhere.
pub fn bangla_fonts(xml: &str) -> Vec<String> {
    let entries = xml.split("<w:font w:name=\"").skip(1).filter_map(|rest| rest.split("</w:font>").next());
    let names = entries.filter(|e| !e.contains("<w:embed")).filter_map(|e| e.split('"').next());
    names.filter(|f| kind(f).is_some() || own_codes(f)).map(String::from).collect()
}

/// Does the text hold Bijoy (or another old font) and Unicode Bangla?
pub fn mixed(stories: &[Story]) -> bool {
    let any = |test: &dyn Fn(&Story, &Char) -> bool| stories.iter().any(|s| s.chars.iter().any(|c| c.class == Class::Text && test(s, c)));
    any(&|_, c| bangla(c.c)) && any(&|s, c| c.c.is_alphabetic() && !bangla(c.c) && old_codes(&s.pieces[c.piece].font))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "measures a file"]
    fn measure() {
        let text = std::fs::read_to_string(std::env::var("AVROJOY_LINES").unwrap()).unwrap();
        let lines: Vec<&str> = text.lines().filter(|l| l.chars().filter(|c| c.is_alphabetic()).count() >= 4).collect();
        let missed: Vec<&&str> = lines.iter().filter(|l| [false, true].iter().all(|d| wrong_font(&story(&[(l, "Calibri")]), "SutonnyMJ", *d).is_empty())).collect();
        println!("{} lines, {} missed", lines.len(), missed.len());
        for l in missed.iter().take(25) {
            println!("  {l} = {}", read(&story(&[(l, "Calibri")]).chars).unwrap_or_default());
        }
        let words: Vec<&str> = include_str!("../tests/english.txt").lines().collect();
        for shape in [|w: &str| w.to_string(), |w: &str| w[..1].to_uppercase() + &w[1..], |w: &str| w.to_uppercase()] {
            println!("{:?}", words.iter().map(|w| shape(w)).filter(|w| !wrong_font(&story(&[(w, "Calibri")]), "x", false).is_empty()).collect::<Vec<_>>());
        }
    }
    use crate::story::tests::story;

    #[test]
    fn reads_the_bangla_fonts_from_the_list_of_a_file() {
        let xml = r#"<w:fonts><w:font w:name="Arial"><w:sig/></w:font><w:font w:name="SutonnyMJ"/><w:font w:name="AdarshaLipiNormal"/><w:font w:name="Nikosh"/><w:font w:name="ArialMJ"/></w:fonts>"#;
        assert_eq!(bangla_fonts(xml), ["SutonnyMJ", "AdarshaLipiNormal", "Nikosh", "ArialMJ"]);
        assert!(bangla_fonts("").is_empty());
        let inside = r#"<w:font w:name="Mukti"><w:sig/><w:embedRegular r:id="rId1"/></w:font><w:font w:name="Nikosh"><w:sig/></w:font>"#;
        assert_eq!(bangla_fonts(inside), ["Nikosh"], "Word uses the Mukti that is inside the file");
    }

    fn wrong(text: &str) -> Vec<(i32, i32, String)> {
        wrong_font(&story(&[(text, "Calibri")]), "SutonnyMJ", false).into_iter().map(|r| (r.edit.start, r.edit.end, r.after)).collect()
    }
    fn fixed(text: &str) -> String {
        let s = story(&[(text, "Nikosh")]);
        let mut out: Vec<char> = text.chars().collect();
        for r in slips(&s).iter().rev() {
            out.splice(r.edit.start as usize..r.edit.end as usize, r.edit.text.clone().unwrap().chars());
        }
        out.into_iter().collect()
    }

    #[test]
    fn finds_bijoy_in_the_wrong_font() {
        assert_eq!(wrong("Avwg evsjvq"), [(0, 11, "আমি বাংলায়".replace("য়", "\u{9df}"))]);
        assert_eq!(wrong("2q mßvn"), [(0, 7, "২\u{9df} সপ্তাহ".to_string())]);
        assert_eq!(wrong("My name\tevsjv‡`k 12"), [(8, 19, "বাংলাদেশ ১২".to_string())]);
        let r = &wrong_font(&story(&[("evsjv‡`k", "Calibri")]), "SutonnyMJ", false)[0];
        assert_eq!((r.edit.text.as_deref(), r.edit.font.as_deref(), r.edit.bangla.as_deref(), r.edit.looks), (None, Some("SutonnyMJ"), None, Looks::Keep));
        assert_eq!(r.before, "evsjv‡`k");
    }

    #[test]
    fn labels_are_not_bijoy() {
        let taken = |text: &str, doubt| wrong_font(&story(&[(text, "Calibri")]), "SutonnyMJ", doubt).len();
        for label in ["(ii)\tThe contractor shall pay", "(iii)", "(iv)", "(a):", "No.:", "Mob:", "Now:", "(the)"] {
            assert_eq!((taken(label, false), taken(label, true)), (0, 0), "{label}");
        }
        // One plain word alone: shown, but not ticked.
        for word in ["Logo", "five", "evsjv"] {
            assert_eq!((taken(word, false), taken(word, true)), (0, 1), "{word}");
        }
        // Signs that no English word has make it certain.
        for word in ["evsjv‡`k", "wRwbm"] {
            assert_eq!((taken(word, false), taken(word, true)), (1, 0), "{word}");
        }
        assert!(wrong_font(&story(&[("evsjv‡`k", "Kalpurush ANSI")]), "SutonnyMJ", false).is_empty());
    }

    #[test]
    fn leaves_english_and_real_bangla_alone() {
        assert!(wrong("This is a new book, so we go in.").is_empty());
        assert!(wrong("Move it to the evsjv folder now please").is_empty());
        assert!(wrong("12345 +880 (0)").is_empty());
        assert!(wrong("আমি বাংলায়").is_empty());
        assert!(wrong_font(&story(&[("evsjv‡`k", "SutonnyMJ")]), "SutonnyMJ", false).is_empty());
    }

    #[test]
    fn no_english_word_alone_is_taken_for_bijoy() {
        let words: Vec<&str> = include_str!("../tests/english.txt").lines().collect();
        assert_eq!(words.len(), 1000);
        for shape in [|w: &str| w.to_string(), |w: &str| w[..1].to_uppercase() + &w[1..], |w: &str| w.to_uppercase()] {
            let taken: Vec<String> = words.iter().map(|w| shape(w)).filter(|w| !wrong(w).is_empty()).collect();
            assert!(taken.is_empty(), "{taken:?}");
        }
    }

    #[test]
    fn repairs_only_clear_slips() {
        assert_eq!(fixed("অামি"), "আমি");
        assert_eq!(fixed("কে\u{9be}ন"), "কোন");
        assert_eq!(fixed("কে\u{9d7}"), "কৌ");
        assert_eq!(fixed("কাা বিি ক্\u{9cd}ষ"), "কা বি ক্ষ");
        assert_eq!(fixed("বাড\u{9bc}ি আয\u{9bc}"), "বা\u{9dc}ি আ\u{9df}");
        assert_eq!(fixed("আমি যাই| তুমি যাও|"), "আমি যাই। তুমি যাও।");
        assert_eq!(fixed("দু:খ"), "দুঃখ");
        // ঃ as a colon. Alone, it is drawn with a dotted circle.
        assert_eq!(fixed("নাম ঃ ঢাকা\tঃ ১০ঃ৩০"), "নাম : ঢাকা\t: ১০:৩০");
    }

    #[test]
    fn leaves_everything_else() {
        for text in ["ড. রহিম", "নাম:রহিম", "সময়: ১০:৩০".replace("য়", "\u{9df}").as_str(), "ক|খ", "a|b", "কা্া", "দুঃখ", "নামঃ ঢাকা", "চাঁঃ", "নাম | ঠিকানা"] {
            assert_eq!(fixed(text), text);
        }
    }

    #[test]
    fn shows_the_whole_word_of_a_slip() {
        let r = &slips(&story(&[("সে দু:খ পায়", "Nikosh")]))[0];
        assert_eq!((r.before.as_str(), r.after.as_str()), ("দু:খ", "দুঃখ"));
        // Word gives a lone । the Hindi font Mangal, so the font is named again.
        assert_eq!(slips(&story(&[("আমি যাই|", "Nikosh")]))[0].edit.bangla.as_deref(), Some("Nikosh"));
    }

    #[test]
    fn finds_bangla_in_a_font_without_bangla() {
        let s = story(&[("আমি ok", "Arial"), ("তুমি", "Nikosh")]);
        let r = no_bangla(&s, "Kalpurush", |f| f == "Nikosh");
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].edit.start, r[0].edit.end, r[0].edit.font.as_deref(), r[0].edit.bangla.as_deref()), (0, 3, None, Some("Kalpurush")));
    }

    #[test]
    fn counts_fonts_and_sees_a_mix() {
        let a = story(&[("Avwg", "SutonnyMJ"), (" ", "Arial"), ("ok", "Calibri"), ("Avwg", "SutonnyMJ")]);
        assert!(!mixed(std::slice::from_ref(&a)));
        let all = [a, story(&[("আমি", "Nikosh")])];
        assert_eq!(fonts(&all), [("SutonnyMJ".to_string(), 2), ("Calibri".to_string(), 1), ("Nikosh".to_string(), 1)]);
        assert!(mixed(&all));
        assert!(mixed(&[story(&[("B¢j", "AdarshaLipiNormal"), ("আমি", "Nikosh")])]));
    }
}
