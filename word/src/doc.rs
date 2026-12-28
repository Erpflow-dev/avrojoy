//! Reads and changes the open Word document.

use crate::obj::{Error, Obj, Result};
use crate::{check, fonts};
use avrojoy_text::codes::{Kind, kind};
use crate::story::{Class, Edit, Job, Looks, Piece, Story, same_looks};
use std::cell::Cell;
use std::ops::Range;

/// Unit for Range.MoveEnd: up to the next change of formatting.
const FORMATTING: i32 = 13;
/// What Word answers when a size, bold or italic is not the same everywhere in the range.
const MIXED: f64 = 9_999_999.0;

#[derive(Default)]
pub struct Report {
    pub words: usize,
    /// Places where anything changed, text or font.
    pub places: usize,
    /// Codes that were left as they are.
    pub unknown: Vec<Obj>,
    /// Numbers that Word writes itself kept their font, so that they look as before.
    pub numbers: bool,
    /// Locked fields and lists to choose from, whose text Word does not let anybody change.
    pub locked: usize,
}

/// The parts of the document to work on, and whether that is all of it.
pub fn target(app: &Obj, doc: &Obj) -> Result<(Vec<Obj>, bool)> {
    let selection = app.obj("Selection")?;
    let chosen = match selection.int("Type")? {
        // A column: its cells do not stand next to each other in the text.
        4 => selection.obj("Cells")?.members().filter_map(|c| c.obj("Range").ok()).collect(),
        8 => frames(&selection),
        6 => return Err(Error("A block of letters is selected, and Word gives only whole lines of it. Select the lines, or nothing for the whole document.".into())),
        1 | 7 => Vec::new(),
        _ if selection.int("Start")? == selection.int("End")? => Vec::new(),
        _ => vec![selection.obj("Range")?],
    };
    let whole = chosen.is_empty();
    if whole && matches!(selection.int("Type")?, 7 | 8) {
        return Err(Error("The selected picture or shape has no text. Select some text, or nothing for the whole document.".into()));
    }
    Ok((if whole { stories(doc)? } else { chosen }, whole))
}

/// Body, footnotes, endnotes, comments, text boxes, headers and footers.
pub fn stories(doc: &Obj) -> Result<Vec<Obj>> {
    let all = doc.obj("StoryRanges")?;
    let mut out = Vec::new();
    for number in 1..=11 {
        let mut next = all.item("Item", &[number.into()]);
        while let Ok(story) = next {
            next = story.obj("NextStoryRange");
            if number >= 6 {
                out.extend(frames(&story)); // text boxes in headers and footers are in no list of their own
            }
            out.push(story);
        }
    }
    Ok(out)
}

fn frames(owner: &Obj) -> Vec<Obj> {
    let Ok(shapes) = owner.obj("ShapeRange") else { return Vec::new() };
    let (mut out, mut open) = (Vec::new(), shapes.members().collect::<Vec<_>>());
    while let Some(shape) = open.pop() {
        // Shapes inside a group and on a drawing canvas.
        match shape.int("Type") {
            Ok(6) => open.extend(shape.obj("GroupItems").iter().flat_map(Obj::members)),
            Ok(20) => open.extend(shape.obj("CanvasItems").iter().flat_map(Obj::members)),
            _ => out.extend(shape.obj("TextFrame").ok().filter(|f| f.int("HasText").is_ok_and(|h| h != 0)).and_then(|f| f.obj("TextRange").ok())),
        }
    }
    out
}

/// Has the document tracked changes, anywhere? `Document.Revisions` leaves out headers and notes.
pub fn tracked(doc: &Obj) -> Result<bool> {
    let any = |o: &Obj| Ok::<_, Error>(o.obj("Revisions")?.int("Count")? > 0);
    Ok(any(doc)? || stories(doc)?.iter().any(|s| any(s).unwrap_or(false)))
}

