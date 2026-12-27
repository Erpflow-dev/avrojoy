//! The list of fonts to add, for Setup and Settings.

use super::arg;
use crate::fonts;
use crate::pack::{Family, Pack};
use avrojoy_text::codes::Kind;
use eframe::egui::{self, Color32, ColorImage, RichText, TextureHandle, TextureOptions, Ui, vec2};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, PartialEq, Debug)]
pub enum Job {
    Idle,
    Working { done: usize, all: usize },
    /// What went wrong, by font.
    Done(Vec<String>),
}

/// How a row's font looks. Drawn when the row is first on screen.
enum Sample {
    Waiting,
    Drawn(TextureHandle),
    Failed,
}

pub struct Picker {
    pack: Arc<Pack>,
    ticks: Vec<bool>,
    /// Windows has this font already, from us or from elsewhere.
    have: Vec<bool>,
    samples: Vec<Sample>,
    search: String,
    job: Arc<Mutex<Job>>,
}

const ROW: f32 = 40.0;
const NAME: f32 = 190.0;
const SAMPLE: egui::Vec2 = vec2(270.0, ROW - 4.0);

impl Picker {
    pub fn new(pack: Pack) -> Picker {
        let mut picker = Picker {
            ticks: vec![false; pack.families.len()],
            have: Vec::new(),
            samples: pack.families.iter().map(|_| Sample::Waiting).collect(),
            search: arg("--search").unwrap_or_default(),
            job: Arc::new(Mutex::new(Job::Idle)),
            pack: Arc::new(pack),
        };
        picker.look();
        picker
    }

    /// Looks again which fonts Windows has.
    pub fn look(&mut self) {
        self.have = self.pack.families.iter().map(|f| fonts::have(&f.name)).collect();
    }

    pub fn pack(&self) -> &Pack {
        &self.pack
    }

    /// Ticks these fonts and no others. Those that Windows has are left out.
    pub fn tick(&mut self, families: &[&str]) {
        self.ticks = self.pack.families.iter().map(|f| families.contains(&f.name.as_str())).collect();
    }

    fn chosen_rows(&self) -> Vec<usize> {
        (0..self.ticks.len()).filter(|&i| self.ticks[i] && !self.have[i]).collect()
    }

    pub fn chosen(&self) -> Vec<&Family> {
        self.chosen_rows().into_iter().map(|i| &self.pack.families[i]).collect()
    }

    /// The families of a kind whose names fit the search, by name.
    fn shown(&self, kind: Kind) -> Vec<usize> {
        let wanted = self.search.trim().to_lowercase();
        let name = |i: usize| self.pack.families[i].name.to_lowercase();
        let mut rows: Vec<usize> = (0..self.ticks.len()).filter(|&i| self.pack.families[i].kind == kind && name(i).contains(&wanted)).collect();
        rows.sort_by_key(|&i| name(i));
        rows
    }

    /// The fonts in the list that can be ticked.
    fn listed(&self) -> Vec<usize> {
        [Kind::Unicode, Kind::Bijoy].into_iter().flat_map(|kind| self.shown(kind)).filter(|&i| !self.have[i]).collect()
    }

    fn tick_listed(&mut self, on: bool) {
        for i in self.listed() {
            self.ticks[i] = on;
        }
    }

    /// Adds the chosen fonts on a helper thread, so that the window stays alive.
    pub fn start(&mut self) {
        let (rows, pack, job) = (self.chosen_rows(), self.pack.clone(), self.job.clone());
        let all = rows.len();
        *job.lock().unwrap() = Job::Working { done: 0, all };
        std::thread::spawn(move || {
            let families: Vec<&Family> = rows.iter().map(|&i| &pack.families[i]).collect();
            let problems = fonts::add_all(&pack, &families, |done| *job.lock().unwrap() = Job::Working { done, all });
            *job.lock().unwrap() = Job::Done(problems);
        });
    }

    pub fn state(&self) -> Job {
        self.job.lock().unwrap().clone()
    }

