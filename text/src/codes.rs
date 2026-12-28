//! Bijoy text and Unicode Bangla. Bijoy fonts such as SutonnyMJ draw Bangla on the places of English letters
//! and signs, in the order the eye sees them; Unicode keeps the order of speaking.

use std::collections::HashMap;
use std::sync::LazyLock;

/// One letter with its signs, or one other character. `at` is its first character in the source.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub at: usize,
    pub text: String,
    /// False for a code without a known meaning. It is left as it is.
    pub known: bool,
}

/// Codes that draw whole letters. The four at the end carry a vowel sign as well.
static LETTERS: Table = LazyLock::new(|| table("K ক L খ M গ N ঘ O ঙ P চ Q ছ R জ S ঝ T ঞ U ট V ঠ W ড X ঢ Y ণ Z ত _ থ ` দ a ধ b ন c প d ফ e ব f ভ g ম h য i র j ল k শ l ষ m স n হ \
    o \u{9dc} p \u{9dd} q \u{9df} r ৎ A অ Av আ B ই C ঈ D উ E ঊ F ঋ G এ H ঐ I ও J ঔ \
    ° ক্ক ± ক্ট ² ক্ষ্ম ³ ক্ত ´ ক্ম µ ক্র ÿ ক্ষ ¶ ক্ষ · ক্স ¹ গ্গ º গ্দ » গ্ধ ¼ ঙ্ক ½ ঙ্গ ¾ জ্জ À জ্ঝ Á জ্ঞ Â ঞ্চ Ã ঞ্ছ Ä ঞ্জ Å ঞ্ঝ Æ ট্ট Ç ড্ড È ণ্ট É ণ্ঠ Ð ণ্ড Ê ণ্ড \
    Ë ত্ত Ì ত্থ Î ত্র Ï দ্দ × দ্ধ Ø দ্ব Ù দ্ম Ú ন্ঠ Û ন্ড Ü ন্ধ Ý ন্স Þ প্ট ß প্ত à প্প á প্স â ব্জ ã ব্দ ä ব্ধ å ভ্র ç ম্ফ é ল্ক ê ল্গ ë ল্ট ì ল্ড í ল্প î ল্ফ \
    ð শ্চ ñ শ্ছ ò ষ্ণ ó ষ্ট ô ষ্ঠ õ ষ্ফ ö স্খ ÷ স্ট ù স্ফ ý হ্ন þ হ্ম ¸ গু ï শু û হু ü হৃ"));
/// The left half of a letter, waiting for the next one.
static HALVES: Table = LazyLock::new(|| table("š ন › ন ” চ • ঙ ˜ দ ™ দ ¤ ম ® ষ ¯ স"));
/// Drawn under or behind the letter before it.
static JOINED: Table = LazyLock::new(|| table("‹ ক Œ ক্র ‘ তু ’ থ œ ন è ন ¡ ব ¦ ব ^ ব Ÿ ব ¢ ভ £ ভ্র ¥ ম § ম ¨ য ª র « র Ö র ¬ ল ø ল Í ত ¿ ত্র ú প \u{ad} ল"));
/// Joined letters that need two codes and do not follow from the rules in `join`.
static PAIRS: Table = LazyLock::new(|| table("•L ঙ্খ •N ঙ্ঘ •g ঙ্ম •ÿ ঙ্ক্ষ ”P চ্চ ”Q চ্ছ ”T চ্ঞ ˜M দ্গ ˜N দ্ঘ ™¢ দ্ভ ™£ দ্ভ্র ›U ন্ট šÍ ন্ত š¿ ন্ত্র š’ ন্থ ›` ন্দ ›Ø ন্দ্ব š^ ন্ব \
    ¤œ ম্ন ¤ú ম্প ¤^ ম্ব ¤¢ ম্ভ ¤£ ম্ভ্র ¤§ ম্ম ¤ø ম্ল ®‹ ষ্ক ®Œ ষ্ক্র ®ú ষ্প ®§ ষ্ম ¯‹ স্ক ¯Œ স্ক্র ¯Í স্ত ¯¿ স্ত্র ¯’ স্থ ¯œ স্ন ¯ú স্প ¯^ স্ব ¯§ স্ম ¯ª স্র ¯ø স্ল nè হ্ণ ÿè ক্ষ্ণ"));
