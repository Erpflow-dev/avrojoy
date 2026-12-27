// SPDX-License-Identifier: MPL-2.0
//! Avro's fixed keyboard layouts (from its .avrolayout files, key data only).
//! Each key has Normal, Shift, AltGr and Shift+AltGr text; the number pad has one.

use std::sync::OnceLock;

pub struct Layout {
    pub name: String,
    pub developer: String,
    /// (virtual key, [normal, shift, altgr, shift+altgr])
    keys: Vec<(u32, [String; 4])>,
}

const FILES: [&str; 5] = [
    include_str!("data/layouts/probhat.txt"),
    include_str!("data/layouts/national_jatiya.txt"),
    include_str!("data/layouts/munir_optima_uni.txt"),
    include_str!("data/layouts/bornona.txt"),
    include_str!("data/layouts/avro_easy.txt"),
];

/// Key names used in .avrolayout files, as Windows virtual keys.
fn vk(name: &str) -> Option<u32> {
    let one = name.as_bytes();
    Some(match name {
        "OEM3" => 0xC0,
        "MINUS" => 0xBD,
        "PLUS" => 0xBB,
        "OEM4" => 0xDB,
        "OEM6" => 0xDD,
        "OEM5" => 0xDC,
        "OEM1" => 0xBA,
        "OEM7" => 0xDE,
        "COMMA" => 0xBC,
        "PERIOD" => 0xBE,
        "OEM2" => 0xBF,
        "NumAdd" => 0x6B,
        "NumDecimal" => 0x6E,
        "NumDivide" => 0x6F,
        "NumMultiply" => 0x6A,
        "NumSubtract" => 0x6D,
        _ if one.len() == 1 && one[0].is_ascii_alphanumeric() => one[0].to_ascii_uppercase() as u32,
        _ if name.len() == 4 && name.starts_with("Num") => 0x60 + name[3..].parse::<u32>().ok()?,
        _ => return None,
    })
}

pub fn all() -> &'static [Layout] {
    static L: OnceLock<Vec<Layout>> = OnceLock::new();
    L.get_or_init(|| {
        FILES
            .iter()
            .map(|f| {
                let mut lines = f.lines();
                let name = lines.next().unwrap_or("").to_string();
                let developer = lines.next().unwrap_or("").to_string();
                let keys = lines
                    .filter_map(|l| {
                        let mut p = l.split('\t');
                        let code = vk(p.next()?)?;
                        let mut v: [String; 4] = Default::default();
                        for (slot, s) in v.iter_mut().zip(p) {
                            *slot = s.to_string();
                        }
                        Some((code, v))
                    })
                    .collect();
                Layout { name, developer, keys }
            })
            .collect()
    })
}

impl Layout {
    /// Text for a key, or None when the layout leaves it empty (the key then types as usual).
    /// The number pad has one entry (Num0.., NumAdd..), used only without Shift/AltGr.
    pub fn text(&self, vk: u32, shift: bool, altgr: bool) -> Option<&str> {
        if (0x60..=0x6F).contains(&vk) && (shift || altgr) {
            return None;
        }
        let (_, v) = self.keys.iter().find(|(k, _)| *k == vk)?;
        let s = &v[shift as usize + 2 * altgr as usize];
        (!s.is_empty()).then_some(s.as_str())
    }

    /// True when some key has a letter on right Alt.
    pub fn has_altgr(&self) -> bool {
        self.keys.iter().any(|(_, v)| !v[2].is_empty() || !v[3].is_empty())
    }

