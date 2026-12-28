//! What the buttons do. `talk`: ask and tell with windows; without it everything ends in the returned text.

use crate::check::{self, Repair};
use crate::doc::{self, Report};
use crate::obj::{Obj, Result};
use crate::story::{Job, Story};
use crate::{fonts, window};
use avrojoy_text::codes::{Kind, adarsha, kind, old_codes, own_codes};
use std::cell::{Cell, RefCell};

/// One line of "Check document".
pub struct Row {
    pub found: String,
    pub place: String,
    pub repair: String,
    pub fix: Option<Fix>,
    pub ticked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fix {
    /// `doubt`: single words that may as well be English.
    WrongFont { doubt: bool },
    Swap { from: String, to: String },
    /// A font that came with Avrojoy.
    Install(String),
    NoBangla,
    Slips,
    AllUnicode,
}

/// Runs one button. The text is empty when the user said no.
pub fn press(app: &Obj, button: &str, talk: bool) -> Result<String> {
    if app.obj("Documents")?.int("Count")? == 0 {
        return Ok("Open a document first.".into());
    }
    let doc = app.obj("ActiveDocument")?;
    if let Some(why) = closed(&doc, talk)? {
        return Ok(why);
    }
    let (bangla, bijoy) = (fonts::chosen(Kind::Unicode), fonts::chosen(Kind::Bijoy));
    match button {
        "ToUnicode" => work(app, &doc, "Bijoy to Unicode", &Job::ToUnicode(bangla), talk),
        "ToBijoy" => work(app, &doc, "Unicode to Bijoy", &Job::ToBijoy(bijoy), talk),
        "BanglaFigures" => work(app, &doc, "Bangla numbers", &Job::BanglaFigures(bangla), talk),
        "EnglishFigures" => work(app, &doc, "English numbers", &Job::EnglishFigures, talk),
        "Check" => check(app, &doc, talk),
        "SendReady" => send_ready(app, &doc, talk),
        _ => Ok(format!("No button named {button}.")),
    }
}

/// Why the document cannot be changed now, in plain words.
fn closed(doc: &Obj, talk: bool) -> Result<Option<String>> {
    if doc.int("ProtectionType")? != -1 {
        return Ok(Some("This document is protected. Remove the protection first (Review > Restrict Editing).".into()));
    }
    if doc.int("Final").is_ok_and(|f| f != 0) {
        return Ok(Some("This document is marked as final. Choose Edit Anyway first.".into()));
    }
    if doc::tracked(doc)? {
        return Ok(Some("This document has tracked changes. Accept or reject them first (Review tab), so that none gets lost.".into()));
    }
    let tracked = doc.int("TrackRevisions")? != 0;
    if tracked && !(talk && window::ask("Track Changes is on. Avrojoy will not mark its own changes. Go on?")) {
        return Ok(Some(if talk { String::new() } else { "Track Changes is on.".into() }));
    }
    Ok(None)
}

/// Track Changes is off while Avrojoy works, and then as it was.
fn untracked<T>(doc: &Obj, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let tracked = doc.int("TrackRevisions")? != 0;
    if tracked {
        doc.put("TrackRevisions", false)?;
    }
    let out = work();
    if tracked {
        doc.put("TrackRevisions", true)?;
    }
    out
}

fn work(app: &Obj, doc: &Obj, name: &str, job: &Job, talk: bool) -> Result<String> {
    let (ranges, whole) = doc::target(app, doc)?;
    let report = untracked(doc, || doc::one_step(app, doc, name, |changed| doc::convert(doc, ranges, whole, job, changed)))?;
    let text = result(job, &report);
    if talk && !report.unknown.is_empty() {
        for (i, place) in report.unknown.iter().enumerate() {
            let _ = place.call("Select", &[]);
            let more = i + 1 < report.unknown.len();
            let question = format!("{text}\n\nCharacter {} of {} is now selected.{}", i + 1, report.unknown.len(), if more { " Show the next one?" } else { "" });
            if !more {
                window::say(&question);
            } else if !window::ask(&question) {
                break;
            }
        }
        return Ok(String::new());
    }
    Ok(text)
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// What happened, in one or two sentences. More than one line: worth a window of its own.
fn result(job: &Job, report: &Report) -> String {
    if report.places == 0 {
        let nothing = match job {
            Job::ToUnicode(_) => "No Bijoy text found: no text here is in a Bijoy font such as SutonnyMJ, or in AdarshaLipi.\nIf Bijoy text shows as English letters, press Check document.",
            Job::ToBijoy(_) => "No Unicode Bangla text found.\nNothing was changed.",
            Job::BanglaFigures(_) => "No English numbers found.\nNumbers in a Bijoy font already show as Bangla.",
            Job::EnglishFigures => "No Unicode Bangla numbers found.\nNumbers in a Bijoy font only look Bangla. Press Bijoy to Unicode first.",
            Job::Font(_) | Job::Swap { .. } => "Nothing to change.",
        };
        return nothing.to_string() + &leftovers(&[report]);
    }
    let mut text = match job {
        Job::ToUnicode(font) => format!("{} now in Unicode, font {font}.", count(report.words, "word is", "words are")),
        Job::ToBijoy(font) => format!("{} now in Bijoy, font {font}.", count(report.words, "word is", "words are")),
        Job::BanglaFigures(_) | Job::EnglishFigures => format!("{} changed.", count(report.places, "number", "numbers")),
        Job::Font(font) | Job::Swap { to: font, .. } => format!("Bangla text is now in {font}."),
    };
    text += " Ctrl+Z takes it back.";
    if !job.font().is_empty() && !fonts::installed(job.font()) {
        text += &format!("\n{} is not installed on this PC, so the text will not look right here.", job.font());
    }
    text + &leftovers(&[report])
}

/// What a conversion left as it was, each on a line of its own.
fn leftovers(reports: &[impl std::borrow::Borrow<Report>]) -> String {
    let sum = |what: fn(&Report) -> usize| reports.iter().map(|r| what(r.borrow())).sum::<usize>();
    let (unknown, locked) = (sum(|r| r.unknown.len()), sum(|r| r.locked));
    let mut text = String::new();
    if reports.iter().any(|r| r.borrow().numbers) {
        text += "\nList numbers that Word writes itself keep their old font, so that they look the same.";
    }
    if unknown > 0 {
        text += &format!("\n{} could not be converted and stayed as before.", count(unknown, "character", "characters"));
    }
    if locked > 0 {
        text += &format!("\n{} stayed as before, because Word does not let anybody change the text.", count(locked, "locked field", "locked fields"));
    }
    text
}

/// Another font in the ribbon: remember it, and offer to change the text that is there.
pub fn choose_font(app: &Obj, wanted: Kind, font: &str, talk: bool) -> Result<String> {
    fonts::choose(wanted, font);
    let Ok(doc) = app.obj("ActiveDocument") else { return Ok(String::new()) };
    let job = Job::Font(font.to_string());
    let name = if wanted == Kind::Bijoy { "Bijoy" } else { "Unicode Bangla" };
    if talk && !(doc::finds(&doc, &job)? && window::ask(&format!("Change all {name} text in this document to {font} too?"))) {
        return Ok(String::new());
    }
    if let Some(why) = closed(&doc, talk)? {
        return Ok(why);
    }
    let ranges = doc::stories(&doc)?;
    let report = untracked(&doc, || doc::one_step(app, &doc, "Change font", |changed| doc::convert(&doc, ranges, true, &job, changed)))?;
    Ok(result(&job, &report))
}

/// What helps when a font is not on this PC: the font itself, or else text that can be read without it.
fn remedy(font: &str, packed: &[String], bangla: &str, bijoy: &str, here: impl Fn(&str) -> bool) -> Option<Fix> {
    if let Some(ours) = packed.iter().find(|p| p.eq_ignore_ascii_case(font)) {
        return Some(Fix::Install(ours.clone()));
    }
    let other = match kind(font) {
        Some(Kind::Bijoy) => bijoy,
        Some(Kind::Unicode) => bangla,
        None => "",
    };
    if !other.is_empty() && other != font && here(other) {
        return Some(Fix::Swap { from: font.into(), to: other.into() });
    }
    old_codes(font).then_some(Fix::AllUnicode)
}

/// A file was opened: names the Bangla fonts that are missing here, and offers to repair that at once.
pub fn opened(app: &Obj, doc: &Obj, talk: bool) -> Result<String> {
    // Nobody asked for this look, so a file that Word does not let us read is no reason for a message.
    let Ok(missing) = doc::missing_fonts(doc) else { return Ok(String::new()) };
    if missing.is_empty() {
        return Ok(String::new());
    }
    let (packed, bangla, bijoy) = (fonts::packed(), fonts::chosen(Kind::Unicode), fonts::chosen(Kind::Bijoy));
    let closed = closed(doc, false)?;
    let (mut fixes, mut helped, mut lost, mut kept) = (Vec::new(), Vec::new(), Vec::new(), false);
    for font in &missing {
        match remedy(font, &packed, &bangla, &bijoy, fonts::installed) {
            None => lost.push(font.as_str()),
            Some(fix) => {
                helped.push(font.as_str());
                if closed.is_some() && !matches!(fix, Fix::Install(_)) {
                    kept = true;
                } else if !fixes.contains(&fix) {
                    fixes.push(fix);
                }
            }
        }
    }
    let fixes = only_needed(fixes);
    let mut text = missing_text(&helped, &fixes, &lost, &bangla);
    if let Some(why) = closed.filter(|_| kept) {
        text += &format!("\n\nThe text itself cannot be changed yet. {why}");
    }
    text += "\n\nTo stop this check, untick \"Check files when opened\" in the Avrojoy tab.";
    if !talk || fixes.is_empty() {
        return Ok(text);
    }
    if window::ask(&format!("{text}\n\nRepair it now?")) { fix(app, doc, &fixes) } else { Ok(String::new()) }
}

/// Text that becomes Unicode needs no Bijoy font any more.
fn only_needed(mut fixes: Vec<Fix>) -> Vec<Fix> {
    if fixes.contains(&Fix::AllUnicode) {
        let bijoy = |f: &Fix| matches!(f, Fix::Install(font) | Fix::Swap { from: font, .. } if kind(font) == Some(Kind::Bijoy));
        fixes.retain(|f| !bijoy(f));
    }
    fixes
}

/// `helped`: missing fonts that `fixes` takes care of; `lost`: the others.
fn missing_text(helped: &[&str], fixes: &[Fix], lost: &[&str], bangla: &str) -> String {
    let all = [helped, lost].concat().join(", ");
    let mut text = format!("This file uses Bangla fonts that are not on this PC: {all}.\nIts text may look wrong or unreadable here.");
    if !fixes.is_empty() {
        text += "\n\nAvrojoy can repair it:";
    }
    for fix in fixes {
        text += &match fix {
            Fix::Install(font) => format!("\n- Install {font}"),
            Fix::Swap { from, to } => format!("\n- Show {from} text in {to}"),
            _ => format!("\n- Change the old Bangla text to Unicode, font {bangla}"),
        };
    }
    if !lost.is_empty() {
        text += &format!("\n\nAvrojoy does not have {}. Ask the sender for the font, or for a PDF.", lost.join(", "));
    }
    if fixes.iter().any(|f| !matches!(f, Fix::Install(_))) {
        text += "\n\nThe file on the disk stays as it is until you save. Ctrl+Z takes a change back.";
    }
    text
}

fn check(app: &Obj, doc: &Obj, talk: bool) -> Result<String> {
    let mut rows = find(doc)?;
    if !talk {
        return Ok(rows.iter().map(|r| format!("[{}] {} | {} | {}\n", if r.fix.is_none() { "-" } else if r.ticked { "x" } else { " " }, r.found, r.place, r.repair)).collect());
    }
    if rows.is_empty() {
        return Ok("This document has no text yet.".into());
    }
    if !window::choose(&mut rows) {
        return Ok(String::new());
    }
    fix(app, doc, &rows.into_iter().filter(|r| r.ticked).filter_map(|r| r.fix).collect::<Vec<_>>())
}

/// Repairs what Check document ticks by itself. For macros and tests.
pub fn fix_ticked(app: &Obj) -> Result<String> {
    let doc = app.obj("ActiveDocument")?;
    if let Some(why) = closed(&doc, false)? {
        return Ok(why);
    }
    fix(app, &doc, &find(&doc)?.into_iter().filter(|r| r.ticked).filter_map(|r| r.fix).collect::<Vec<_>>())
}

/// Everything there is to say about the fonts and the writing.
fn find(doc: &Obj) -> Result<Vec<Row>> {
    let app = doc.obj("Application")?;
    let _busy = doc::Busy::new(&app);
    let stories: Vec<Story> = doc::stories(doc)?.iter().map(doc::read).collect::<Result<_>>()?;
    let (bangla, bijoy) = (fonts::chosen(Kind::Unicode), fonts::chosen(Kind::Bijoy));
    let packed = fonts::packed();
    let mut rows = Vec::new();
    for (font, places) in check::fonts(&stories) {
        let here = fonts::installed(&font);
        let fix = if here { None } else { remedy(&font, &packed, &bangla, &bijoy, fonts::installed) };
        rows.push(Row {
            found: format!("Font {font}"),
            place: format!("{}, {}", count(places, "place", "places"), if here { "installed" } else { "not installed" }),
            repair: match &fix {
                Some(Fix::Install(_)) => "Install it".into(),
                Some(Fix::Swap { to, .. }) => format!("Use {to} instead"),
                Some(_) => "Old Bangla codes: change to Unicode".into(),
                None if adarsha(&font) => "Old Bangla codes: press Bijoy to Unicode".into(),
                None => String::new(),
            },
            ticked: fix.is_some(),
            fix,
        });
    }
    let mut add = |found: &str, repairs: Vec<Repair>, fix: Fix, ticked: bool| {
        if let Some(first) = repairs.first() {
            let short = |s: &str| if s.chars().count() > 24 { s.chars().take(24).collect::<String>() + "…" } else { s.to_string() };
            let repair = if first.before == first.after { format!("{} -> {bangla}", short(&first.before)) } else { format!("{} -> {}", short(&first.before), short(&first.after)) };
            rows.push(Row { found: found.into(), place: count(repairs.len(), "place", "places"), repair, fix: Some(fix), ticked });
        }
    };
    let all = |look: &dyn Fn(&Story) -> Vec<Repair>| stories.iter().flat_map(look).collect::<Vec<_>>();
    add("Bijoy text in the wrong font", all(&|s| check::wrong_font(s, &bijoy, false)), Fix::WrongFont { doubt: false }, true);
    add("Bijoy or an English word?", all(&|s| check::wrong_font(s, &bijoy, true)), Fix::WrongFont { doubt: true }, false);
    add("Bangla in a font without Bangla", all(&|s| check::no_bangla(s, &bangla, fonts::draws_bangla)), Fix::NoBangla, true);
    add("Typing slips", all(&check::slips), Fix::Slips, true);
    if check::mixed(&stories) {
        rows.push(Row {
            found: "Bijoy and Unicode are mixed".into(),
            place: "whole document".into(),
            repair: "Make all Unicode".into(),
            fix: Some(Fix::AllUnicode),
            ticked: false,
        });
    }
    Ok(rows)
}

fn fix(app: &Obj, doc: &Obj, fixes: &[Fix]) -> Result<String> {
    if fixes.is_empty() {
        return Ok("Nothing was ticked, so nothing was changed.".into());
    }
    let (install, mut fixes): (Vec<&Fix>, Vec<&Fix>) = fixes.iter().partition(|f| matches!(f, Fix::Install(_)));
    let install: Vec<&str> = install.into_iter().filter_map(|f| if let Fix::Install(font) = f { Some(font.as_str()) } else { None }).collect();
    let mut text = String::new();
    if !install.is_empty() {
        let left = fonts::install(&install);
        let there: Vec<&str> = install.into_iter().filter(|f| !left.contains(f)).collect();
        if !there.is_empty() {
            text += &format!("Now on this PC: {}.\n", there.join(", "));
        }
        if !left.is_empty() {
            text += &format!("Could not be installed: {}. Try it in Avrojoy: Settings, Fonts.\n", left.join(", "));
        }
    }
    if fixes.is_empty() {
        return Ok(text.trim_end().into());
    }
    let mut seen = Vec::new();
    fixes.retain(|f| !seen.contains(f) && { seen.push(*f); true }); // two missing fonts can need the same repair
    let (bangla, bijoy) = (fonts::chosen(Kind::Unicode), fonts::chosen(Kind::Bijoy));
    let repair = |look: &dyn Fn(&Story) -> Vec<Repair>, changed: &Cell<bool>| -> Result<usize> {
        let mut places = 0;
        for range in doc::stories(doc)? {
            let repairs = look(&doc::read(&range)?);
            let r = range.obj("Duplicate")?;
            for repair in repairs.iter().rev() {
                r.call("SetRange", &[repair.edit.start.into(), repair.edit.end.into()])?;
                doc::apply(&r, &repair.edit, changed)?;
            }
            places += repairs.len();
        }
        Ok(places)
    };
    let reports = RefCell::new(Vec::new());
    let convert = |job: Job, changed: &Cell<bool>| -> Result<usize> {
        let report = doc::convert(doc, doc::stories(doc)?, true, &job, changed)?;
        let places = report.places;
        reports.borrow_mut().push(report);
        Ok(places)
    };
    let places = untracked(doc, || {
        doc::one_step(app, doc, "Check document", |changed| {
            let mut places = 0;
            for fix in &fixes {
                places += match fix {
                    Fix::WrongFont { doubt } => repair(&|s| check::wrong_font(s, &bijoy, *doubt), changed)?,
                    Fix::Swap { from, to } => convert(Job::Swap { from: from.clone(), to: to.clone() }, changed)?,
                    Fix::NoBangla => repair(&|s| check::no_bangla(s, &bangla, fonts::draws_bangla), changed)?,
                    Fix::Slips => repair(&check::slips, changed)?,
                    Fix::AllUnicode => convert(Job::ToUnicode(bangla.clone()), changed)?,
                    Fix::Install(_) => 0, // done above
                };
            }
            Ok(places)
        })
    })?;
    Ok(text + &format!("{} repaired. Ctrl+Z takes it back.", count(places, "place", "places")) + &leftovers(&reports.borrow()))
}

/// Puts the Bangla fonts inside the file, so that it looks right on a PC without them.
fn send_ready(app: &Obj, doc: &Obj, talk: bool) -> Result<String> {
    let stories: Vec<Story> = doc::stories(doc)?.iter().map(doc::read).collect::<Result<_>>()?;
    let used: Vec<String> = check::fonts(&stories).into_iter().map(|f| f.0).filter(|f| kind(f).is_some() || own_codes(f)).collect();
    if used.is_empty() {
        return Ok("No text in a Bangla font found, so there is no font to put inside.\nNothing was changed.".into());
    }
    let stay: Vec<&str> = used.iter().filter(|f| !fonts::may_travel(f)).map(String::as_str).collect();
    if stay.is_empty() {
        return embed(doc, &used);
    }
    let why = format!("{} cannot be sent inside a file, or is not on this PC.", stay.join(", "));
    // The font of the ribbon, or else the first one whose maker allows it.
    let font = std::iter::once(fonts::chosen(Kind::Unicode)).chain(fonts::choices(Kind::Unicode)).find(|f| fonts::may_travel(f));
    let offer = match &font {
        Some(font) => format!("{why}\n\nYes: change the text to Unicode in {font} and put that font inside.\nNo: save a PDF, which looks the same everywhere."),
        None => format!("{why}\n\nSave a PDF instead? It looks the same everywhere."),
    };
    if !talk {
        return Ok(offer);
    }
    match font {
        Some(font) => match window::ask_three(&offer) {
            Some(true) => {
                let left = untracked(doc, || {
                    doc::one_step(app, doc, "Send-ready", |changed| {
                        let first = doc::convert(doc, doc::stories(doc)?, true, &Job::ToUnicode(font.clone()), changed)?;
                        doc::convert(doc, doc::stories(doc)?, true, &Job::Font(font.clone()), changed)?;
                        Ok(leftovers(&[first]))
                    })
                })?;
                return Ok(embed(doc, &[font])? + &left);
            }
            Some(false) => {}
            None => return Ok(String::new()),
        },
        None if !window::ask(&offer) => return Ok(String::new()),
        None => {}
    }
    // Word's own window for saving, so nothing is overwritten without asking.
    let dialog = app.item("Dialogs", &[84.into()])?;
    dialog.put("Format", 17)?;
    dialog.call("Show", &[])?;
    Ok(String::new())
}

fn embed(doc: &Obj, used: &[String]) -> Result<String> {
    doc.put("EmbedTrueTypeFonts", true)?;
    doc.put("SaveSubsetFonts", false)?;
    Ok(format!("Save the file now (Ctrl+S).\n{} will then be inside it, so it looks right on a PC without the font.", used.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn help(font: &str) -> Option<Fix> {
        let packed = ["SutonnyMJ".to_string(), "Nikosh".to_string()];
        remedy(font, &packed, "Kalpurush", "RinkiyMJ", |f| ["Kalpurush", "RinkiyMJ"].contains(&f))
    }

    #[test]
    fn a_missing_font_is_added_when_avrojoy_has_it() {
        assert_eq!(help("SutonnyMJ"), Some(Fix::Install("SutonnyMJ".into())));
        assert_eq!(help("nikosh"), Some(Fix::Install("Nikosh".into())), "Word does not care about capitals");
    }

    #[test]
    fn without_the_font_the_text_gets_another_one_or_unicode() {
        assert_eq!(help("PadmaMJ"), Some(Fix::Swap { from: "PadmaMJ".into(), to: "RinkiyMJ".into() }));
        assert_eq!(help("SolaimanLipi"), Some(Fix::Swap { from: "SolaimanLipi".into(), to: "Kalpurush".into() }));
        assert_eq!(help("AdarshaLipiNormal"), Some(Fix::AllUnicode));
        assert_eq!(remedy("PadmaMJ", &[], "Kalpurush", "SutonnyMJ", |f| f == "Kalpurush"), Some(Fix::AllUnicode), "no Bijoy font here at all");
        assert_eq!(help("ArialMJ"), None, "its codes are not known");
        assert_eq!(help("Gill Sans"), None);
    }

    #[test]
    fn a_bijoy_font_is_not_needed_when_all_old_text_becomes_unicode() {
        let (add, swap) = (|f: &str| Fix::Install(f.into()), Fix::Swap { from: "PadmaMJ".into(), to: "RinkiyMJ".into() });
        assert_eq!(only_needed(vec![add("SutonnyMJ"), add("Nikosh"), swap.clone(), Fix::AllUnicode]), [add("Nikosh"), Fix::AllUnicode]);
        assert_eq!(only_needed(vec![add("SutonnyMJ"), swap.clone()]), [add("SutonnyMJ"), swap]);
    }

    #[test]
    fn says_what_is_missing_and_what_it_will_do() {
        let fixes = [Fix::Install("SutonnyMJ".into()), Fix::AllUnicode];
        let text = missing_text(&["SutonnyMJ", "AdarshaLipiNormal"], &fixes, &["ArialMJ"], "Kalpurush");
        for part in ["not on this PC", "SutonnyMJ, AdarshaLipiNormal, ArialMJ", "Install SutonnyMJ", "Unicode, font Kalpurush", "Ask the sender", "Ctrl+Z"] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let text = missing_text(&["SutonnyMJ"], &fixes[..1], &[], "Kalpurush");
        assert!(!text.contains("Ask the sender") && !text.contains("Ctrl+Z"), "adding a font does not change the file: {text}");
    }
}