/// Signs that mean the same alone.
static SIGNS: Table = LazyLock::new(|| table("s ং t ঃ u ঁ v া w ি x ী y ু z ু æ ু ~ ূ ƒ ূ „ ৃ ‡ ে † ে ‰ ৈ ˆ ৈ Š ৗ & ্ © র্ | । \\ ॥ $ ৳ Ò “ Ó ” Ô ‘ Õ ’ Ñ —"));
/// After these the signs for ু ূ ৃ sit lower and have their own codes.
const DEEP: &str = "K°±è¬ÿ¶³µO¼«PQTSÀÁÂÃUÆVWÇXÈÉÐÊZË×¢ÛÚÍ’ÜßÞdäfçéîðñ‹Œóôõòùë÷»þ";
/// Letters ending in র, with their own signs for ু and ূ.
const RA: &str = "iªÖÎå£";
/// AdarshaLipi and its sister fonts have a coding of their own. A text that ends in a hasanta waits for the next
/// letter, one that begins with it is drawn under the letter before.
static ADARSHA: Table = LazyLock::new(|| table("L ক M খ N গ O ঘ P ঙ Q চ R ছ S জ T ঝ U ঞ V ট W ঠ X ড Y ঢ Z ণ a ত b থ c দ d ধ e ন f প g ফ h ব i ভ j ম k য l র m ল n শ o ষ p স q হ \
    r ক্ষ s \u{9dc} t \u{9dd} u \u{9df} v ৎ A অ B আ C ই D ঈ E উ F ঊ G ঋ H এ I ঐ J ও K ঔ \
    ‚ ক্ক ƒ ক্ট „ ক্স … গু † গ্ন ‡ গ্ধ ˆ ঙ্ক ‰ ঙ্গ Š চ্ঞ ‹ জ্জ Œ জ্ঝ ‘ জ্ঞ ’ ঞ্চ “ ঞ্ছ ” ঞ্জ • ঞ্ঝ – ট্ট — ড্ড ˜ ণ্ঠ ™ ণ্ড š ত্ত › ত্থ œ ত্র Ÿ দ্দ Ü দ্ধ Þ দ্ধ্ব à দ্ব á দ্ভ â দ্র \
    ã ন্ঠ ä ন্ড å ন্ধ æ ন্ন ç প্ত è প্প é ফ্র ê ব্জ ë ব্দ ì ব্ধ î ব্ব ï ভ্র ð ম্ব ñ ম্ভ ò ম্ভ্র ó ল্ক ô ল্ড õ ল্ল ö শু ÷ শ্ত ø ষ্ট ù ষ্ঠ ú স্ক û স্ক্র ü স্ব ý হু þ হ্ম \
    ³ গ্ ´ জ্ µ চ্ ¶ ঙ্ · ঞ্ ¸ ণ্ ¾ ন্ ¿ ন্ Ã প্ Ç ম্ Ò ল্ Õ শ্ Ö ষ্ × ষ্ Ø স্ Ù স্ \
    ¹ ্ত º ্তু » ্ত্র ¼ ্দ ½ ্ধ À ্ন Á ্ন Ä ্ব Å ্ব Æ ্ব È ্ম É ্য Ê ্র Ë ্র Ì ্র Ð ্র Ó ্ল Ô ্ল Û ্থ Ú ্"));
/// Its vowel signs and what means the same alone.
static ADARSHA_SIGNS: Table = LazyLock::new(|| table("¡ া ¢ ি £ ী ¤ ু ¥ ু § ূ ¨ ূ ª ৃ « ৃ ® ে \u{ad} ে ¯ ৈ ° ৈ ± ৗ w ং x ঃ y ঁ z । Ñ র্ | . \" ‘ ' ’ $ ৳ ^ × ` ÷ _ —"));
/// Same picture, other number; some programs write these.
static TWINS: Table = LazyLock::new(|| table("ˉ ¯ μ µ ∙ ·"));

/// Code to text, and text to code.
type Table = LazyLock<(HashMap<char, &'static str>, HashMap<&'static str, &'static str>)>;

/// Of two codes for the same text the first one is written.
fn table(pairs: &'static str) -> (HashMap<char, &'static str>, HashMap<&'static str, &'static str>) {
    let (mut read, mut write) = (HashMap::new(), HashMap::new());
    let mut words = pairs.split_whitespace();
    while let (Some(code), Some(text)) = (words.next(), words.next()) {
        if let (Some(c), None) = (code.chars().next(), code.chars().nth(1)) {
            read.insert(c, text);
        }
        write.entry(text).or_insert(code);
    }
    (read, write)
}

fn meaning(table: &Table, code: char) -> Option<&'static str> {
    table.0.get(&code).copied()
}

fn code(table: &Table, text: &str) -> Option<&'static str> {
    table.1.get(text).copied()
}

fn letter(c: char) -> bool {
    matches!(c, 'অ'..='হ' | 'ৎ' | '\u{9dc}'..='\u{9df}')
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Unicode,
    Bijoy,
}

/// What a font is for, by its name. None: not a Bangla font, or one with a coding of its own.
pub fn kind(font: &str) -> Option<Kind> {
    let name = font.to_lowercase();
    match name.as_str() {
        _ if own_codes(font) => None,
        _ if name.ends_with("omj") => Some(Kind::Unicode),
        _ if name.ends_with("mj") => Some(Kind::Bijoy),
        "kalpurush" | "solaimanlipi" | "siyam rupali" | "ekushey lohit" | "adorsholipi" | "aponalohit" | "bangla" | "bensen" | "bensenhandwriting"
        | "jamrul" | "mukti" | "muktinarrow" | "sagar" | "mitra mono" | "vrinda" | "shonar bangla" | "noto sans bengali" | "noto serif bengali"
        | "hind siliguri" | "li alinur kobita" | "lohit bengali" => Some(Kind::Unicode),
        _ if name.starts_with("nikosh") => Some(Kind::Unicode),
        _ => None,
    }
}

/// Bangla fonts that draw some letters on other places than SutonnyMJ.
pub fn own_codes(font: &str) -> bool {
    adarsha(font) || matches!(font.to_lowercase().as_str(), "arialmj" | "bijoychangmamj" | "kalpurush ansi" | "siyam rupali ansi")
}

/// Fonts of the AdarshaLipi family.
pub fn adarsha(font: &str) -> bool {
    font.to_lowercase().starts_with("adarshalipi")
}

/// Can text in this font be turned into Unicode?
pub fn old_codes(font: &str) -> bool {
    adarsha(font) || kind(font) == Some(Kind::Bijoy)
}

/// ঃ only stands behind a letter or its signs. Anywhere else the author used it as a colon.
fn behind_letter(before: &[Group]) -> bool {
    before.last().and_then(|g| g.text.chars().last()).is_some_and(|c| letter(c) || matches!(c, 'ঁ' | 'ং' | '\u{9be}'..='\u{9cd}'))
}

