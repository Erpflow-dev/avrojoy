// SPDX-License-Identifier: MPL-2.0
//! Dictionary suggestions from Avro's word database (160k words + 749 suffixes, stored compressed).
//! Loaded once on a background thread; lookups are binary searches over a sorted index.
//! Avro's flow (0x60edb8): whole-word matches for the word (0x608720), words + suffix
//! for each known English suffix (0x60c1ac), sorted by edit distance to the classic result (0x5e9ecc).

use std::collections::HashMap;
use std::sync::OnceLock;

/// Avro's candidate cache covers words up to 50 letters (0x60edb8 checks < 0x33).
pub const MAX_LETTERS: usize = 50;

struct Dict {
    /// (spelling key, word), sorted by key.
    index: Vec<(Box<str>, &'static str)>,
    /// English suffix -> Bangla suffix (Database.db3 table "Suffix").
    suffix: HashMap<&'static str, &'static str>,
}

static DICT: OnceLock<Dict> = OnceLock::new();

fn dict() -> &'static Dict {
    DICT.get_or_init(|| {
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(include_bytes!("data/words.z")).unwrap_or_default();
        let text: &'static str = Box::leak(String::from_utf8(raw).unwrap_or_default().into_boxed_str());
        let (mut index, mut suffix, mut table) = (Vec::new(), HashMap::new(), "");
        for line in text.lines().filter(|l| !l.is_empty()) {
            if let Some(t) = line.strip_prefix('#') {
                table = t;
            } else if table == "Suffix" {
                if let Some((e, b)) = line.split_once('\t') {
                    suffix.insert(e, b);
                }
            } else {
                index.push((sound(line).into_boxed_str(), line));
            }
        }
        index.sort_unstable();
        Dict { index, suffix }
    })
}

/// A loose spelling key standing in for Avro's per-letter regex (0x509540, not fully decoded):
/// letters phonetic typing can't tell apart fold together, and hasanta/joiners/ঁ/ঃ are optional.
pub fn sound(word: &str) -> String {
    word.chars()
        .filter_map(|c| {
            Some(match c {
                '\u{9cd}' | '\u{200c}' | '\u{200d}' | '\u{981}' | '\u{983}' => return None,
                '\u{9b6}' | '\u{9b7}' => '\u{9b8}', // শ ষ -> স
                '\u{9a3}' => '\u{9a8}',             // ণ -> ন
                '\u{988}' => '\u{987}',             // ঈ -> ই
                '\u{98a}' => '\u{989}',             // ঊ -> উ
                '\u{9c0}' => '\u{9bf}',             // ী -> ি
                '\u{9c2}' => '\u{9c1}',             // ূ -> ু
                '\u{9af}' => '\u{99c}',             // য -> জ
                '\u{9dc}' | '\u{9dd}' => '\u{9b0}', // ড় ঢ় -> র
                '\u{9ce}' => '\u{9a4}',             // ৎ -> ত
                '\u{999}' => '\u{982}',             // ঙ -> ং
                _ => c,
            })
        })
        .collect()
}

/// Dictionary words with the same spelling key as `bangla`.
fn exact(bangla: &str) -> Vec<&'static str> {
    let k = sound(bangla);
    if k.is_empty() {
        return Vec::new();
    }
    let idx = &dict().index;
    let start = idx.partition_point(|(x, _)| **x < *k);
    idx[start..].iter().take_while(|(x, _)| **x == *k).map(|(_, w)| *w).collect()
}

/// Words that sound like `stem` at their beginning. With each, how many longer words begin like it.
pub fn starting(stem: &str) -> Vec<(&'static str, usize)> {
    let k = sound(stem);
    if k.is_empty() {
        return Vec::new();
    }
    let idx = &dict().index;
    let all = &idx[idx.partition_point(|(x, _)| **x < *k)..];
    let all = &all[..all.partition_point(|(x, _)| x.starts_with(&*k))];
    let mut out: Vec<_> = all.iter().map(|(_, w)| (*w, 0)).collect();
    // The list is sorted, so the beginnings of a word are the last ones before it that still fit.
    let mut open: Vec<usize> = Vec::new();
    for (i, (x, _)) in all.iter().enumerate() {
        while open.last().is_some_and(|&o| !x.starts_with(&*all[o].0)) {
            open.pop();
        }
        open.iter().for_each(|&o| out[o].1 += 1);
        open.push(i);
    }
    out
}

