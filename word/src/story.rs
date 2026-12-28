//! What has to change in a text, worked out without touching Word.

use avrojoy_text::codes::{self, Group, Kind, adarsha, kind, old_codes};
use std::ops::Range;

/// A stretch with one and the same formatting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    /// The font of English letters and Bijoy text.
    pub font: String,
    /// The font of Unicode Bangla. Word keeps the two apart.
    pub bangla: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Text,
    /// Tab, break or end of a paragraph: only its font may change.
    Gap,
    /// Picture, field, note mark: never touched.
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Char {
    pub c: char,
    /// Where it stands in Word's counting.
    pub at: i32,
    pub piece: usize,
    pub class: Class,
}

#[derive(Default)]
pub struct Story {
    pub pieces: Vec<Piece>,
    pub chars: Vec<Char>,
    /// Where comments and bookmarks begin and end, in order. A change across such a place would delete them.
    pub cuts: Vec<i32>,
    /// Where comments stand.
    pub comments: Vec<Range<i32>>,
    /// Text that Word does not let anybody change.
    pub locked: Vec<Range<i32>>,
}

/// Size, bold and italic exist twice in Word: for English letters and for Bangla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Looks {
    Keep,
    ToBangla,
    ToEnglish,
}

impl Looks {
    pub fn default_for(job: &Job) -> Looks {
        match job {
            Job::ToUnicode(_) | Job::BanglaFigures(_) => Looks::ToBangla,
            Job::ToBijoy(_) | Job::EnglishFigures => Looks::ToEnglish,
            Job::Font(_) | Job::Swap { .. } => Looks::Keep,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub start: i32,
    pub end: i32,
    /// None: the text stays, only the font changes.
    pub text: Option<String>,
    pub font: Option<String>,
    pub bangla: Option<String>,
    pub looks: Looks,
    /// The end of a paragraph. In a list its font also draws Word's own number.
    pub mark: bool,
    /// A comment or bookmark begins or ends here, so the text may at no time be gone.
    pub careful: bool,
    /// It ends here.
    pub ends: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    ToUnicode(String),
    ToBijoy(String),
    BanglaFigures(String),
    EnglishFigures,
    /// Another font for all Bangla text of the same kind.
    Font(String),
    /// Another font for the text in one font.
    Swap { from: String, to: String },
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub edits: Vec<Edit>,
    /// Places of codes without a known meaning.
    pub unknown: Vec<i32>,
}

impl Job {
    /// Is text in this font what the job is about?
    pub fn starts_from(&self, font: &str) -> bool {
        match self {
            Job::ToUnicode(_) => old_codes(font),
            Job::ToBijoy(_) => kind(font) == Some(Kind::Unicode),
            // Nirmala UI and the like draw English too, so they have no kind of their own.
            Job::Font(to) => kind(font) == Some(kind(to).unwrap_or(Kind::Unicode)),
            Job::Swap { from, .. } => font.eq_ignore_ascii_case(from),
            Job::BanglaFigures(_) | Job::EnglishFigures => false,
        }
    }
    /// The font it ends with.
    pub fn font(&self) -> &str {
        match self {
            Job::ToUnicode(f) | Job::ToBijoy(f) | Job::BanglaFigures(f) | Job::Font(f) | Job::Swap { to: f, .. } => f,
            Job::EnglishFigures => "",
        }
    }
}

/// Neighbouring changes that copy the same looks, so that Word is asked once for all of them.
pub fn same_looks(edits: &[Edit]) -> impl Iterator<Item = &[Edit]> {
    edits.chunk_by(|a, b| a.end == b.start && a.looks == b.looks && !a.mark && !b.mark)
}

impl Story {
    /// Adds one piece. False when the text does not fit its place in Word; then nothing is added.
    pub fn push(&mut self, start: i32, end: i32, text: &str, piece: Piece) -> bool {
        let (number, before) = (self.pieces.len(), self.chars.len());
        let mut at = start;
        // The end of a table cell is one place in Word but two characters in its text.
        for c in text.replace("\r\u{7}", "\u{7}").chars() {
            let class = match c {
                '\t' | '\r' | '\u{7}' | '\u{b}' | '\u{c}' | '\u{e}' | '\u{1e}' | '\u{1f}' => Class::Gap,
                '\0'..='\u{1f}' | '\u{fffc}' | '\u{fffd}' => Class::Fixed,
                _ => Class::Text,
            };
            self.chars.push(Char { c, at, piece: number, class });
            at += c.len_utf16() as i32;
        }
        if at != end {
            self.chars.truncate(before);
            return false;
        }
        self.pieces.push(piece);
        true
    }

    /// Marks field codes, automatic numbers and the given places (pictures, formulas) as not to be touched.
    pub fn protect(&mut self, places: &[Range<i32>]) {
        let mut open: Vec<Option<usize>> = Vec::new(); // for each field around: where its visible text starts
        for i in 0..self.chars.len() {
            match self.chars[i].c {
                '\u{13}' => open.push(None),
                '\u{14}' => {
                    if let Some(field) = open.last_mut() {
                        *field = Some(i + 1);
                    }
                }
                '\u{15}' => {
                    if let Some(Some(start)) = open.pop()
                        && self.chars[start..i].iter().all(|c| c.c.is_ascii_digit())
                    {
                        self.chars[start..i].iter_mut().for_each(|c| c.class = Class::Fixed);
                    }
                }
                _ => {}
            }
            if open.contains(&None) {
                self.chars[i].class = Class::Fixed;
            }
        }
        for place in places {
            let from = self.chars.partition_point(|c| c.at < place.start);
            self.chars[from..].iter_mut().take_while(|c| c.at < place.end).for_each(|c| c.class = Class::Fixed);
        }
    }

    /// Would the job change this place, if that were allowed?
    pub fn concerns(&self, job: &Job, place: &Range<i32>) -> bool {
        let wanted = |c: &Char| match job {
            Job::ToBijoy(_) => ('\u{980}'..='\u{9ff}').contains(&c.c),
            Job::EnglishFigures => ('০'..='৯').contains(&c.c),
            Job::BanglaFigures(_) => c.c.is_ascii_digit() && !old_codes(&self.piece(c).font),
            _ => job.starts_from(&self.piece(c).font) || job.starts_from(&self.piece(c).bangla),
        };
        self.chars.iter().any(|c| place.contains(&c.at) && wanted(c))
    }

    fn piece(&self, c: &Char) -> &Piece {
        &self.pieces[c.piece]
    }

    pub fn plan(&self, job: &Job) -> Plan {
        let mut plan = Plan::default();
        match job {
            Job::Font(font) | Job::Swap { to: font, .. } => self.plan_font(job, font, &mut plan),
            Job::ToUnicode(font) => {
                let old = |c: &Char| old_codes(&self.piece(c).font).then(|| adarsha(&self.piece(c).font));
                let style = |_: &Piece| (Some(font.clone()), Some(font.clone()), Looks::ToBangla);
                for part in self.chars.chunk_by(|a, b| a.class == b.class && a.class == Class::Text && old(a) == old(b)) {
                    match (old(&part[0]), part[0].class) {
                        (Some(true), Class::Text) => self.replace(part, codes::adarsha_to_unicode(&letters(part)), style, &mut plan),
                        (Some(false), Class::Text) => self.replace(part, codes::to_unicode(&letters(part)), style, &mut plan),
                        (Some(_), Class::Gap) => plan.edits.push(only_font(part, style(&Piece::default()))),
                        _ => {}
                    }
                }
            }
            Job::ToBijoy(font) => {
                let style = |_: &Piece| (Some(font.clone()), Some(font.clone()), Looks::ToEnglish);
                let own = |c: &Char| kind(&self.piece(c).font) == Some(Kind::Unicode);
                for part in self.chars.chunk_by(|a, b| a.class == b.class && a.class == Class::Text) {
                    if part[0].class == Class::Text {
                        for r in codes::bangla_parts(&letters(part), |i| own(&part[i])) {
                            self.replace(&part[r.clone()], codes::to_bijoy(&letters(&part[r])), style, &mut plan);
                        }
                    } else if part[0].class == Class::Gap && own(&part[0]) {
                        plan.edits.push(only_font(part, style(&Piece::default())));
                    }
                }
            }
            Job::BanglaFigures(font) => self.plan_figures('0', '০', &mut plan, |p| {
                // A Bangla font that is already there stays.
                let bangla = (kind(&p.bangla) != Some(Kind::Unicode)).then(|| font.clone());
                (None, bangla, Looks::ToBangla)
            }),
            Job::EnglishFigures => self.plan_figures('০', '0', &mut plan, |_| (None, None, Looks::ToEnglish)),
        }
        plan
    }

    fn plan_figures(&self, from: char, to: char, plan: &mut Plan, style: impl Fn(&Piece) -> Style) {
        let figure = |c: &Char| {
            let bijoy = old_codes(&self.piece(c).font) && from == '0'; // drawn as Bangla already
            c.class == Class::Text && !bijoy && (from as u32..from as u32 + 10).contains(&(c.c as u32))
        };
        let gap = |c: &Char| c.class != Class::Text || c.c.is_whitespace();
        // Addresses, links and names such as A4 keep their numbers.
        let latin = |c: &Char| c.c.is_ascii_alphabetic() && !old_codes(&self.piece(c).font) && from == '0';
        for word in self.chars.chunk_by(|a, b| !gap(a) && !gap(b)).filter(|w| !w.iter().any(latin)) {
            for part in word.chunk_by(|a, b| figure(a) && figure(b)).filter(|p| figure(&p[0])) {
                let other = |c: &Char| char::from_u32(c.c as u32 - from as u32 + to as u32).unwrap_or(c.c).to_string();
                let groups = part.iter().enumerate().map(|(at, c)| Group { at, text: other(c), known: true }).collect();
                self.replace(part, groups, &style, plan);
            }
        }
    }

    fn plan_font(&self, job: &Job, font: &str, plan: &mut Plan) {
        for part in self.chars.chunk_by(|a, b| a.piece == b.piece && a.class != Class::Fixed && b.class != Class::Fixed) {
            let piece = self.piece(&part[0]);
            let set = |yes: bool| yes.then(|| font.to_string());
            let bangla = matches!(job, Job::Font(_)) && kind(font) != Some(Kind::Bijoy) && part.iter().any(|c| ('\u{980}'..='\u{9ff}').contains(&c.c));
            let style = (set(job.starts_from(&piece.font)), set(job.starts_from(&piece.bangla) || bangla), Looks::Keep);
            if part[0].class != Class::Fixed && (style.0.is_some() || style.1.is_some()) {
                plan.edits.push(Edit { mark: false, ..only_font(part, style) });
            }
        }
    }

    /// New text for a stretch, cut where the formatting changes. A letter belongs to the piece where it starts.
    fn replace(&self, part: &[Char], groups: Vec<Group>, style: impl Fn(&Piece) -> Style, plan: &mut Plan) {
        let mut new = vec![String::new(); part.len()];
        let mut unknown = vec![false; part.len()];
        for g in groups {
            unknown[g.at] = !g.known;
            new[g.at] = g.text;
        }
        let mut end = 0;
        let cut = |at: i32| self.cuts.binary_search(&at).is_ok();
        for piece in part.chunk_by(|a, b| a.piece == b.piece && !cut(b.at) && !unknown_at(part, &unknown, a) && !unknown_at(part, &unknown, b)) {
            let start = end;
            end += piece.len();
            if unknown[start] {
                plan.unknown.push(piece[0].at);
                continue;
            }
            let text = new[start..end].concat();
            let same = piece.iter().map(|c| c.c).eq(text.chars());
            let edit = only_font(piece, style(self.piece(&piece[0])));
            if !same && piece.len() == 1 && self.comments.contains(&(edit.start..edit.end)) {
                plan.unknown.push(edit.start);
                continue;
            }
            plan.edits.push(Edit { text: (!same).then_some(text), careful: cut(edit.start) || cut(edit.end), ends: cut(edit.end), ..edit });
        }
    }
}

/// English font, Bangla font, and which size, bold and italic count.
type Style = (Option<String>, Option<String>, Looks);

fn unknown_at(part: &[Char], unknown: &[bool], c: &Char) -> bool {
    part.binary_search_by_key(&c.at, |p| p.at).is_ok_and(|i| unknown[i])
}

fn letters(part: &[Char]) -> Vec<char> {
    part.iter().map(|c| c.c).collect()
}

pub fn only_font(part: &[Char], (font, bangla, looks): Style) -> Edit {
    let last = part[part.len() - 1];
    let mark = matches!(last.c, '\r' | '\u{7}');
    Edit { start: part[0].at, end: last.at + last.c.len_utf16() as i32, text: None, font, bangla, looks, mark, careful: false, ends: false }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn story(pieces: &[(&str, &str)]) -> Story {
        let (mut s, mut at) = (Story::default(), 0);
        for (text, font) in pieces {
            let end = at + text.replace("\r\u{7}", "\u{7}").encode_utf16().count() as i32;
            assert!(s.push(at, end, text, Piece { font: font.to_string(), bangla: font.to_string() }));
            at = end;
        }
        s.protect(&[]);
        s
    }
    /// start, end, new text, font
    fn edits(s: &Story, job: Job) -> Vec<(i32, i32, Option<String>, String)> {
        s.plan(&job).edits.into_iter().map(|e| (e.start, e.end, e.text, e.font.or(e.bangla).unwrap_or_default())).collect()
    }
    fn some(s: &str) -> Option<String> {
        Some(s.to_string())
    }
    fn uni() -> Job {
        Job::ToUnicode("Nikosh".into())
    }
    fn bij() -> Job {
        Job::ToBijoy("SutonnyMJ".into())
    }

    #[test]
    fn only_bijoy_text_becomes_unicode() {
        let s = story(&[("Dear ", "Calibri"), ("Avwg", "SutonnyMJ"), (" 12", "Calibri"), ("evsjv", "RinkiyMJ")]);
        assert_eq!(edits(&s, uni()), [(5, 9, some("আমি"), "Nikosh".into()), (12, 17, some("বাংলা"), "Nikosh".into())]);
        assert_eq!(s.plan(&uni()).edits[0].looks, Looks::ToBangla);
    }

    #[test]
    fn each_old_font_is_read_with_its_own_codes() {
        // The same letters mean something else in each of them.
        let s = story(&[("Avwg", "SutonnyMJ"), ("B¢j", "AdarshaLipiNormal"), ("\t", "AdarshaLipiExp"), ("Ok", "Calibri")]);
        let n = || "Nikosh".to_string();
        assert_eq!(edits(&s, uni()), [(0, 4, some("আমি"), n()), (4, 7, some("আমি"), n()), (7, 8, None, n())]);
        // Its figures are drawn as Bangla already, and another Bijoy font is not for it.
        let s = story(&[("12", "AdarshaLipiNormal")]);
        assert!(edits(&s, Job::BanglaFigures("Nikosh".into())).is_empty() && edits(&s, Job::Font("SutonnyMJ".into())).is_empty());
        assert!(!s.concerns(&Job::BanglaFigures("Nikosh".into()), &(0..2)) && s.concerns(&uni(), &(0..2)));
    }

    #[test]
    fn a_letter_cut_by_formatting_goes_to_its_first_part() {
        // বাংলা|দেশ: the sign ে is in the first piece, its letter দ in the second.
        let s = story(&[("evsjv‡", "SutonnyMJ"), ("`k", "SutonnyMJ")]);
        assert_eq!(edits(&s, uni()), [(0, 6, some("বাংলাদে"), "Nikosh".into()), (6, 8, some("শ"), "Nikosh".into())]);
        // Nothing is left for the second piece: it becomes empty.
        let s = story(&[("w", "SutonnyMJ"), ("K", "SutonnyMJ")]);
        assert_eq!(edits(&s, uni()), [(0, 1, some("কি"), "Nikosh".into()), (1, 2, some(""), "Nikosh".into())]);
    }

    #[test]
    fn gaps_get_the_font_and_fixed_marks_stay() {
        let s = story(&[("K\tL\u{2}M\r", "SutonnyMJ"), ("K\r\u{7}", "SutonnyMJ")]);
        let n = || "Nikosh".to_string();
        assert_eq!(edits(&s, uni()), [(0, 1, some("ক"), n()), (1, 2, None, n()), (2, 3, some("খ"), n()), (4, 5, some("গ"), n()), (5, 6, None, n()), (6, 7, some("ক"), n()), (7, 8, None, n())]);
        assert_eq!(s.plan(&uni()).edits.iter().map(|e| e.mark).collect::<Vec<_>>(), [false, false, false, false, true, false, true]);
    }

    #[test]
    fn fields_keep_their_code_and_automatic_numbers() {
        // A link: its words change, its code does not. A page number: nothing changes.
        let s = story(&[("\u{13} HYPERLINK \u{14}Avwg\u{15} \u{13} PAGE \u{14}12\u{15}", "SutonnyMJ")]);
        assert_eq!(edits(&s, uni()), [(13, 17, some("আমি"), "Nikosh".into()), (18, 19, None, "Nikosh".into())]);
        // A contents line: words, tab and a page number in a field inside the field.
        let s = story(&[("\u{13}TOC\u{14}K\t\u{13}PAGEREF\u{14}7\u{15}\u{15}", "SutonnyMJ")]);
        assert_eq!(edits(&s, uni()).len(), 2);
    }

    #[test]
    fn pictures_are_never_replaced() {
        // Word shows a picture as "/".
        let mut s = story(&[("K/L", "SutonnyMJ")]);
        s.protect(std::slice::from_ref(&(1..2)));
        assert_eq!(edits(&s, uni()).iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(), [(0, 1), (2, 3)]);
    }

    #[test]
    fn unknown_codes_stay_and_are_reported() {
        let s = story(&[("KŽL", "SutonnyMJ")]);
        let p = s.plan(&uni());
        assert_eq!(p.unknown, [1]);
        assert_eq!(p.edits.iter().map(|e| (e.start, e.end)).collect::<Vec<_>>(), [(0, 1), (2, 3)]);
    }

    #[test]
    fn only_bangla_becomes_bijoy() {
        let s = story(&[("Word (শব্দ) 5 টি pen", "Calibri")]);
        assert_eq!(edits(&s, bij()), [(6, 10, some("kã"), "SutonnyMJ".into()), (14, 16, some("wU"), "SutonnyMJ".into())]);
        assert_eq!(s.plan(&bij()).edits[0].looks, Looks::ToEnglish);
        // In a Bangla font the signs around go along, but figures and English do not.
        let s = story(&[("(শব্দ) 5\r", "Nikosh")]);
        assert_eq!(edits(&s, bij()), [(0, 7, some("(kã) "), "SutonnyMJ".into()), (8, 9, None, "SutonnyMJ".into())]);
    }

    #[test]
    fn neighbours_with_the_same_looks_are_asked_about_together() {
        let edit = |start, end, looks, mark| Edit { start, end, looks, mark, text: None, font: None, bangla: None, careful: false, ends: false };
        let (b, e) = (Looks::ToBangla, Looks::ToEnglish);
        // A mark may belong to a list, so it is looked at alone.
        let edits = [edit(0, 2, b, false), edit(2, 3, b, false), edit(3, 4, b, true), edit(4, 6, b, false), edit(8, 9, b, false), edit(9, 10, e, false)];
        assert_eq!(same_looks(&edits).map(|s| (s[0].start, s[s.len() - 1].end)).collect::<Vec<_>>(), [(0, 3), (3, 4), (4, 6), (8, 9), (9, 10)]);
    }

    #[test]
    fn text_is_cut_where_comments_and_bookmarks_begin_and_end() {
        let mut s = story(&[("Avwg Mvb MvB", "SutonnyMJ")]);
        s.cuts = vec![5, 8];
        let plan = s.plan(&uni());
        assert_eq!(plan.edits.iter().map(|e| (e.start, e.end, e.text.as_deref().unwrap(), e.careful)).collect::<Vec<_>>(), [(0, 5, "আমি ", true), (5, 8, "গান", true), (8, 12, " গাই", true)]);
        assert!(!story(&[("Avwg", "SutonnyMJ")]).plan(&uni()).edits[0].careful);
        assert_eq!(plan.edits.iter().map(|e| e.ends).collect::<Vec<_>>(), [true, true, false]);
    }

    #[test]
    fn a_letter_alone_in_a_comment_stays() {
        // Word deletes the comment together with its only letter, whatever is put next to it before.
        let mut s = story(&[("KLM", "SutonnyMJ")]);
        s.cuts = vec![1, 2];
        s.comments.push(1..2);
        let plan = s.plan(&uni());
        assert_eq!((plan.edits.iter().map(|e| e.start).collect::<Vec<_>>(), plan.unknown), (vec![0, 2], vec![1]));
    }

    #[test]
    fn figures() {
        let s = story(&[("Page 12, ৩৪", "Calibri"), ("56", "SutonnyMJ")]);
        assert_eq!(edits(&s, Job::BanglaFigures("Nikosh".into())), [(5, 7, some("১২"), "Nikosh".into())]);
        assert_eq!(edits(&s, Job::EnglishFigures), [(9, 11, some("34"), "".into())]);
        // Addresses and names keep their numbers.
        let s = story(&[("me2024@mail.com COVID-19 A4 ", "Calibri"), ("Zvs", "SutonnyMJ"), ("7", "Calibri")]);
        let figure = edits(&s, Job::BanglaFigures("Nikosh".into()));
        assert_eq!(figure, [(31, 32, some("৭"), "Nikosh".into())]);
    }

    #[test]
    fn another_font_only_for_the_same_kind() {
        let s = story(&[("Avwg ", "RinkiyMJ"), ("আমি me", "Kalpurush"), ("me", "Calibri")]);
        assert_eq!(edits(&s, Job::Font("SutonnyMJ".into())), [(0, 5, None, "SutonnyMJ".into())]);
        assert_eq!(edits(&s, Job::Font("Nikosh".into())), [(5, 11, None, "Nikosh".into())]);
        assert_eq!(edits(&s, Job::Font("Nirmala UI".into())), [(5, 11, None, "Nirmala UI".into())]);
    }

    #[test]
    fn one_font_for_another() {
        let s = story(&[("Avwg", "RinkiyMJ"), ("evsjv", "SutonnyMJ"), ("ok", "Calibri")]);
        let swap = Job::Swap { from: "rinkiymj".into(), to: "SutonnyMJ".into() };
        assert_eq!(edits(&s, swap.clone()), [(0, 4, None, "SutonnyMJ".into())]);
        assert!(swap.starts_from("RinkiyMJ") && !swap.starts_from("SutonnyMJ"));
        assert!(uni().starts_from("RinkiyMJ") && !uni().starts_from("Calibri"));
        assert!(!Job::EnglishFigures.starts_from("Nikosh"));
    }

    #[test]
    fn text_that_does_not_fit_is_refused() {
        let mut s = Story::default();
        assert!(!s.push(0, 3, "ab", Piece::default()));
        assert!(s.push(0, 3, "a😀", Piece::default()));
        assert_eq!(s.chars.iter().map(|c| c.at).collect::<Vec<_>>(), [0, 1]);
    }
}