    /// Rows for the layout viewer: (key label, normal, shift).
    pub fn rows(&self) -> Vec<Vec<(char, &str, &str)>> {
        ["`1234567890-=", "QWERTYUIOP[]\\", "ASDFGHJKL;'", "ZXCVBNM,./"]
            .iter()
            .map(|row| {
                row.chars()
                    .filter_map(|c| {
                        let code = match c {
                            '`' => 0xC0,
                            '-' => 0xBD,
                            '=' => 0xBB,
                            '[' => 0xDB,
                            ']' => 0xDD,
                            '\\' => 0xDC,
                            ';' => 0xBA,
                            '\'' => 0xDE,
                            ',' => 0xBC,
                            '.' => 0xBE,
                            '/' => 0xBF,
                            _ => c as u32,
                        };
                        let (_, v) = self.keys.iter().find(|(k, _)| *k == code)?;
                        Some((c, v[0].as_str(), v[1].as_str()))
                    })
                    .collect()
            })
            .collect()
    }
}

const HASANTA: char = '\u{9cd}';
const CHANDRA: char = '\u{981}';

/// Kar -> full vowel (া→আ … ৌ→ঔ), Avro's vowel forming.
fn full_vowel(kar: char) -> Option<char> {
    Some(match kar {
        '\u{9be}' => '\u{986}',
        '\u{9bf}' => '\u{987}',
        '\u{9c0}' => '\u{988}',
        '\u{9c1}' => '\u{989}',
        '\u{9c2}' => '\u{98a}',
        '\u{9c3}' => '\u{98b}',
        '\u{9c7}' => '\u{98f}',
        '\u{9c8}' => '\u{990}',
        '\u{9cb}' => '\u{993}',
        '\u{9cc}' => '\u{994}',
        _ => return None,
    })
}

/// Avro's consonant test for reph (0x4f2310): ক–ন, প–হ, ড় ঢ় য় য, ৎ, ৰ ৱ.
fn consonant(c: char) -> bool {
    matches!(c, '\u{995}'..='\u{9a8}' | '\u{9aa}'..='\u{9b9}' | '\u{9dc}' | '\u{9dd}' | '\u{9df}' | '\u{9ce}' | '\u{9f0}' | '\u{9f1}')
}

/// Avro's kar test (0x4f24cc) leaves out ো, so reph and chandra skip it.
fn kar_for_reorder(c: char) -> bool {
    full_vowel(c).is_some() && c != '\u{9cb}'
}

/// After these characters a kar becomes a full vowel (vowel forming "dead key" is on).
fn starts_vowel(c: char) -> bool {
    c.is_ascii_graphic()
        || matches!(c, '\u{9e6}'..='\u{9ef}' | '\u{985}'..='\u{994}' | '\u{9be}'..='\u{9cc}' | '\u{9e0}'..='\u{9e3}' | '\u{982}' | '\u{983}' | '\u{9ce}' | '\u{964}' | '\u{9f3}' | '\u{9d7}' | '\u{9f2}' | '\u{9f4}'..='\u{9f9}')
}

/// Type one key's `text` onto `buf` with Avro's modern-style rules (clsGenericLayoutModern,
/// 0x5e8de0): vowel forming, kar after hasanta, double hasanta, ya-phala after ra,
/// old-style reph (0x5e8a08) and chandra fix (0x5e893c). `vowel` is the dead-key flag.
pub fn compose(buf: &mut Vec<char>, text: &str, vowel: &mut bool) {
    let last = buf.last().copied();
    let mut chars = text.chars();
    let single = match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    };
    if let Some(kar) = single.filter(|c| full_vowel(*c).is_some()) {
        let full = full_vowel(kar).unwrap();
        if last == Some(HASANTA) {
            buf.pop();
            buf.push(full);
        } else if *vowel {
            buf.push(full);
        } else if last == Some(CHANDRA) && kar_for_reorder(kar) {
            buf.pop();
            buf.extend([kar, CHANDRA]);
        } else {
            buf.push(kar);
        }
    } else if single == Some(HASANTA) && last == Some(HASANTA) {
        buf.push('\u{200c}');
    } else if text == "\u{9cd}\u{9af}" && last == Some('\u{9b0}') && buf.get(buf.len().wrapping_sub(2)) != Some(&HASANTA) {
        buf.extend(['\u{200d}', HASANTA, '\u{9af}']);
    } else if text == "\u{9b0}\u{9cd}" {
        // Old-style reph: র্ moves in front of the consonant (cluster) just typed.
        let mut i = buf.len();
        if i > 0 && buf[i - 1] == CHANDRA {
            i -= 1;
        }
        if i > 0 && kar_for_reorder(buf[i - 1]) {
            i -= 1;
        }
        if i > 0 && consonant(buf[i - 1]) {
            i -= 1;
            while i >= 2 && buf[i - 1] == HASANTA && consonant(buf[i - 2]) {
                i -= 2;
            }
            let tail = buf.split_off(i);
            buf.extend(['\u{9b0}', HASANTA]);
            buf.extend(tail);
        } else {
            buf.extend(text.chars());
        }
    } else {
        buf.extend(text.chars());
    }
    *vowel = buf.last().is_some_and(|c| starts_vowel(*c));
}