pub fn adarsha_to_unicode(source: &[char]) -> Vec<Group> {
    let source: Vec<char> = source.iter().map(|c| meaning(&TWINS, *c).and_then(|t| t.chars().next()).unwrap_or(*c)).collect();
    let get = |i: usize| source.get(i).copied();
    let joined = |c: Option<char>| c.and_then(|c| meaning(&ADARSHA, c)).is_some_and(|t| t.starts_with('্'));
    let mut out: Vec<Group> = Vec::new();
    let mut i = 0;
    while let Some(first) = get(i) {
        let at = i;
        // ি ে ৈ stand before their letter.
        let mut vowels = meaning(&ADARSHA_SIGNS, first).filter(|t| matches!(*t, "ি" | "ে" | "ৈ")).unwrap_or("").to_string();
        i += !vowels.is_empty() as usize;
        while vowels == "ে" && matches!(get(i), Some('®' | '\u{ad}')) {
            i += 1; // typed twice
        }
        if vowels == "ে" && get(i) == Some('~') {
            vowels = "ৈ".into();
            i += 1;
        }
        let mut stem = String::new();
        while let Some(c) = get(i) {
            match (stem.as_str(), c) {
                // A stroke that finishes the letter before it.
                ("ঢ", '~') => stem = "ট".into(),
                ("এ", '~') => stem = "ঐ".into(),
                ("ও", '~') => stem = "ঔ".into(),
                ("অ", '¡') => stem = "আ".into(),
                ("ত্ত", '²') => stem = "ক্ত".into(),
                ("ত্ত", '¦') => stem = "ক্তু".into(),
                // Drawn alike, but no word has হ্ন before one of these.
                ("হ", '²') => stem = if vowels.is_empty() && get(i + 1).is_some_and(|n| "aco".contains(n)) { "হৃ" } else { "হ্ন" }.into(),
                // A dot that hides behind the sign.
                (_, '|') if !stem.is_empty() && joined(get(i + 1)) => {}
                _ => {
                    let Some(t) = meaning(&ADARSHA, c) else { break };
                    stem += match stem.ends_with('্') {
                        true if t == "হ" && stem.ends_with("স্") => "থ", // drawn with হ
                        true => t.trim_start_matches('্'),
                        false if stem.is_empty() || t.starts_with('্') => t,
                        false => break,
                    };
                }
            }
            i += 1;
        }
        if stem.is_empty() {
            let text = match first {
                '0'..='9' => shift(first, '0', '০'),
                'x' if !behind_letter(&out) => ":".into(),
                _ => meaning(&ADARSHA_SIGNS, first).map_or(first.to_string(), String::from),
            };
            i = at + 1;
            out.push(Group { at, text, known: !"~²¦©¬ÂÍÎÏÝßíÿ€Žž".contains(first) });
            continue;
        }
        let (mut reph, mut dot) = (false, false);
        while let Some(c) = get(i) {
            match c {
                '¡' if vowels == "ে" => vowels = "ো".into(),
                '±' if vowels == "ে" => vowels = "ৌ".into(),
                '¡' | '£' | '¤' | '¥' | '§' | '¨' | 'ª' | '«' | '±' => vowels += meaning(&ADARSHA_SIGNS, c).unwrap_or(""),
                '²' | '¦' if vowels.is_empty() && stem.ends_with('র') => vowels.push('ু'),
                '¦' if vowels.is_empty() && stem == "হ" => vowels.push('ু'),
                '©' if vowels.is_empty() && stem.ends_with('র') => vowels.push('ূ'),
                'Ñ' if !reph => reph = true,
                'y' if !dot => dot = true,
                // Typed after a sign that stands below the letter.
                _ if joined(Some(c)) && (reph || vowels.ends_with(['ু', 'ূ', 'ৃ'])) => stem += meaning(&ADARSHA, c).unwrap_or(""),
                _ => break,
            }
            i += 1;
        }
        let text = format!("{}{stem}{vowels}{}", if reph { "র্" } else { "" }, if dot { "ঁ" } else { "" });
        out.push(Group { at, text, known: true });
    }
    out
}