pub fn read(range: &Obj) -> Result<Story> {
    let (start, end) = (range.int("Start")?, range.int("End")?);
    let r = range.obj("Duplicate")?;
    let mode = r.obj("TextRetrievalMode")?;
    mode.put("IncludeFieldCodes", true)?;
    mode.put("IncludeHiddenText", true)?;
    let mut story = Story::default();
    let mut at = start;
    while at < end {
        r.call("SetRange", &[at.into(), at.into()])?;
        r.call("MoveEnd", &[FORMATTING.into(), 1.into()])?;
        let next = r.int("End")?.min(end);
        if next <= at {
            break;
        }
        r.call("SetRange", &[at.into(), next.into()])?;
        let (text, font) = (r.text("Text")?, r.obj("Font")?);
        let piece = Piece { font: font.text("Name")?, bangla: font.text("NameBi")? };
        if !story.push(at, next, &text, piece.clone()) {
            for one in at..next {
                r.call("SetRange", &[one.into(), (one + 1).into()])?;
                let text = r.text("Text")?;
                // What cannot be read alone is something other than a letter.
                if !story.push(one, one + 1, &text, piece.clone()) {
                    story.push(one, one + 1, "\0", piece.clone());
                }
            }
        }
        at = next;
    }
    // The sign between a field's code and its visible text reads as nothing, but its place is known.
    for field in range.obj("Fields").iter().flat_map(Obj::members) {
        let at = field.obj("Code")?.int("End")?;
        if let Ok(i) = story.chars.binary_search_by_key(&at, |c| c.at)
            && story.chars[i].c == '\0'
        {
            story.chars[i].c = '\u{14}';
        }
    }
    let mut places: Vec<Range<i32>> = Vec::new();
    for things in ["InlineShapes", "OMaths"] {
        for thing in range.obj(things).iter().flat_map(Obj::members) {
            let r = thing.obj("Range")?;
            places.push(r.int("Start")?..r.int("End")?);
        }
    }
    for control in range.obj("ContentControls").iter().flat_map(Obj::members) {
        if matches!(control.int("Type"), Ok(4 | 7)) || control.int("LockContents").is_ok_and(|l| l != 0) {
            let r = control.obj("Range")?;
            story.locked.push(r.int("Start")?..r.int("End")?);
        }
    }
    places.extend(story.locked.iter().cloned());
    story.protect(&places);
    let marks = range.obj("Bookmarks");
    let _ = marks.as_ref().map(|m| m.put("ShowHidden", true)); // contents lists and cross-references use hidden ones
    for place in marks.iter().flat_map(Obj::members) {
        story.cuts.extend([place.int("Start")?, place.int("End")?]);
    }
    for place in range.obj("Comments").iter().flat_map(Obj::members).filter_map(|c| c.obj("Scope").ok()) {
        let place = place.int("Start")?..place.int("End")?;
        story.cuts.extend([place.start, place.end]);
        story.comments.push(place);
    }
    story.cuts.sort_unstable();
    Ok(story)
}

/// Shows that Word is busy with Avrojoy.
pub struct Busy<'a>(&'a Obj);

impl<'a> Busy<'a> {
    pub fn new(app: &'a Obj) -> Self {
        let system = app.obj("System");
        let _ = system.and_then(|s| s.put("Cursor", 0)); // the turning ring
        let _ = app.put("StatusBar", "Avrojoy is working. A long document can take a minute...");
        Busy(app)
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        let _ = self.0.obj("System").and_then(|s| s.put("Cursor", 2));
        let _ = self.0.put("StatusBar", "");
    }
}

/// Puts things back the way they were, also after an error.
struct Quiet<'a> {
    app: &'a Obj,
    smart: Option<i32>,
    _busy: Busy<'a>,
}