    /// The search box and the list. Fills the room it gets. True when the person changed a tick.
    pub fn ui(&mut self, ui: &mut Ui) -> bool {
        let before = self.ticks.clone();
        ui.horizontal(|ui| {
            let label = ui.label("Search");
            let text_box = ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(NAME)).labelled_by(label.id);
            super::ring(ui, &text_box);
            let listed = self.listed();
            let ticked = listed.iter().filter(|&&i| self.ticks[i]).count();
            let mut all = ticked == listed.len();
            let some = ticked > 0 && !all;
            if !listed.is_empty() && ui.add(egui::Checkbox::new(&mut all, "Select all").indeterminate(some)).changed() {
                self.tick_listed(all);
            }
        });
        // None is a heading.
        let mut rows = Vec::new();
        for (kind, title) in [(Kind::Unicode, "Unicode fonts"), (Kind::Bijoy, "Bijoy fonts")] {
            let shown = self.shown(kind);
            if !shown.is_empty() {
                rows.push((title, None));
                rows.extend(shown.into_iter().map(|i| ("", Some(i))));
            }
        }
        if rows.is_empty() {
            ui.label("No font with this name.");
        }
        let mut to_draw = 2; // for each picture of the window, so that scrolling stays smooth
        egui::ScrollArea::vertical().id_salt("fonts").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            for (title, row) in &rows[range] {
                let middle = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(vec2(ui.available_width(), ROW), middle, |ui| {
                    ui.set_min_height(ROW);
                    match *row {
                        None => drop(ui.label(RichText::new(*title).size(17.0))),
                        Some(i) => self.row(ui, i, &mut to_draw),
                    }
                });
            }
        });
        self.ticks != before
    }

    fn row(&mut self, ui: &mut Ui, i: usize, to_draw: &mut u32) {
        let name = self.pack.families[i].name.clone();
        ui.allocate_ui_with_layout(vec2(NAME, ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(NAME);
            if self.have[i] {
                ui.add_space(22.0); // under the other names
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(name);
                    ui.label(RichText::new("Installed").small().weak());
                });
            } else {
                ui.checkbox(&mut self.ticks[i], name);
            }
        });
        if matches!(self.samples[i], Sample::Waiting) {
            if *to_draw == 0 {
                ui.ctx().request_repaint();
            } else {
                *to_draw -= 1;
                self.samples[i] = self.draw(ui.ctx(), i).map_or(Sample::Failed, Sample::Drawn);
            }
        }
        let (at, _) = ui.allocate_exact_size(SAMPLE, egui::Sense::hover());
        if let Sample::Drawn(picture) = &self.samples[i] {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(picture.id(), at, whole, ui.visuals().text_color());
        }
    }

    /// White on nothing, so that it takes the colour of the text.
    fn draw(&self, ctx: &egui::Context, i: usize) -> Option<TextureHandle> {
        let family = &self.pack.families[i];
        let scale = ctx.pixels_per_point();
        let size = SAMPLE * scale;
        let (width, height) = (size.x.round() as i32, size.y.round() as i32);
        let font = self.pack.load(family.faces.first()?).ok()?;
        let ink = fonts::sample(&font, &family.name, family.kind, (width, height), (20.0 * scale) as i32)?;
        let picture = ColorImage::new([width as usize, height as usize], ink.into_iter().map(Color32::from_white_alpha).collect());
        Some(ctx.load_texture(&family.name, picture, TextureOptions::LINEAR))
    }

    /// Which fonts are chosen, and their size.
    pub fn sum(&self) -> String {
        let chosen = self.chosen();
        let bytes: f64 = chosen.iter().flat_map(|f| &f.faces).map(|f| f.size as f64).sum();
        let names: Vec<&str> = chosen.iter().map(|f| f.name.as_str()).collect();
        let what = match names.len() {
            0 => return "No fonts chosen".to_string(),
            1..=3 => names.join(", "),
            n => format!("{n} fonts"),
        };
        format!("{what} ({:.1} MB)", bytes / 1e6)
    }

    /// The bar while fonts are being added, or what went wrong. False when there is nothing to tell.
    pub fn progress(&mut self, ui: &mut Ui) -> bool {
        match self.state() {
            Job::Idle => return false,
            Job::Working { done, all } => {
                ui.add(egui::ProgressBar::new(done as f32 / all.max(1) as f32).text(format!("Adding font {} of {all}", (done + 1).min(all))));
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
            Job::Done(problems) if problems.is_empty() => drop(ui.label("The fonts are ready. A program that was open may need a restart to show them.")),
            Job::Done(problems) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("Not added. {}", problems.join("; ")));
            }
        }
        true
    }
}