pub fn to_unicode(source: &[char]) -> Vec<Group> {
    let source: Vec<char> = source.iter().map(|c| meaning(&TWINS, *c).and_then(|t| t.chars().next()).unwrap_or(*c)).collect();
    let get = |i: usize| source.get(i).copied();
    let mut out: Vec<Group> = Vec::new();
    let mut i = 0;
    while let Some(first) = get(i) {
        let at = i;
        let behind_letter = behind_letter(&out);
        // No word begins with ণ্ড. Older SutonnyMJ files have the hyphen here.
        if first == 'Ð' && !behind_letter {
            out.push(Group { at, text: "-".into(), known: true });
            i += 1;
            continue;
        }
        // ি ে ৈ stand before their letter.
        let before = meaning(&SIGNS, first).filter(|_| "w‡†‰ˆ".contains(first));
        i += before.is_some() as usize;
        let mut stem = String::new();
        let mut open = false; // the stem ends in a hasanta and waits for a letter
        while let Some(c) = get(i) {
            let next = get(i + 1).unwrap_or(' ');
            // Word also writes these two as a closing quote and as a bullet.
            let half = match c {
                '”' => "PQT".contains(next),
                '•' => "LNgÿ¶".contains(next),
                _ => true,
            };
            if let Some(t) = meaning(&LETTERS, c).filter(|_| stem.is_empty() || open) {
                stem += t;
                open = false;
            } else if let Some(t) = meaning(&HALVES, c).filter(|_| half && (stem.is_empty() || open)) {
                stem += t;
                stem.push('্');
                open = true;
            } else if let Some(t) = meaning(&JOINED, c).filter(|_| !stem.is_empty() && (open || !"‘’".contains(c))) {
                if stem == "র" && c == '¨' {
                    stem.push('\u{200c}'); // without it this would be read as reph
                }
                if !open {
                    stem.push('্');
                }
                stem += if c == 'è' && (stem.ends_with("হ্") || stem.ends_with("ক্ষ্")) { "ণ" } else { t };
                open = false;
            } else if c == '—' && open {
                stem.push('ত'); // older SutonnyMJ files
                open = false;
            } else if c == '&' && !stem.is_empty() && !open {
                stem.push('্');
                open = true;
            } else {
                break;
            }
            i += 1;
        }
        if stem.is_empty() {
            let unknown = matches!(first, 'Ž' | 'ž' | '\u{f000}'..='\u{f0ff}');
            let text = match first {
                '0'..='9' => shift(first, '0', '০'),
                't' if !behind_letter => ":".into(),
                '‘' | '’' => first.to_string(),
                _ => match (meaning(&SIGNS, first), meaning(&JOINED, first)) {
                    (Some(t), _) => t.to_string(),
                    (_, Some(t)) => format!("্{t}"),
                    _ => first.to_string(),
                },
            };
            i = at + 1;
            out.push(Group { at, text, known: !unknown });
            continue;
        }
        let deep = DEEP.contains(source[i - 1]);
        let (mut vowels, mut reph, mut dot) = (before.unwrap_or("").to_string(), false, false);
        while let Some(c) = get(i) {
            let free = vowels.is_empty();
            match c {
                'v' if stem == "অ" => stem = "আ".into(),
                'v' if vowels == "ে" => vowels = "ো".into(),
                'Š' if vowels == "ে" => vowels = "ৌ".into(),
                'v' | 'x' | 'y' | 'z' | 'æ' | '~' | 'ƒ' | '„' | 'Š' => vowels += meaning(&SIGNS, c).unwrap_or(""),
                '“' if free && stem.ends_with('র') => vowels.push('ু'), // older SutonnyMJ files
                '‚' if free => vowels.push('ূ'),
                '…' if free && deep => vowels.push('ৃ'),
                '–' if free && stem.ends_with('\u{9dc}') => vowels.push('ু'),
                '©' if !reph => reph = true,
                'u' if !dot => dot = true,
                _ => break,
            }
            i += 1;
        }
        let text = format!("{}{stem}{vowels}{}", if reph { "র্" } else { "" }, if dot { "ঁ" } else { "" });
        out.push(Group { at, text, known: true });
    }
    out
}

/// The figure `c`, counted from `from`, as the same figure counted from `to`.
fn shift(c: char, from: char, to: char) -> String {
    char::from_u32(c as u32 - from as u32 + to as u32).unwrap_or(c).to_string()
}

/// The codes for letters that stand together.
fn join(letters: &[char]) -> String {
    let text = |n: usize| letters[..n].iter().map(char::to_string).collect::<Vec<_>>().join("্");
    let longest = (1..=letters.len()).rev().find_map(|n| Some((n, code(&LETTERS, &text(n)).or_else(|| code(&PAIRS, &text(n)))?)));
    let Some((n, found)) = longest else { return letters.iter().collect() };
    let mut out = found.to_string();
    for i in n..letters.len() {
        let last = out.chars().last().unwrap_or(' ');
        let sign = match letters[i] {
            'য' => '¨',
            'র' if "Mckú".contains(last) => 'Ö',
            'র' if "Q¼Üdùîn".contains(last) => '«',
            'র' => 'ª',
            'ব' if "KQZË_ÍU¾".contains(last) => '¡',
            'ব' if last == 'k' => '^',
            'ব' if "aen".contains(last) => 'Ÿ',
            'ব' => '¦',
            'ন' if last == 'K' => 'è',
            'ন' => 'œ',
            'ম' => '¥',
            'ল' if "Kd‹n".contains(last) => '¬',
            'ল' => 'ø',
            _ => return format!("{out}&{}", join(&letters[i..])),
        };
        out.push(sign);
    }
    out
}