impl<'a> Quiet<'a> {
    fn new(app: &'a Obj, name: &str) -> Result<Self> {
        let _busy = Busy::new(app);
        let options = app.obj("Options");
        // "Smart cut and paste" removes spaces next to a deleted word.
        let smart = options.as_ref().ok().and_then(|o| o.int("SmartCutPaste").ok());
        let _ = options.and_then(|o| o.put("SmartCutPaste", false));
        let _ = app.put("ScreenUpdating", false);
        let quiet = Quiet { app, smart, _busy };
        // Without it Ctrl+Z would take back only one of very many changes.
        app.obj("UndoRecord")?.call("StartCustomRecord", &[name.into()])?;
        Ok(quiet)
    }
}

impl Drop for Quiet<'_> {
    fn drop(&mut self) {
        let _ = self.app.obj("UndoRecord").and_then(|u| u.call("EndCustomRecord", &[]));
        let _ = self.app.put("ScreenUpdating", true);
        if let Some(on) = self.smart {
            let _ = self.app.obj("Options").and_then(|o| o.put("SmartCutPaste", on != 0));
        }
    }
}

/// Does the work as one step for Ctrl+Z. After an error it is taken back, and the error says so.
pub fn one_step<T>(app: &Obj, doc: &Obj, name: &str, work: impl FnOnce(&Cell<bool>) -> Result<T>) -> Result<T> {
    let changed = Cell::new(false);
    let quiet = Quiet::new(app, name)?;
    let out = work(&changed);
    drop(quiet);
    out.map_err(|e| {
        let back = !changed.get() || doc.call("Undo", &[1.into()]).is_ok_and(|done| bool::try_from(&done).unwrap_or(false));
        let now = if back { "The document is as before." } else { "The document may be half changed. Press Ctrl+Z until it looks right." };
        Error(format!("{}\n\n{now}", e.0))
    })
}

/// Bangla fonts that the text uses and this PC does not have. Much quicker than reading the whole document.
pub fn missing_fonts(doc: &Obj) -> Result<Vec<String>> {
    let mut names = check::bangla_fonts(&doc.obj("Content")?.text("WordOpenXML")?);
    names.retain(|f| !fonts::installed(f));
    if !names.is_empty() {
        let stories = stories(doc)?;
        names.retain(|f| stories.iter().any(|s| uses(s, f).unwrap_or(false)));
    }
    Ok(names)
}

/// Is any text in this font? Spaces do not count. Unicode Bangla has a font of its own, beside the one for English.
fn uses(range: &Obj, font: &str) -> Result<bool> {
    let (place, letter) = if kind(font) == Some(Kind::Unicode) { ("NameBi", "[ক-হ]") } else { ("Name", "[! ^13]") };
    let find = range.obj("Duplicate")?.obj("Find")?;
    find.call("ClearFormatting", &[])?;
    find.obj("Font")?.put(place, font)?;
    // Text, case, whole words, wildcards, sounds like, word forms, forward, stop at the end, look at the formatting.
    let how = [letter.into(), false.into(), false.into(), true.into(), false.into(), false.into(), true.into(), 0.into(), true.into()];
    Ok(bool::try_from(&find.call("Execute", &how)?)?)
}