/// Ticked at first.
pub fn usual(pack: &Pack, bijoy: bool) -> Vec<&'static str> {
    let has = |name: &&str| pack.families.iter().any(|f| f.name == *name);
    let unicode = ["SutonnyOMJ", "Kalpurush"].into_iter().find(has);
    unicode.into_iter().chain(Some("SutonnyMJ").filter(|name| bijoy && has(name))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::tests::pack;

    fn names(p: &Picker) -> Vec<&str> {
        p.chosen().iter().map(|f| f.name.as_str()).collect()
    }

    fn shown(p: &Picker) -> Vec<&str> {
        [Kind::Unicode, Kind::Bijoy].iter().flat_map(|k| p.shown(*k)).map(|i| p.pack.families[i].name.as_str()).collect()
    }

    /// Names that no PC has.
    const ALL: [(&str, &str); 5] = [("unicode", "Test Nikosh"), ("bijoy", "TestSutonnyMJ"), ("unicode", "test apona"), ("unicode", "Test NikoshBAN"), ("bijoy", "TestAtraiMJ")];

    #[test]
    fn two_groups_by_name() {
        let p = Picker::new(pack(&ALL));
        assert_eq!(shown(&p), ["test apona", "Test Nikosh", "Test NikoshBAN", "TestAtraiMJ", "TestSutonnyMJ"]);
    }

    #[test]
    fn search_keeps_the_ticks() {
        let mut p = Picker::new(pack(&ALL));
        p.tick(&["TestSutonnyMJ", "not in the pack"]);
        p.search = " nik".into();
        assert_eq!(shown(&p), ["Test Nikosh", "Test NikoshBAN"]);
        assert_eq!(names(&p), ["TestSutonnyMJ"]);
        p.search = "SUTO".into();
        assert_eq!(shown(&p), ["TestSutonnyMJ"]);
        p.tick(&[]);
        assert!(names(&p).is_empty());
    }

    #[test]
    fn the_sum_names_a_few_fonts() {
        let mut p = Picker::new(pack(&ALL));
        assert_eq!(p.sum(), "No fonts chosen");
        p.tick(&["Test Nikosh", "TestAtraiMJ"]);
        assert_eq!(p.sum(), "Test Nikosh, TestAtraiMJ (0.0 MB)");
        p.tick(&ALL.map(|(_, name)| name));
        assert_eq!(p.sum(), "5 fonts (0.0 MB)");
    }

    #[test]
    fn installed_fonts_cannot_be_ticked() {
        let mut p = Picker::new(pack(&[("unicode", "Segoe UI"), ("unicode", "Test Nikosh")]));
        p.tick(&["Segoe UI", "Test Nikosh"]);
        assert_eq!(names(&p), ["Test Nikosh"]);
    }

    #[test]
    fn select_all_takes_what_the_list_shows() {
        let all = [&[("unicode", "Segoe UI")][..], &ALL].concat(); // the first one is in every Windows
        let mut p = Picker::new(pack(&all));
        p.tick_listed(true);
        assert_eq!(names(&p).len(), 5);
        assert_eq!(p.listed().len(), 5);
        p.search = "nik".into();
        p.tick_listed(false);
        assert_eq!(names(&p), ["TestSutonnyMJ", "test apona", "TestAtraiMJ"]);
        p.search.clear();
        p.tick_listed(false);
        assert!(names(&p).is_empty());
    }

    #[test]
    fn a_click_on_select_all() {
        let mut p = Picker::new(pack(&ALL));
        let ctx = egui::Context::default();
        let mut frame = |events: Vec<egui::Event>| {
            let mut changed = false;
            let mut out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| changed = p.ui(ui));
            out.textures_delta.clear(); // nothing is drawn here
            let at = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Select all" => Some(t.pos + vec2(4.0, 4.0)),
                _ => None,
            });
            (changed, at.unwrap(), p.chosen().len())
        };
        let (_, pos, _) = frame(vec![]);
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut click = || [vec![egui::Event::PointerMoved(pos), button(true)], vec![button(false)]].map(&mut frame)[1];
        assert_eq!(click(), (true, pos, 5));
        assert_eq!(click(), (true, pos, 0));
    }

    #[test]
    fn usual_fonts() {
        let full = pack(&[("unicode", "Kalpurush"), ("unicode", "SutonnyOMJ"), ("bijoy", "SutonnyMJ")]);
        assert_eq!(usual(&full, true), ["SutonnyOMJ", "SutonnyMJ"]);
        assert_eq!(usual(&full, false), ["SutonnyOMJ"]);
        let free = pack(&[("unicode", "Kalpurush"), ("unicode", "Mukti")]);
        assert_eq!(usual(&free, true), ["Kalpurush"]);
        assert!(usual(&pack(&[("unicode", "Mukti")]), true).is_empty());
    }

    #[test]
    fn a_bad_font_does_not_stop_the_others() {
        // Neither can be added: the files are no fonts. Both are named, and the ticks stay for another try.
        let mut p = Picker::new(pack(&ALL));
        p.tick(&["Test Nikosh", "TestAtraiMJ"]);
        p.start();
        while matches!(p.state(), Job::Working { .. }) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let Job::Done(problems) = p.state() else { panic!("not done") };
        assert_eq!(problems.iter().map(|p| p.split(':').next().unwrap()).collect::<Vec<_>>(), ["Test Nikosh", "TestAtraiMJ"]);
        assert_eq!(names(&p).len(), 2);
    }
}