pub fn to_bijoy(source: &[char]) -> Vec<Group> {
    // One code for letters that Unicode can also write as two.
    let mut text: Vec<(usize, char)> = Vec::new();
    for (at, c) in source.iter().copied().enumerate() {
        let both = match (text.last().map(|l| l.1), c) {
            (Some('ড'), '\u{9bc}') => '\u{9dc}',
            (Some('ঢ'), '\u{9bc}') => '\u{9dd}',
            (Some('য'), '\u{9bc}') => '\u{9df}',
            (Some('ে'), 'া') => 'ো',
            (Some('ে'), 'ৗ') => 'ৌ',
            _ => {
                text.push((at, c));
                continue;
            }
        };
        if let Some(l) = text.last_mut() {
            l.1 = both;
        }
    }
    let get = |i: usize| text.get(i).map(|t| t.1);
    let joiner = |c: Option<char>| matches!(c, Some('\u{200c}' | '\u{200d}'));
    let mut out: Vec<Group> = Vec::new();
    let mut inside = false; // a word: ে and ৈ look different at its start
    let mut i = 0;
    while let Some(first) = get(i) {
        let at = text[i].0;
        i += 1;
        if !letter(first) {
            let sign = code(&SIGNS, first.encode_utf8(&mut [0; 4]));
            let codes = match first {
                '০'..='৯' => shift(first, '০', '0'),
                '\u{200c}' | '\u{200d}' => String::new(),
                'ো' => "‡v".into(),
                'ৌ' => "‡Š".into(),
                '–' => "Ñ".into(),
                '…' => "...".into(),
                _ => sign.map_or(first.to_string(), String::from),
            };
            let known = !('\u{980}'..='\u{9ff}').contains(&first) || !codes.contains(first);
            inside = inside && matches!(first, '\u{980}'..='\u{9e3}' | '\u{200c}' | '\u{200d}');
            out.push(Group { at, text: codes, known });
            continue;
        }
        let mut letters = vec![first];
        let (mut cut, mut reph) = (false, true);
        loop {
            // র with a joiner before য keeps its full shape.
            if letters == ['র'] && joiner(get(i)) && get(i + 1) == Some('্') && get(i + 2) == Some('য') {
                reph = false;
                i += 1;
            }
            if get(i) != Some('্') {
                break;
            }
            i += 1;
            if get(i) == Some('\u{200d}') {
                i += 1;
            }
            match get(i).filter(|c| letter(*c)) {
                Some(c) => letters.push(c),
                None => {
                    cut = true;
                    break;
                }
            }
            i += 1;
        }
        reph = reph && letters.len() > 1 && letters[0] == 'র';
        let mut codes = join(&letters[reph as usize..]);
        if cut {
            codes.push('&');
        }
        let (mut front, mut back, mut dot) = (String::new(), String::new(), "");
        while let Some(c) = get(i) {
            let last = codes.chars().last().unwrap_or(' ');
            let one = |deep: char, ra: char, normal: char| match () {
                _ if DEEP.contains(last) => deep,
                _ if RA.contains(last) => ra,
                _ => normal,
            };
            // Some letters have the vowel sign built in.
            let whole = match (last, c) {
                _ if !back.is_empty() => None,
                ('M', 'ু') => Some('¸'),
                ('k', 'ু') => Some('ï'),
                ('n', 'ু') => Some('û'),
                ('n', 'ৃ') => Some('ü'),
                ('Í', 'ু') => Some('‘'),
                _ => None,
            };
            match c {
                'ঁ' if dot.is_empty() => dot = "u",
                _ if whole.is_some() => {
                    codes.pop();
                    codes.extend(whole);
                }
                'া' => back.push('v'),
                'ী' => back.push('x'),
                'ু' if last == 'o' => back.push('–'),
                'ু' => back.push(one('z', 'æ', 'y')),
                'ূ' => back.push(one('‚', 'ƒ', '~')),
                'ৃ' => back.push(one('…', '„', '„')),
                'ৗ' => back.push('Š'),
                'ি' if front.is_empty() => front.push('w'),
                'ে' | 'ো' | 'ৌ' if front.is_empty() => {
                    front.push(if inside { '‡' } else { '†' });
                    back += match c {
                        'ো' => "v",
                        'ৌ' => "Š",
                        _ => "",
                    };
                }
                'ৈ' if front.is_empty() => front.push(if inside { '‰' } else { 'ˆ' }),
                _ => break,
            }
            i += 1;
        }
        let reph = if reph { "©" } else { "" };
        out.push(Group { at, text: format!("{front}{codes}{reph}{back}{dot}"), known: true });
        inside = true;
    }
    out
}