/// Would the job change anything?
pub fn finds(doc: &Obj, job: &Job) -> Result<bool> {
    for range in stories(doc)? {
        if !read(&range)?.plan(job).edits.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `whole`: the ranges are the whole document, so its styles change too.
pub fn convert(doc: &Obj, ranges: Vec<Obj>, whole: bool, job: &Job, changed: &Cell<bool>) -> Result<Report> {
    let mut report = Report::default();
    let styles = if whole { styles(doc, job)? } else { Vec::new() };
    // Before the text: bold given to a style later would switch off the bold of its text.
    for style in &styles {
        copy_looks(&style.obj("Font")?, Looks::default_for(job), changed)?;
    }
    let mut keep = Vec::new();
    for range in ranges {
        let story = read(&range)?;
        let plan = story.plan(job);
        report.locked += story.locked.iter().filter(|p| story.concerns(job, p)).count();
        let mut hold: Vec<(i32, i32, String)> = Vec::new(); // places that keep their font, counted before the changes
        if !styles.is_empty() {
            let fixed = |c: &crate::story::Char| c.class == Class::Fixed || plan.unknown.binary_search(&c.at).is_ok();
            for run in story.chars.chunk_by(|a, b| a.piece == b.piece && fixed(a) == fixed(b)).filter(|r| fixed(&r[0])) {
                let font = &story.pieces[run[0].piece].font;
                if job.starts_from(font) {
                    hold.push((run[0].at, run[run.len() - 1].at + 1, font.clone()));
                }
            }
        }
        let r = range.obj("Duplicate")?;
        for same in same_looks(&plan.edits).filter(|s| !s[0].mark) {
            r.call("SetRange", &[same[0].start.into(), same[same.len() - 1].end.into()])?;
            if !copy_looks(&r.obj("Font")?, same[0].looks, changed)? {
                for edit in same {
                    r.call("SetRange", &[edit.start.into(), edit.end.into()])?;
                    copy_looks(&r.obj("Font")?, edit.looks, changed)?;
                }
            }
        }
        let mut spans: Vec<(&Edit, i32)> = Vec::new(); // a change, and how long its text is afterwards
        for edit in plan.edits.iter().rev() {
            r.call("SetRange", &[edit.start.into(), edit.end.into()])?;
            if edit.mark && let Ok(list @ 1..) = r.obj("ListFormat").and_then(|l| l.int("ListType")) {
                report.numbers |= !matches!(list, 2 | 6); // bullets
                if !styles.is_empty() {
                    hold.push((edit.start, edit.end, r.obj("Font")?.text("Name")?));
                }
                continue;
            }
            if edit.mark {
                copy_looks(&r.obj("Font")?, edit.looks, changed)?;
            }
            write(&r, edit, changed)?;
            report.places += 1;
            report.words += edit.text.as_ref().map_or(0, |t| t.split_whitespace().count());
            let length = edit.text.as_ref().map_or(edit.end - edit.start, |t| t.encode_utf16().count() as i32);
            spans.push((edit, length));
        }
        // Font names last, for as much text at once as possible: that is the slow part in Word.
        let mut moved = 0;
        let mut together: Vec<(i32, i32, &Edit)> = Vec::new();
        let mut shifts: Vec<(i32, i32)> = Vec::new(); // from here on the text stands so much further on
        for (edit, length) in spans.into_iter().rev() {
            let start = edit.start + moved;
            moved += length - (edit.end - edit.start);
            shifts.push((edit.end, moved));
            match together.last_mut() {
                Some((_, end, first)) if *end == start && first.font == edit.font && first.bangla == edit.bangla => *end += length,
                _ => together.push((start, start + length, edit)),
            }
        }
        for (start, end, edit) in together {
            r.call("SetRange", &[start.into(), end.into()])?;
            name_fonts(&r, edit, changed)?;
        }
        let now = |at: i32| at + shifts[..shifts.partition_point(|s| s.0 <= at)].last().map_or(0, |s| s.1);
        for at in &plan.unknown {
            report.unknown.push(part(&range, now(*at), now(*at) + 1)?);
        }
        for (start, end, name) in hold {
            keep.push((part(&range, now(start), now(start) + end - start)?, name));
        }
    }
    for style in &styles {
        let font = style.obj("Font")?;
        font.put("Name", job.font())?;
        changed.set(true);
        font.put("NameBi", job.font())?;
    }
    for (r, name) in keep {
        let font = r.obj("Font")?;
        if font.text("Name")? != name {
            font.put("Name", name.as_str())?;
        }
    }
    Ok(report)
}

pub fn part(range: &Obj, start: i32, end: i32) -> Result<Obj> {
    let r = range.obj("Duplicate")?;
    r.call("SetRange", &[start.into(), end.into()])?;
    Ok(r)
}

/// Styles in a font that this job replaces, so that new paragraphs come out right. Not on the way to Bijoy: English
/// text in the font of the style would turn into Bangla signs.
fn styles(doc: &Obj, job: &Job) -> Result<Vec<Obj>> {
    if matches!(job, Job::ToBijoy(_) | Job::BanglaFigures(_) | Job::EnglishFigures) {
        return Ok(Vec::new());
    }
    let fits = |s: &Obj| {
        matches!(s.int("Type"), Ok(1 | 2)) && s.int("InUse").is_ok_and(|u| u != 0) && s.obj("Font").and_then(|f| f.text("Name")).is_ok_and(|n| job.starts_from(&n))
    };
    Ok(doc.obj("Styles")?.members().filter(fits).collect())
}

/// Copies size, bold and italic into the other set, where they differ there. False: not all of them,
/// because they are not the same everywhere in the text.
fn copy_looks(font: &Obj, looks: Looks, changed: &Cell<bool>) -> Result<bool> {
    let names = match looks {
        Looks::Keep => return Ok(true),
        Looks::ToBangla => [("Size", "SizeBi"), ("Bold", "BoldBi"), ("Italic", "ItalicBi")],
        Looks::ToEnglish => [("SizeBi", "Size"), ("BoldBi", "Bold"), ("ItalicBi", "Italic")],
    };
    let mut all = true;
    for (from, to) in names {
        let value = font.call(from, &[])?;
        // Sizes such as 10.5 are not whole numbers.
        let number = f64::try_from(&value)?;
        if number == MIXED {
            all = false;
        } else if number != f64::try_from(&font.call(to, &[])?)? {
            font.put(to, value)?;
            changed.set(true);
        }
    }
    Ok(all)
}

/// The text of one change. `r` stands on the place.
fn write(r: &Obj, edit: &Edit, changed: &Cell<bool>) -> Result<()> {
    let Some(text) = &edit.text else { return Ok(()) };
    if !edit.careful || text.is_empty() {
        r.put("Text", text.as_str())?;
        changed.set(true);
        return Ok(());
    }
    // First add, then remove: so a bookmark or comment on the text is never empty, and stays.
    let length = text.encode_utf16().count() as i32;
    r.call("SetRange", &[edit.start.into(), (edit.start + 1).into()])?;
    if edit.ends && edit.end - edit.start == 1 {
        r.call("InsertBefore", &[text.as_str().into()])?;
        changed.set(true);
        r.call("SetRange", &[(edit.start + length).into(), (edit.end + length).into()])?;
        return r.put("Text", "");
    }
    r.call("InsertAfter", &[text.as_str().into()])?;
    changed.set(true);
    if edit.end - edit.start > 1 {
        r.call("SetRange", &[(edit.start + 1 + length).into(), (edit.end + length).into()])?;
        r.put("Text", "")?;
    }
    r.call("SetRange", &[edit.start.into(), (edit.start + 1).into()])?;
    r.put("Text", "")
}

fn name_fonts(r: &Obj, edit: &Edit, changed: &Cell<bool>) -> Result<()> {
    let font = r.obj("Font")?;
    for (set, name) in [("Name", &edit.font), ("NameBi", &edit.bangla)] {
        if let Some(name) = name {
            font.put(set, name.as_str())?;
            changed.set(true);
        }
    }
    Ok(())
}

/// One change by itself. `r` stands on the place.
pub fn apply(r: &Obj, edit: &Edit, changed: &Cell<bool>) -> Result<()> {
    copy_looks(&r.obj("Font")?, edit.looks, changed)?;
    write(r, edit, changed)?;
    let length = edit.text.as_ref().map_or(edit.end - edit.start, |t| t.encode_utf16().count() as i32);
    r.call("SetRange", &[edit.start.into(), (edit.start + length).into()])?;
    name_fonts(r, edit, changed)
}

/// Real Word, hidden. Run with: cargo test -p avrojoy_word live -- --ignored --test-threads=1
#[cfg(test)]
mod live {
    use super::*;
    use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IDispatch};
    use windows::core::w;

    struct Word(Obj);

    impl Word {
        fn start() -> Word {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let app = Obj(CoCreateInstance::<_, IDispatch>(&CLSIDFromProgID(w!("Word.Application")).unwrap(), None, CLSCTX_LOCAL_SERVER).unwrap());
                assert!(app.int("Visible").unwrap() == 0 && app.obj("Documents").unwrap().int("Count").unwrap() == 0, "Word is in use");
                app.put("DisplayAlerts", 0).unwrap();
                Word(app)
            }
        }
        fn open(&self, path: &str) -> Obj {
            self.0.obj("Documents").unwrap().item("Open", &[path.into(), false.into(), true.into(), false.into()]).unwrap()
        }
    }

    impl Drop for Word {
        fn drop(&mut self) {
            for d in self.0.obj("Documents").unwrap().members().collect::<Vec<_>>() {
                let _ = d.put("Saved", true).and_then(|_| d.call("Close", &[0.into()]));
            }
            let _ = self.0.obj("NormalTemplate").and_then(|t| t.put("Saved", true));
            let _ = self.0.call("Quit", &[]);
        }
    }

    #[test]
    #[ignore = "starts Word"]
    fn live_speed() {
        let word = Word::start();
        let doc = word.open(&std::env::var("AVROJOY_DOC").expect("AVROJOY_DOC: a .docx in Bijoy"));
        let range = stories(&doc).unwrap().remove(0);
        let time = std::time::Instant::now();
        let story = read(&range).unwrap();
        println!("read {:?}: {} characters, {} pieces", time.elapsed(), story.chars.len(), story.pieces.len());
        let plan = story.plan(&Job::ToUnicode("Kalpurush".into()));
        println!("plan {:?}: {} changes, {} with text", time.elapsed(), plan.edits.len(), plan.edits.iter().filter(|e| e.text.is_some()).count());
        let r = range.obj("Duplicate").unwrap();
        for quiet in [false, true] {
            word.0.put("ScreenUpdating", !quiet).unwrap();
            let time = std::time::Instant::now();
            for edit in plan.edits.iter().rev().filter(|e| e.text.is_some()).skip(if quiet { 100 } else { 0 }).take(100) {
                r.call("SetRange", &[edit.start.into(), edit.end.into()]).unwrap();
                apply(&r, edit, &Cell::new(false)).unwrap();
            }
            println!("100 changes, quiet {quiet}: {:?}", time.elapsed());
        }
        word.0.put("ScreenUpdating", true).unwrap();
        let time = std::time::Instant::now();
        for _ in 0..200 {
            r.int("Start").unwrap();
        }
        println!("one small question: {:?}", time.elapsed() / 200);
    }

    /// Saves the document after going there, back, and after two times Ctrl+Z. tools/samelook.py compares them.
    #[test]
    #[ignore = "starts Word"]
    fn live_there_and_back() {
        let word = Word::start();
        let doc = word.open(&std::env::var("AVROJOY_DOC").expect("AVROJOY_DOC: a .docx in Bijoy"));
        let out = std::env::var("AVROJOY_OUT").expect("AVROJOY_OUT: a folder for the results");
        let go = |job: Job| {
            let time = std::time::Instant::now();
            let report = one_step(&word.0, &doc, "Avrojoy", |changed| convert(&doc, stories(&doc)?, true, &job, changed)).unwrap();
            println!("{job:?}: {} words, {} places, {} unknown, numbers {}, {:?}", report.words, report.places, report.unknown.len(), report.numbers, time.elapsed());
        };
        let save = |name: &str| drop(doc.call("SaveAs2", &[format!("{out}\\{name}.docx").as_str().into(), 12.into()]).unwrap());
        go(Job::ToUnicode("Kalpurush".into()));
        save("there");
        go(Job::ToBijoy("SutonnyMJ".into()));
        save("back");
        doc.call("Undo", &[2.into()]).unwrap();
        save("undone");
    }
}