#[cfg(test)]
mod tests {
    use super::compose;

    fn typed(keys: &[&str], vowel: bool) -> String {
        let (mut buf, mut v) = (Vec::new(), vowel);
        for k in keys {
            compose(&mut buf, k, &mut v);
        }
        buf.into_iter().collect()
    }

    #[test]
    fn modern_rules() {
        assert_eq!(typed(&["\u{9be}"], true), "\u{986}"); // া at word start -> আ
        assert_eq!(typed(&["\u{995}", "\u{9be}"], true), "\u{995}\u{9be}"); // কা
        assert_eq!(typed(&["\u{995}", "\u{9cd}", "\u{9bf}"], false), "\u{995}\u{987}"); // ক্ + ি -> কই
        assert_eq!(typed(&["\u{995}", "\u{9cd}", "\u{9cd}"], false), "\u{995}\u{9cd}\u{200c}");
        assert_eq!(typed(&["\u{9b0}", "\u{9cd}\u{9af}"], false), "\u{9b0}\u{200d}\u{9cd}\u{9af}"); // র‍্য
        assert_eq!(typed(&["\u{995}", "\u{9cd}", "\u{9a4}", "\u{9b0}\u{9cd}"], false), "\u{9b0}\u{9cd}\u{995}\u{9cd}\u{9a4}"); // র্ক্ত
        assert_eq!(typed(&["\u{995}", "\u{9cb}", "\u{9b0}\u{9cd}"], false), "\u{995}\u{9cb}\u{9b0}\u{9cd}"); // ো stays (Avro quirk)
        assert_eq!(typed(&["\u{995}", "\u{981}", "\u{9be}"], false), "\u{995}\u{9be}\u{981}"); // কঁ + া -> কাঁ
    }

    #[test]
    fn symbols_are_plain_text() {
        let l = super::all();
        assert_eq!(l[1].text(0x37, true, false), Some("&")); // National, Shift+7
        assert_eq!(l[1].text(0xBC, true, false), Some("<"));
        for x in l {
            for (vk, texts) in &x.keys {
                assert!(!texts.iter().any(|s| s.starts_with('&') && s.ends_with(';')), "{}: key {vk:#x} types {texts:?}", x.name);
            }
        }
    }

    #[test]
    fn layouts_load() {
        let l = super::all();
        assert_eq!(l.len(), 5);
        assert_eq!(l[0].name, "Probhat");
        assert_eq!(l[0].text(0x51, false, false), Some("\u{9a6}")); // Q -> দ
        assert_eq!(l[0].text(0x31, true, false), Some("!"));
        assert!(l.iter().all(|x| x.rows().iter().map(|r| r.len()).sum::<usize>() >= 40));
    }

    #[test]
    fn right_alt_letters() {
        let has: Vec<bool> = super::all().iter().map(|l| l.has_altgr()).collect();
        assert_eq!(has, [true, true, true, false, true]); // Bornona has none
    }
}