/// The parts of a text that a Bijoy font can show, from the first Bangla letter to the last. English letters and
/// figures stay outside, because they would turn into Bangla. Signs and spaces around go along where `own` says
/// that they are written in a Bangla font.
pub fn bangla_parts(source: &[char], own: impl Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let bangla = |c: char| matches!(c, '।' | '॥' | '\u{980}'..='\u{9ff}');
    // Drawn alike by both kinds of fonts.
    let neutral = |c: char| " !\"#%'()*+,-./:;<=>?[]{}\u{a0}“”‘’–—…\u{200c}\u{200d}".contains(c);
    let fits = |c: &char| bangla(*c) || neutral(*c);
    let (mut parts, mut end) = (Vec::new(), 0);
    for part in source.chunk_by(|a, b| fits(a) == fits(b)) {
        let start = end;
        end += part.len();
        let bangla_at = || (start..end).filter(|i| bangla(source[*i]));
        if let (Some(first), Some(last)) = (bangla_at().next(), bangla_at().next_back()) {
            let before = (start..first).rev().take_while(|i| own(*i)).count();
            let after = (last + 1..end).take_while(|i| own(*i)).count();
            parts.push(first - before..last + 1 + after);
        } else if part.len() == source.len() && (start..end).all(&own) && fits(&part[0]) {
            parts.push(start..end); // only signs, such as a dash between two tabs
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }
    fn join(groups: Vec<Group>) -> String {
        groups.into_iter().map(|g| g.text).collect()
    }
    /// Letters that Unicode writes in two ways, in one of them.
    fn plain(s: &str) -> String {
        [("ড\u{9bc}", "\u{9dc}"), ("ঢ\u{9bc}", "\u{9dd}"), ("য\u{9bc}", "\u{9df}"), ("\u{9c7}\u{9be}", "\u{9cb}"), ("\u{9c7}\u{9d7}", "\u{9cc}")]
            .iter()
            .fold(s.to_string(), |s, (two, one)| s.replace(two, one))
    }
    fn uni(s: &str) -> String {
        join(to_unicode(&chars(s)))
    }
    fn bij(s: &str) -> String {
        join(to_bijoy(&chars(s)))
    }

    #[test]
    fn real_words() {
        for (bijoy, unicode) in [
            ("evsjv‡`k, B›Uvi‡bU ¯‹vDU Ges e¨vÛ", "বাংলাদেশ, ইন্টারনেট স্কাউট এবং ব্যান্ড"),
            ("cÖ_g cixÿv ‡mwg÷vi", "প্রথম পরীক্ষা সেমিস্টার"),
            ("msÁv, wiwWs I ce©, cwiPq ( D‡Ïk¨ - 1 ) Aa¨vq e¨enviKvix", "সংজ্ঞা, রিডিং ও পর্ব, পরিচয় ( উদ্দেশ্য - ১ ) অধ্যায় ব্যবহারকারী"),
            ("g~j¨‡eva cÖkœ eûwbe©vPwb m„wó‡Z Revew`wnZvq", "মূল্যবোধ প্রশ্ন বহুনির্বাচনি সৃষ্টিতে জবাবদিহিতায়"),
            ("mswÿß  DËi cÖ‡kœi", "সংক্ষিপ্ত  উত্তর প্রশ্নের"),
            ("e„n¯úwZevi †_‡K iweevi, 11 gvP© †deªæqvwi", "বৃহস্পতিবার থেকে রবিবার, ১১ মার্চ ফেব্রুয়ারি"),
            ("ˆewkó¨, ‰ewkó¨, AwZwi³", "বৈশিষ্ট্য, বৈশিষ্ট্য, অতিরিক্ত"),
            ("QzwU MÖx®§Kvjxb ( †m‡Þ¤^i 01, AvM÷ )", "ছুটি গ্রীষ্মকালীন ( সেপ্টেম্বর ০১, আগস্ট )"),
            ("cÖYvjx cÖwZôvb cÖ¯‘Z A‡±vei b‡f¤^i wW‡m¤^i", "প্রণালী প্রতিষ্ঠান প্রস্তুত অক্টোবর নভেম্বর ডিসেম্বর"),
            ("cweÎ weeiYx,wbiæcY n‡¾i weµqg~j¨ Drcv`‡bi", "পবিত্র বিবরণী,নিরুপণ হজ্জের বিক্রয়মূল্য উৎপাদনের"),
            ("Avgvi †mvbvi evsjv, Avwg †Zvgvq fv‡jvevwm|", "আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।"),
        ] {
            assert_eq!(uni(bijoy), plain(unicode));
        }
    }

    #[test]
    fn signs_and_marks() {
        for (bijoy, unicode) in [
            ("wK©", "র্কি"),
            ("Kvh©", "কার্য"),
            ("K©v Kv© Kx©", "র্কা র্কা র্কী"),
            ("‡K©v", "র্কো"),
            ("‡KŠkj †mŠ", "কৌশল সৌ"),
            ("Pvu` Puv`", "চাঁদ চাঁদ"),
            ("A¨vc A¨vWv", "অ্যাপ অ্যাডা"),
            ("i¨ve", "র\u{200c}্যাব"),
            ("Zxÿè Acivý wPý", "তীক্ষ্ণ অপরাহ্ন চিহ্ন"),
            ("ü`q ïay û‡qvo", "হৃদয় শুধু হুয়োড়"),
            // The author used the Bangla ঃ as a colon. After a space it is a colon, inside a word it is ঃ.
            ("‡kÖwY t `k `ytL", "শ্রেণি : দশ দুঃখ"),
            // Word turns typed quotes and dots into curly ones. Behind half a letter the same codes are letters.
            ("‘Kjg’ ¯’vb wKš‘ ”P D”Q K…wl ej… –1", "‘কলম’ স্থান কিন্তু চ্চ উচ্ছ কৃষি বল… –১"),
            ("ÒKjgÓ ÔLvZvÕ Ñ \\ $5", "“কলম” ‘খাতা’ — ॥ ৳৫"),
            ("`~i`k©b", "দূরদর্শন"),
            ("wØZxq Z…Zxq ivóª ¯¿x š¿x m‡Ü¨", "দ্বিতীয় তৃতীয় রাষ্ট্র স্ত্রী ন্ত্রী সন্ধ্যে"),
            ("evK&", "বাক্"),
            ("w ‡", "ি ে"),
            ("AvKv•¶v AvKv•ÿv", "আকাঙ্ক্ষা আকাঙ্ক্ষা"),
        ] {
            assert_eq!(uni(bijoy), plain(unicode), "{bijoy}");
        }
    }

    /// SutonnyMJ files from before Windows XP have some letters on other places.
    #[test]
    fn older_fonts() {
        for (bijoy, unicode) in [
            ("i“c ¸i“Z¡", "রুপ গুরুত্ব"),
            ("ch©š— e¨¯—", "পর্যন্ত ব্যস্ত"),
            ("KvÊ KvÐ", "কাণ্ড কাণ্ড"),
            ("10Ð20 XvKv Ð Lyjbv", "১০-২০ ঢাকা - খুলনা"),
            ("M\u{ad}vm", "গ্লাস"),
            // A dash and a quote stay what they are.
            ("fvlv— “Kjg”", "ভাষা— “কলম”"),
        ] {
            assert_eq!(uni(bijoy), plain(unicode), "{bijoy}");
        }
        assert!(to_unicode(&chars("i“ š— Ê")).iter().all(|g| g.known));
        assert_eq!(bij("কাণ্ড রু ন্ত"), "KvÐ iæ šÍ"); // written the newer way
    }

    #[test]
    fn fonts_with_other_codes_are_no_bijoy_fonts() {
        for font in ["Kalpurush ANSI", "Siyam Rupali ANSI", "ArialMJ", "AdarshaLipiNormal", "AdarshaLipiExp"] {
            assert_eq!(kind(font), None);
            assert!(own_codes(font));
        }
        assert!(!own_codes("SutonnyMJ") && !own_codes("Calibri"));
        // The Unicode font has nearly the same name.
        assert!(adarsha("adarshalipinormal") && !adarsha("AdorshoLipi") && !adarsha("SutonnyMJ"));
    }

    #[test]
    fn writes_bijoy_as_its_keyboard_does() {
        for (unicode, bijoy) in [
            ("আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।", "Avgvi †mvbvi evsjv, Avwg †Zvgvq fv‡jvevwm|"),
            ("বাংলাদেশ ইন্টারনেট স্কুল", "evsjv‡`k B›Uvi‡bU ¯‹zj"),
            ("বৈশিষ্ট্য অবৈধ", "ˆewkó¨ A‰ea"),
            ("ফেব্রুয়ারি রূপ শুধু হুকুম গুণ হৃদয় ঘোড়ু", "†deªæqvwi iƒc ïay ûKzg ¸Y ü`q †Nvo–"),
            ("কৃষি দৃশ্য পূর্ব কর্মী", "K…wl `„k¨ c~e© Kg©x"),
            ("“কলম” ‘খাতা’ – — ৳৫", "ÒKjgÓ ÔLvZvÕ Ñ Ñ $5"),
            ("র\u{200d}্যাব র\u{200c}্যাব", "i¨ve i¨ve"),
            // The same letters written with one code or with two.
            ("কো কো য় য\u{9bc} ড\u{9bc}", "†Kv †Kv q q o"),
        ] {
            assert_eq!(bij(unicode), bijoy, "{unicode}");
        }
    }

    #[test]
    fn every_word_of_the_list_comes_back() {
        let different: Vec<_> = crate::suggest::all_words()
            .filter(|w| !w.contains(|c: char| c.is_ascii_alphanumeric()))
            .filter_map(|w| Some((w, bij(w), plain(&uni(&bij(w))))).filter(|(w, _, back)| plain(w) != *back))
            .collect();
        // Only words with a joiner that has no code in Bijoy: "ওয়াক্\u{200c}ফ" comes back as "ওয়াক্ফ".
        let other: Vec<_> = different.iter().filter(|(w, _, back)| plain(w).replace('\u{200c}', "") != *back).collect();
        assert!(other.is_empty() && different.len() <= 16, "{} {other:?}", different.len());
    }

    #[test]
    fn knows_where_each_letter_came_from() {
        // From the file: the word is cut in the middle, the vowel sign stands before its letter.
        let at = |s: &str| to_unicode(&chars(s)).into_iter().map(|g| (g.at, g.text)).collect::<Vec<_>>();
        assert_eq!(at("ev‡`k 7"), [(0, "বা"), (2, "দে"), (4, "শ"), (5, " "), (6, "৭")].map(|(n, t)| (n, t.to_string())));
        let back: Vec<_> = to_bijoy(&chars("বাদে 7")).into_iter().map(|g| (g.at, g.text)).collect();
        assert_eq!(back, [(0, "ev"), (2, "‡`"), (4, " "), (5, "7")].map(|(n, t)| (n, t.to_string())));
    }

    #[test]
    fn counts_what_it_does_not_know() {
        let unknown = |g: Vec<Group>| g.into_iter().filter(|g| !g.known).map(|g| g.text).collect::<String>();
        assert_eq!(unknown(to_unicode(&chars("KžvŽ আমার é"))), "žŽ");
        assert_eq!(unknown(to_bijoy(&chars("কৄ ৠ abc"))), "ৄৠ");
    }

    #[test]
    fn every_code_of_the_font_has_a_meaning() {
        // What SutonnyMJ draws, except the empty boxes and two ornaments.
        let high = "‚ƒ„…†‡ˆ‰Š‹Œ•–—˜™š›œŸ¡¢£¤¥¦§¨©ª«¬®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ";
        for c in (0x21..0x7f).map(|n| n as u8 as char).chain(high.chars()) {
            let text = uni(&format!("K{c}K"));
            assert!(text.starts_with(['ক', 'র']) && text.trim_end_matches(['ি', 'ে', 'ৈ']).ends_with('ক') && text.chars().count() > 2, "{c} {text}");
            assert!(!text.chars().any(|c| c.is_ascii_alphanumeric() || (0xa1..0x2000).contains(&(c as u32)) && !('\u{964}'..='\u{9ff}').contains(&c)), "{c} {text}");
        }
    }

    #[test]
    fn knows_the_kind_of_a_font() {
        for f in ["SutonnyMJ", "sutonnymj", "RinkiyMJ", "SutonnyCMJ"] {
            assert_eq!(kind(f), Some(Kind::Bijoy), "{f}");
        }
        for f in ["SutonnyOMJ", "Kalpurush", "SolaimanLipi", "Nikosh", "NikoshBAN", "Siyam Rupali", "Vrinda", "Shonar Bangla"] {
            assert_eq!(kind(f), Some(Kind::Unicode), "{f}");
        }
        // ArialMJ draws English, BijoyChangmaMJ another script, Nirmala UI both English and Bangla.
        for f in ["Calibri", "ArialMJ", "BijoyChangmaMJ", "Nirmala UI", ""] {
            assert_eq!(kind(f), None, "{f}");
        }
    }

    #[test]
    fn finds_the_bangla_parts() {
        let parts = |s: &str, edges| bangla_parts(&chars(s), |_| edges).into_iter().map(|r| s.chars().skip(r.start).take(r.len()).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(parts("Word (শব্দ, অর্থ) 5 টি pen", false), ["শব্দ, অর্থ", "টি"]);
        assert_eq!(parts("(শব্দ) 5 টি.", true), ["(শব্দ) ", " টি."]);
        assert!(parts("only English, 12", true).is_empty());
        assert_eq!(parts(" - ", true), [" - "]);
        assert!(parts(" - ", false).is_empty());
    }

    /// The Bijoy Classic layout says which code each joined letter gets. The table here must say the same.
    #[cfg(bijoy)]
    #[test]
    fn agrees_with_the_bijoy_layout() {
        let layout = crate::bijoy::parse_layout(include_str!("../layouts/01 Bijoy Classic.xml")).unwrap();
        // Inside a word: at its start ণ্ড is read as a hyphen.
        let uni = |s: &str| uni(&format!("v{s}")).replacen('া', "", 1);
        let mut wrong = Vec::new();
        // The signs ু ূ ৃ after each letter. Left out: slips in the layout file itself.
        for (seq, out) in &layout.juks {
            let odd = out.contains("‚‚") || ["î~", "þ~", "þ„", "®Œ„", "d¬„"].contains(&seq.as_str());
            if seq.ends_with(['y', '~', '„']) && !seq.contains('&') && !odd && bij(&uni(seq)) != *out {
                wrong.push(format!("{seq} > {out}: {}, writes {}", uni(seq), bij(&uni(seq))));
            }
        }
        for (seq, out) in &layout.juks {
            let Some((first, second)) = seq.split_once('&') else { continue };
            // ক্ষ্ণ is always written with ণ in Bangla; the layout types it with ন.
            if first.is_empty() || second.is_empty() || ["n&e2", "ÿ&b", "˜M&y"].contains(&seq.as_str()) {
                continue;
            }
            let want = format!("{}্{}", uni(first), uni(second));
            if uni(out) != want || bij(&want) != *out {
                wrong.push(format!("{seq} > {out}: {want}, reads {}, writes {}", uni(out), bij(&want)));
            }
        }
        wrong.sort();
        assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    }

    fn old(s: &str) -> String {
        join(adarsha_to_unicode(&chars(s)))
    }

    #[test]
    fn reads_adarsha_lipi() {
        for (codes, unicode) in [
            ("B¢j h¡wm¡u N¡e N¡C", "আমি বাংলায় গান গাই"),
            ("\u{ad}k\u{ad}L¡\u{ad}e¡ ®p®L®äl", "যেকোনো সেকেন্ডের"),
            ("®p±lSNa ®~hn¡M ¯Q\u{ad}œl °nnh", "সৌরজগত বৈশাখ চৈত্রের শৈশব"),
            ("A¡Ll H~ ®L¡Y~", "আকর ঐ কোট"),
            // Reph is typed behind its letter, before or after the vowel sign.
            ("Lj£Ñ LaÑ¡ p§kÑ d¢jÑL", "কর্মী কর্তা সূর্য ধর্মিক"),
            ("fËbj VÊ¡L hÉh¢ÙÛa ¢hnÄ S¾j aeÈu", "প্রথম ট্রাক ব্যবস্থিত বিশ্ব জন্ম তন্ময়"),
            ("A¿¹l k¿» hÙ¹¤ ØV¡l g¥mØLfc e¿º", "অন্তর যন্ত্র বস্তু স্টার ফুলস্কপদ নন্তু"),
            // স্ and হ together are drawn for স্থ.
            ("Øq¡e", "স্থান"),
            ("öl² l¦Q l©f …l² qªcu", "শুরু রুচ রূপ গুরু হৃদয়"),
            ("lš² lš¦ h¢q² Aq²a q²cu", "রক্ত রক্তু বহ্নি অহৃত হৃদয়"),
            ("Qy¡c c¤xM 25z $5", "চাঁদ দুঃখ ২৫। ৳৫"),
            ("p¡m||| i|Êj", "সাল... ভ্রম"),
            // ঃ as a colon, as in Bijoy text.
            ("e¡j x Y¡L¡ c¤xM e¡jx 10x30", "নাম : ঢাকা দুঃখ নামঃ ১০:৩০"),
            ("x", ":"),
            // The order of typing does not show in the drawing.
            ("¢hc¤Éa p§kÑÉ ®\u{ad}cn", "বিদ্যুত সূর্য্য দেশ"),
        ] {
            assert_eq!(plain(&old(codes)), plain(unicode), "{codes}");
        }
    }

    #[test]
    fn every_code_of_adarsha_lipi_has_a_meaning() {
        // All that the font draws, except empty boxes, crosses and the black square.
        let high = "‚ƒ„…†‡ˆ‰Š‹Œ‘’“”•–—˜™š›œŸ¡¢£¤¥§¨ª«\u{ad}®¯°±³´µ¶·¸¹º»¼½¾¿ÀÁÃÄÅÆÇÈÉÊËÌÐÑÒÓÔÕÖ×ØÙÚÛÜÞàáâãäåæçèéêëìîïðñòóôõö÷øùúûüýþ";
        for c in (0x21..0x7f).map(|n| n as u8 as char).filter(|c| *c != '~').chain(high.chars()) {
            let groups = adarsha_to_unicode(&chars(&format!("L{c}L")));
            assert!(groups.iter().all(|g| g.known), "{c}");
            let text: String = groups.into_iter().map(|g| g.text).collect();
            assert!(!text.chars().any(|c| c.is_ascii_alphanumeric() || (0xa1..0x964).contains(&(c as u32)) && !"×÷".contains(c)), "{c} {text}");
        }
        let unknown = |s: &str| adarsha_to_unicode(&chars(s)).into_iter().filter(|g| !g.known).map(|g| (g.at, g.text)).collect::<Vec<_>>();
        assert_eq!(unknown("L² ~ß"), [(1, "²".to_string()), (3, "~".into()), (4, "ß".into())]);
    }

    #[test]
    fn knows_where_each_adarsha_letter_came_from() {
        let at: Vec<_> = adarsha_to_unicode(&chars("h¡\u{ad}cn 7")).into_iter().map(|g| (g.at, g.text)).collect();
        assert_eq!(at, [(0, "বা"), (2, "দে"), (4, "শ"), (5, " "), (6, "৭")].map(|(n, t)| (n, t.to_string())));
    }
}
