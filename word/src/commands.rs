//! What the buttons do. `talk`: ask and tell with windows; without it everything ends in the returned text.

use crate::check::{self, Repair};
use crate::doc::{self, Report};
use crate::obj::{Obj, Result};
use crate::story::{Job, Story};
use crate::{fonts, window};
use avrojoy_text::codes::{Kind, kind, own_codes};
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
            Job::ToUnicode(_) => "No Bijoy text found: no text here is in a Bijoy font such as SutonnyMJ.\nIf Bijoy text shows as English letters, press Check document.",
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
    let mut rows = Vec::new();
    for (font, places) in check::fonts(&stories) {
        let here = fonts::installed(&font);
        let other = match kind(&font) {
            Some(Kind::Bijoy) => &bijoy,
            Some(Kind::Unicode) => &bangla,
            None => "",
        };
        let swap = !here && !other.is_empty() && *other != font && fonts::installed(other);
        rows.push(Row {
            found: format!("Font {font}"),
            place: format!("{}, {}", count(places, "place", "places"), if here { "installed" } else { "not installed" }),
            repair: if swap { format!("Use {other} instead") } else { String::new() },
            fix: swap.then(|| Fix::Swap { from: font, to: other.to_string() }),
            ticked: swap,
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
            for fix in fixes {
                places += match fix {
                    Fix::WrongFont { doubt } => repair(&|s| check::wrong_font(s, &bijoy, *doubt), changed)?,
                    Fix::Swap { from, to } => convert(Job::Swap { from: from.clone(), to: to.clone() }, changed)?,
                    Fix::NoBangla => repair(&|s| check::no_bangla(s, &bangla, fonts::draws_bangla), changed)?,
                    Fix::Slips => repair(&check::slips, changed)?,
                    Fix::AllUnicode => convert(Job::ToUnicode(bangla.clone()), changed)?,
                };
            }
            Ok(places)
        })
    })?;
    Ok(format!("{} repaired. Ctrl+Z takes it back.", count(places, "place", "places")) + &leftovers(&reports.borrow()))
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
    let why = format!("{} may not be put inside a file, or is not on this PC.", stay.join(", "));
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
