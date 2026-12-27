// SPDX-License-Identifier: MPL-2.0
//! Avro Phonetic: English letters to Bangla, driven by OmicronLab's open rule table
//! (avrodict.json, from jsAvroPhonetic). See MECHANICS.md for the rules.

use std::collections::HashMap;
use std::sync::OnceLock;

struct Match {
    suffix: bool,
    negative: bool,
    scope: Scope,
    value: Vec<char>,
}

#[derive(PartialEq)]
enum Scope {
    Punctuation,
    Vowel,
    Consonant,
    Exact,
}

struct Rule {
    matches: Vec<Match>,
    replace: String,
}

struct Pattern {
    find: Vec<char>,
    replace: String,
    rules: Vec<Rule>,
}

struct Table {
    patterns: Vec<Pattern>,
    vowel: Vec<char>,
    consonant: Vec<char>,
    casesensitive: Vec<char>,
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("avrodict.json")).expect("rule table");
        let d = &v["data"];
        let s = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
        let chars = |x: &serde_json::Value| s(x).chars().collect::<Vec<_>>();
        let patterns = d["patterns"]
            .as_array()
            .expect("patterns")
            .iter()
            .map(|p| Pattern {
                find: chars(&p["find"]),
                replace: s(&p["replace"]),
                rules: p["rules"]
                    .as_array()
                    .map(|rs| {
                        rs.iter()
                            .map(|r| Rule {
                                replace: s(&r["replace"]),
                                matches: r["matches"]
                                    .as_array()
                                    .map(|ms| ms.iter().map(parse_match).collect())
                                    .unwrap_or_default(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        Table {
            patterns,
            vowel: chars(&d["vowel"]),
            consonant: chars(&d["consonant"]),
            casesensitive: chars(&d["casesensitive"]),
        }
    })
}

fn parse_match(m: &serde_json::Value) -> Match {
    let scope = m["scope"].as_str().unwrap_or("");
    let (negative, scope) = match scope.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, scope),
    };
    Match {
        suffix: m["type"].as_str() == Some("suffix"),
        negative,
        scope: match scope {
            "punctuation" => Scope::Punctuation,
            "vowel" => Scope::Vowel,
            "consonant" => Scope::Consonant,
            _ => Scope::Exact,
        },
        value: m["value"].as_str().unwrap_or("").chars().collect(),
    }
}

impl Table {
    fn is_vowel(&self, c: char) -> bool {
        self.vowel.contains(&c.to_ascii_lowercase())
    }
    fn is_consonant(&self, c: char) -> bool {
        self.consonant.contains(&c.to_ascii_lowercase())
    }

    /// Does one rule condition hold around text[start..end]?
    fn holds(&self, m: &Match, text: &[char], start: usize, end: usize) -> bool {
        let n = text.len() as isize;
        let chk = if m.suffix { end as isize } else { start as isize - 1 };
        let inside = chk >= 0 && chk < n;
        let cond = match m.scope {
            Scope::Punctuation => {
                !inside || !(self.is_vowel(text[chk as usize]) || self.is_consonant(text[chk as usize]))
            }
            Scope::Vowel => inside && self.is_vowel(text[chk as usize]),
            Scope::Consonant => inside && self.is_consonant(text[chk as usize]),
            Scope::Exact => {
                let len = m.value.len() as isize;
                let (s, e) = if m.suffix { (end as isize, end as isize + len) } else { (start as isize - len, start as isize) };
                // Strict `e < n` as in OmicronLab's reference ports.
                s >= 0 && e < n && text[s as usize..e as usize] == m.value[..]
            }
        };
        cond ^ m.negative
    }
}

/// Avro's autocorrect list (autodict.dct): English word -> phonetic spelling, or itself to keep English.
fn autodict() -> &'static HashMap<&'static str, &'static str> {
    static D: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    D.get_or_init(|| include_str!("data/autodict.txt").lines().filter_map(|l| l.split_once('\t')).collect())
}

/// Avro's case fix before lookups (0x614460): D G N R S T Y Z O I U keep their case,
/// J only with Jo Nukta (off by default), the rest are lower-cased.
fn fix_case(word: &str) -> String {
    word.chars().map(|c| if "DGNRSTYZOIU".contains(c) { c } else { c.to_ascii_lowercase() }).collect()
}

/// Convert one word the way Avro does with autocorrect on (0x614290).
pub fn convert(word: &str, autocorrect: bool) -> String {
    if !autocorrect {
        return parse(word);
    }
    let d = autodict();
    if d.get(word) == Some(&word) {
        return word.to_string(); // entries that map to themselves stay English
    }
    let fixed = fix_case(word);
    if let Some(v) = d.get(fixed.as_str()) {
        return parse(v);
    }
    // shortcut: prefix/suffix split is estimated as "non-alphanumeric at the ends" (0x6146a4 not decoded).
    let start = fixed.find(|c: char| c.is_ascii_alphanumeric()).unwrap_or(fixed.len());
    let end = fixed.rfind(|c: char| c.is_ascii_alphanumeric()).map_or(start, |i| i + 1);
    match d.get(&fixed[start..end]) {
        Some(v) if start < end => format!("{}{}{}", parse(&fixed[..start]), parse(v), parse(&fixed[end..])),
        _ => parse(&fixed),
    }
}

/// Convert phonetic English to Bangla. Text the rules don't know passes through unchanged.
pub fn parse(input: &str) -> String {
    let t = table();
    let text: Vec<char> = input
        .chars()
        .map(|c| if t.casesensitive.contains(&c.to_ascii_lowercase()) { c } else { c.to_ascii_lowercase() })
        .collect();
    let mut out = String::with_capacity(input.len() * 3);
    let mut cur = 0;
    while cur < text.len() {
        let hit = t.patterns.iter().find(|p| text[cur..].starts_with(&p.find));
        match hit {
            Some(p) => {
                let end = cur + p.find.len();
                let rule = p.rules.iter().find(|r| r.matches.iter().all(|m| t.holds(m, &text, cur, end)));
                out.push_str(rule.map_or(&p.replace, |r| &r.replace));
                cur = end;
            }
            None => {
                out.push(text[cur]);
                cur += 1;
            }
        }
    }
    out
}

/// Convert a whole text word by word, for the writing pad.
pub fn convert_text(text: &str, autocorrect: bool) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    let mut word = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_whitespace() {
            out.push_str(&convert(&word, autocorrect));
            word.clear();
            out.push(c);
        } else {
            word.push(c);
        }
    }
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::{convert_text, parse};

    #[test]
    fn sentences() {
        // The table writes য় as one character (U+09DF).
        assert_eq!(parse("ami banglay gan gai"), "আমি বাংলা\u{9df} গান গাই");
        assert_eq!(parse("stbdh bk"), "স্তব্ধ বক");
        assert_eq!(parse("bhl"), "ভ্ল");
        assert_eq!(parse("DD"), "ড্ড");
        assert_eq!(parse("112"), "১১২");
        assert_eq!(parse(".."), "।।");
    }

    #[test]
    fn matches_original_letter_table() {
        // Characters read from Avro Keyboard.exe's letter table at 0x629950..0x629a8c,
        // as used by its converter 0x61747c.
        assert_eq!(parse("$"), "\u{9f3}");
        assert_eq!(parse("0123456789"), "০১২৩৪৫৬৭৮৯");
        assert_eq!(parse("z"), "\u{9af}");
        assert_eq!(parse("Z"), "\u{9cd}\u{9af}");
        assert_eq!(parse(",,"), "\u{9cd}\u{200c}");
        // EnableJoNukta defaults to NO, so J types like j (0x614460).
        assert_eq!(parse("J"), parse("j"));
    }

    #[test]
    fn autocorrect() {
        use super::convert;
        assert_eq!(convert("airport", true), parse("eyarpOrrT"));
        assert_eq!(convert("(airport)", true), format!("({})", parse("eyarpOrrT")));
        assert_eq!(convert(":)", true), ":)");
        assert_eq!(convert("airport", false), parse("airport"));
        assert_eq!(convert("ami", true), parse("ami"));
    }

    #[test]
    fn every_plain_pattern_alone() {
        for p in super::table().patterns.iter().filter(|p| p.rules.is_empty()) {
            let find: String = p.find.iter().collect();
            assert_eq!(parse(&find), p.replace, "pattern {find}");
        }
    }

    #[test]
    fn pad_converts_word_by_word() {
        let want = format!("{}  {}\n{}", parse("ami"), parse("eyarpOrrT"), parse("ja"));
        assert_eq!(convert_text("ami  airport\nja", true), want);
    }
}