/// Join a dictionary word and a suffix as Avro does (0x60c1ac).
fn join(word: &str, suffix: &str) -> String {
    let last = word.chars().last().unwrap_or(' ');
    let vowel_end = matches!(last, '\u{985}'..='\u{994}' | '\u{9be}'..='\u{9cc}');
    let kar_start = suffix.chars().next().is_some_and(|c| matches!(c, '\u{9be}'..='\u{9cc}'));
    if vowel_end && kar_start {
        format!("{word}\u{9df}{suffix}") // য় between a vowel and a kar
    } else if let Some(stem) = word.strip_suffix('\u{9ce}') {
        format!("{stem}\u{9a4}{suffix}") // ৎ + suffix -> ত + suffix
    } else {
        format!("{word}{suffix}")
    }
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != *cb) as usize).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// Dictionary suggestions for an English word without surrounding punctuation, closest first.
pub fn words(english: &str) -> Vec<String> {
    let n = english.chars().count();
    if n == 0 || n > MAX_LETTERS {
        return Vec::new();
    }
    let parse = crate::phonetic::parse;
    let classic = parse(english);
    let mut out: Vec<String> = exact(&classic).into_iter().map(String::from).collect();
    let lower = english.to_ascii_lowercase();
    for (i, _) in english.char_indices().skip(2) {
        if let Some(suf) = dict().suffix.get(&lower[i..]) {
            out.extend(exact(&parse(&english[..i])).into_iter().map(|w| join(w, suf)));
        }
    }
    out.sort();
    out.dedup();
    out.sort_by_cached_key(|w| distance(w, &classic));
    out
}

/// True for a word of the list, spelled exactly so.
pub fn known(word: &str) -> bool {
    exact(word).contains(&word)
}

/// Every word of the list.
pub fn all_words() -> impl Iterator<Item = &'static str> {
    dict().index.iter().map(|(_, word)| *word)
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

/// Warm up the dictionary off the typing thread.
pub fn preload() {
    dict();
}

/// True once the word list is in memory. Never loads it.
pub fn loaded() -> bool {
    DICT.get().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_as_text() {
        let c: HashMap<String, String> = [("sikkha", "শিক্ষা"), ("ami", "আমি")].map(|(a, b)| (a.into(), b.into())).into();
        assert_eq!(parse_choices(&format_choices(&c)), c);
        assert_eq!(parse_choices("no tab\na\tb\n\t\n"), HashMap::from([("a".into(), "b".into())]));
    }

    #[test]
    fn finds_words() {
        assert!(words("bangla").iter().any(|w| w == "বাংলা"));
        assert!(words("sikkha").iter().any(|w| w == "শিক্ষা"));
        assert!(words("x".repeat(51).as_str()).is_empty());
    }

    #[test]
    fn words_that_begin_like_this() {
        let list = starting("ধন্যব");
        let longer = |word: &str| list.iter().find(|(w, _)| *w == word).map(|(_, n)| *n);
        assert!(longer("ধন্যবাদ") > longer("ধন্যবাদান্তে"), "{list:?}");
        assert_eq!(longer("ধন্য"), None);
        let all = starting("প্রথ");
        for (i, (word, longer)) in all.iter().enumerate() {
            assert_eq!(all[i + 1..].iter().filter(|(w, _)| sound(w).starts_with(&sound(word))).count(), *longer, "{word}");
        }
        assert!(starting("সিক্ষ").iter().any(|(w, _)| *w == "শিক্ষক"), "letters that sound the same");
        assert_eq!((starting(""), starting("\u{9cd}")), (Vec::new(), Vec::new()));
    }

    #[test]
    fn suffixes() {
        assert_eq!(join("বাংলা", "\u{9c7}"), "বাংলা\u{9df}\u{9c7}");
        assert_eq!(join("জগ\u{9ce}", "\u{9c7}"), "জগ\u{9a4}\u{9c7}");
        assert!(words("banglar").iter().any(|w| w == "বাংলার"), "{:?}", words("banglar"));
        assert_eq!(distance("কথা", "কথ"), 1);
    }

    #[test]
    fn loaded_after_preload() {
        preload();
        assert!(loaded());
    }
}
