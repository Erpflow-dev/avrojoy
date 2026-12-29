//! The Settings window. Every change is saved at once.

use super::picker::{Job, Picker};
use super::{arg, bangla, dress};
use crate::files::{self, Settings, Theme, shortcut_text};
use crate::install::{self, start_with_windows, starts_with_windows};
use crate::pack::Pack;
use crate::update::{self, Newer};
use crate::win;
use avrojoy_text::bijoy::{self, Shortcut};
use avrojoy_text::layout::{self, KEY_ROWS, key_code};
use avrojoy_text::typing::Config;
use eframe::egui::{self, Button, RichText, Ui, ViewportCommand, vec2};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

const PAGES: [&str; 6] = ["Keyboards", "Typing", "Fonts", "Layouts", "Microsoft Word", "Update, uninstall"];

enum Update {
    Idle,
    /// A helper thread sends what comes next. `of`: how long the file is, 0 while it only asks.
    Working { next: Receiver<Update>, done: Arc<AtomicU64>, of: u64 },
    Newest,
    Found(Newer),
    /// The new Setup file is on this PC.
    Here(PathBuf),
    Failed(String),
}

struct Window {
    page: usize,
    now: Settings,
    saved: Settings,
    start: bool,
    /// Is this the copy that Setup installed?
    installed: bool,
    /// The buttons in Word. None: no Word on this PC, or this copy is not installed.
    word: Option<bool>,
    update: Update,
    error: Option<String>,
    /// 0-4 = Avro's fixed layouts, then Bijoy.
    layout: usize,
    bijoy: Option<bijoy::Layout>,
    /// Opened with the Fonts page. Err: the file with the fonts cannot be read.
    fonts: Option<Result<Picker, ()>>,
    adding: bool,
}

pub fn open() {
    update::clean();
    let saved = files::parse_settings(&files::read("settings.txt"));
    let number = |name: &str| arg(name).and_then(|v| v.parse().ok()).unwrap_or(0);
    super::run(
        "Avrojoy Settings",
        [660.0, 480.0],
        Window {
            page: number("--page"),
            now: saved.clone(),
            saved,
            start: starts_with_windows(HKEY_CURRENT_USER, &own_path()),
            installed: is_installed(),
            word: word_buttons(),
            update: Update::Idle,
            error: None,
            layout: number("--layout"),
            bijoy: bijoy::builtin_layouts().pop(), // the last one is Unicode
            fonts: None,
            adding: false,
        },
    )
}

fn own_path() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

fn is_installed() -> bool {
    own_path().parent() == Some(&install::places().app)
}

fn word_buttons() -> Option<bool> {
    (is_installed() && install::word_is_here()).then(|| install::found(&install::places()).1.word)
}

/// Why this shortcut cannot be used.
pub fn problem(t: &Config, i: usize) -> Option<&'static str> {
    if files::taken(t, i) {
        return Some("Another keyboard already uses this shortcut");
    }
    // The same rule as when the file is read.
    files::parse_shortcut(&shortcut_text(&t.shortcuts[i])).is_none().then_some("Add Ctrl or Alt, or this key can no longer be typed")
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Closing now could leave a font with only some of its styles.
        if matches!(&self.fonts, Some(Ok(picker)) if matches!(picker.state(), Job::Working { .. })) {
            super::stay_open(ctx);
        }
        self.next_step(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        dress(ui.ctx(), self.now.theme);
        egui::Panel::left("pages").resizable(false).exact_size(150.0).show(ui, |ui| {
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                for (i, name) in PAGES.iter().enumerate() {
                    if ui.add(Button::selectable(self.page == i, *name).min_size(vec2(0.0, 34.0))).clicked() {
                        self.page = i;
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(6.0);
            if let Some(e) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, format!("Could not save: {e}"));
            }
            if self.page == 2 {
                return self.fonts(ui); // its list scrolls by itself
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                0 => self.keyboards(ui),
                1 => self.typing(ui),
                3 => self.layouts(ui),
                4 => self.word(ui),
                _ => self.program(ui),
            });
        });
        self.save();
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.heading(text);
    ui.add_space(6.0);
}

pub fn tick(ui: &mut Ui, on: &mut bool, text: &str, more: &str) -> bool {
    let changed = ui.checkbox(on, text).changed();
    if !more.is_empty() {
        ui.add_space(-8.0);
        egui::Frame::new().inner_margin(egui::Margin { left: 24, ..Default::default() }).show(ui, |ui| ui.label(RichText::new(more).small().weak()));
    }
    changed
}

pub fn part(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).size(17.0));
}

impl Window {
    fn keyboards(&mut self, ui: &mut Ui) {
        title(ui, "Keyboards");
        let t = &mut self.now.typing;
        let bijoy = Config::default().bijoy; // false in a copy without the Bijoy layouts
        if bijoy {
            // One must stay.
            ui.add_enabled_ui(t.bijoy, |ui| tick(ui, &mut t.avro, "Avro", "Type English letters and get Bangla, or use a fixed layout such as Probhat."));
            ui.add_enabled_ui(t.avro, |ui| tick(ui, &mut t.bijoy, "Bijoy", "Classic for SutonnyMJ and other Bijoy fonts, Unicode for all others."));
        } else {
            let why = "This copy has no Bijoy: its layout belongs to its owner.";
            ui.label(RichText::new(why).small().weak());
        }
        part(ui, "Shortcuts");
        ui.label(RichText::new("Press once for Bangla, and again for English.").small().weak());
        for (i, name) in ["Avro", "Bijoy Classic", "Bijoy Unicode"].into_iter().enumerate().take(if bijoy { 3 } else { 1 }) {
            let on = if i == 0 { t.avro } else { t.bijoy };
            ui.add_enabled_ui(on, |ui| {
                ui.horizontal(|ui| {
                    let middle = egui::Layout::left_to_right(egui::Align::Center);
                    ui.allocate_ui_with_layout(vec2(110.0, 28.0), middle, |ui| {
                        ui.set_min_width(110.0);
                        ui.label(name);
                    });
                    let s = &mut t.shortcuts[i];
                    ui.checkbox(&mut s.ctrl, "Ctrl");
                    ui.checkbox(&mut s.alt, "Alt");
                    ui.checkbox(&mut s.shift, "Shift");
                    let key = |vk| shortcut_text(&Shortcut { vk, ..Default::default() });
                    egui::ComboBox::from_id_salt(("key", i)).width(64.0).selected_text(key(s.vk)).show_ui(ui, |ui| {
                        for vk in (0x41..=0x5A).chain(0x30..=0x39).chain(0x70..=0x7B) {
                            ui.selectable_value(&mut s.vk, vk, key(vk));
                        }
                    });
                });
            });
            if let Some(p) = problem(t, i) {
                ui.colored_label(ui.visuals().error_fg_color, format!("Not saved. {p}."));
            }
        }
    }

    fn typing(&mut self, ui: &mut Ui) {
        title(ui, "Typing");
        let t = &mut self.now.typing;
        ui.add_enabled_ui(t.avro, |ui| {
            tick(ui, &mut t.suggest, "Suggest words", "In Avro Phonetic. Choose with the Up and Down keys.");
            tick(ui, &mut t.autocorrect, "Correct common mistakes", "In Avro Phonetic.");
            tick(ui, &mut t.numpad_english, "Number pad types 123", "In Avro, the number keys at the side type 123, not ১২৩.");
        });
        tick(ui, &mut t.per_window, "Remember the language for each window", "");
        if tick(ui, &mut self.start, "Start with Windows", "") {
            self.error = start_with_windows(HKEY_CURRENT_USER, &own_path(), self.start).err().map(|e| e.to_string());
            self.start = starts_with_windows(HKEY_CURRENT_USER, &own_path());
        }
        part(ui, "Colours");
        for (theme, name) in [(Theme::Auto, "Same as Windows"), (Theme::Light, "Light"), (Theme::Dark, "Dark")] {
            ui.radio_value(&mut self.now.theme, theme, name);
        }
    }

    fn fonts(&mut self, ui: &mut Ui) {
        title(ui, "Fonts");
        let file = own_path().with_file_name("fonts.pack");
        let picker = match self.fonts.get_or_insert_with(|| Pack::open(&file, 0).map(Picker::new).map_err(drop)) {
            Ok(picker) => picker,
            Err(()) => return drop(ui.label("The font file is missing or damaged. Run Avrojoy Setup again.")),
        };
        let working = matches!(picker.state(), Job::Working { .. });
        if self.adding && !working {
            picker.look();
            self.adding = false;
        }
        egui::Panel::bottom("add fonts").frame(egui::Frame::new()).show_separator_line(false).show(ui, |ui| {
            ui.add_space(8.0);
            picker.progress(ui);
            ui.horizontal(|ui| {
                if ui.add_enabled(!working && !picker.chosen().is_empty(), Button::new("Add fonts")).clicked() {
                    picker.start();
                    self.adding = true;
                }
                ui.label(RichText::new(picker.sum()).small().weak());
            });
        });
        ui.add_enabled_ui(!working, |ui| picker.ui(ui));
    }

    fn layouts(&mut self, ui: &mut Ui) {
        title(ui, "Layouts");
        let avro = layout::all();
        let mut names: Vec<&str> = avro.iter().map(|l| l.name.as_str()).collect();
        if self.bijoy.is_some() {
            names.push("Bijoy");
        }
        self.layout = self.layout.min(names.len() - 1);
        egui::ComboBox::from_id_salt("layout").width(200.0).selected_text(names[self.layout]).show_ui(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(&mut self.layout, i, *name);
            }
        });
        ui.label(RichText::new("The upper letter needs Shift.").small().weak());
        let letter = |vk: u32, shift: bool| match (avro.get(self.layout), &self.bijoy) {
            (Some(l), _) => l.text(vk, shift, false).unwrap_or_default(),
            (None, Some(b)) => b.keys.get(&vk).map_or("", |k| k.out[shift as usize].as_str()),
            _ => "",
        };
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        for row in KEY_ROWS {
            ui.horizontal(|ui| {
                for c in row.chars() {
                    key_picture(ui, c, letter(key_code(c), false), letter(key_code(c), true));
                }
            });
        }
        if self.layout == avro.len() {
            ui.add_space(8.0);
            let note = "Classic uses the same keys for letters. Its number keys stay as they are and look Bangla in a Bijoy font.";
            ui.label(RichText::new(note).small().weak());
        }
    }

    fn word(&mut self, ui: &mut Ui) {
        title(ui, "Microsoft Word");
        let Some(word) = &mut self.word else {
            ui.label(if self.installed { "Microsoft Word is not on this PC." } else { "Install Avrojoy with its Setup file first." });
            return;
        };
        let more = "A tab that turns Bijoy writing into Unicode and back, and finds missing fonts. If Word is open, close it and start it again to see the change.";
        if tick(ui, word, "Buttons in Microsoft Word", more) {
            self.error = install::word_buttons(&install::places(), *word).err();
            self.word = word_buttons();
        }
    }

    fn program(&mut self, ui: &mut Ui) {
        title(ui, "Update, uninstall");
        ui.label(format!("This is Avrojoy {}.", install::VERSION));
        part(ui, "Update");
        let mut start = None;
        match &self.update {
            Update::Working { done, of, .. } if *of > 0 => {
                let (done, mb) = (done.load(Ordering::Relaxed), |bytes: u64| bytes as f64 / 1e6);
                ui.add(egui::ProgressBar::new(done as f32 / *of as f32).text(format!("{:.1} of {:.1} MB", mb(done), mb(*of))));
            }
            Update::Working { .. } | Update::Here(_) => drop(ui.spinner()),
            Update::Found(new) if Config::default().bijoy => {
                // The one on GitHub would take the Bijoy keyboard away.
                ui.label(format!("Avrojoy {} is on GitHub, but without the Bijoy keyboard. To keep Bijoy, run a new Setup file that has it.", new.version));
            }
            Update::Found(new) => {
                ui.label(format!("Avrojoy {} is available. Your settings and fonts stay.", new.version));
                if ui.button("Update now").clicked() {
                    start = Some(new.clone());
                }
            }
            now => {
                if ui.button("Check for updates").clicked() {
                    self.update = helper(0, |_| match update::look(install::VERSION) {
                        Ok(None) => Update::Newest,
                        Ok(Some(new)) => Update::Found(new),
                        Err(e) => Update::Failed(e),
                    });
                } else if let Update::Newest = now {
                    ui.label("You have the newest version.");
                } else if let Update::Failed(e) = now {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
            }
        }
        if let Some(new) = start {
            self.update = helper(new.size, move |done| update::fetch(&new, done).map_or_else(Update::Failed, Update::Here));
        }
        ui.label(RichText::new("Avrojoy uses the internet only for this, and only when you press the button.").small().weak());
        if self.installed {
            part(ui, "Uninstall");
            if ui.button("Uninstall Avrojoy").clicked() {
                // It asks first, and closes this window.
                self.error = Command::new(own_path()).arg("--uninstall").spawn().err().map(|e| e.to_string());
            }
            ui.label(RichText::new("You are asked first. Your settings are kept.").small().weak());
        }
    }

    /// After asking or getting the file. Also while the window is minimised.
    fn next_step(&mut self, ctx: &egui::Context) {
        let Update::Working { next, .. } = &self.update else { return };
        ctx.request_repaint_after(Duration::from_millis(100));
        let Ok(next) = next.try_recv() else { return };
        self.update = match next {
            Update::Here(file) => match Command::new(&file).spawn() {
                Ok(_) => {
                    ctx.send_viewport_cmd(ViewportCommand::Close); // Setup goes on
                    Update::Here(file)
                }
                Err(e) => Update::Failed(format!("The new Setup file does not start: {e}")),
            },
            next => next,
        };
    }

    /// Writes a change at once and tells the bar. A shortcut with a problem waits.
    fn save(&mut self) {
        let mut new = self.now.clone();
        if (0..3).any(|i| problem(&new.typing, i).is_some()) {
            new.typing.shortcuts = self.saved.typing.shortcuts;
        }
        if new == self.saved {
            return;
        }
        match files::write("settings.txt", &files::format_settings(&new)) {
            Ok(()) => {
                (self.saved, self.error) = (new, None);
                unsafe { PostMessageW(win::find_bar(), win::RELOAD, 0, 0) };
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

fn helper(of: u64, work: impl FnOnce(&AtomicU64) -> Update + Send + 'static) -> Update {
    let ((send, next), done) = (channel(), Arc::new(AtomicU64::new(0)));
    let count = done.clone();
    std::thread::spawn(move || drop(send.send(work(&count))));
    Update::Working { next, done, of }
}

fn key_picture(ui: &mut Ui, label: char, normal: &str, shift: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(33.0, 58.0), egui::Sense::hover());
    let v = ui.visuals();
    ui.painter().rect_stroke(r, 4.0, v.widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
    let write = |y: f32, text: &str, size: f32, colour| {
        if matches!(text, "\u{9b3}" | "\u{9e5}") {
            return; // Bijoy types these, but Unicode has no letter there
        }
        // A sign alone needs a circle to sit on.
        let sign = text.starts_with(|c| matches!(c, '\u{981}'..='\u{983}' | '\u{9bc}' | '\u{9be}'..='\u{9cd}' | '\u{9d7}'));
        let text = if sign { format!("\u{25cc}{text}") } else { text.to_string() };
        ui.painter().text(egui::pos2(r.center().x, r.top() + y), egui::Align2::CENTER_CENTER, text, bangla(size), colour);
    };
    write(13.0, shift, 14.0, v.text_color());
    write(32.0, normal, 17.0, v.text_color());
    write(49.0, &label.to_string(), 10.5, v.weak_text_color());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::parse_shortcut;
    use avrojoy_text::typing::Config;

    fn window() -> Window {
        let saved = Settings::default();
        Window {
            page: 0,
            now: saved.clone(),
            saved,
            start: false,
            installed: true,
            word: Some(false),
            update: Update::Idle,
            error: None,
            layout: 0,
            bijoy: None,
            fonts: None,
            adding: false,
        }
    }

    /// Everything that is written on a page.
    fn written(page: impl FnOnce(&mut Ui)) -> String {
        let mut page = Some(page);
        let mut out = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            if let Some(page) = page.take() {
                page(ui)
            }
        });
        out.textures_delta.clear(); // nothing is drawn here
        let texts = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text()) } else { None });
        texts.collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn word_buttons_have_their_page() {
        let mut w = window();
        assert!(written(|ui| w.word(ui)).contains("Buttons in Microsoft Word"));
        w.word = None;
        assert!(written(|ui| w.word(ui)).contains("Microsoft Word is not on this PC"));
        w.installed = false;
        assert!(written(|ui| w.word(ui)).contains("Setup"));
    }

    #[test]
    fn update_and_uninstall_have_their_page() {
        let mut w = window();
        let text = written(|ui| w.program(ui));
        assert!(text.contains("Check for updates") && text.contains("Uninstall Avrojoy") && text.contains(install::VERSION), "{text}");
        w.installed = false;
        assert!(!written(|ui| w.program(ui)).contains("Uninstall Avrojoy"), "it would remove another copy");
    }

    #[test]
    fn a_copy_with_bijoy_stays() {
        let mut w = window();
        w.update = Update::Found(Newer::test("9.8.7"));
        let text = written(|ui| w.program(ui));
        assert!(text.contains("9.8.7"), "{text}");
        assert_eq!(text.contains("Update now"), !Config::default().bijoy, "GitHub has no copy with Bijoy: {text}");
    }

    #[test]
    fn a_copy_without_bijoy_says_so() {
        let text = written(|ui| window().keyboards(ui));
        assert_eq!(text.contains("no Bijoy"), !Config::default().bijoy, "{text}");
        assert_eq!(text.contains("Bijoy Unicode"), Config::default().bijoy, "{text}");
    }

    #[test]
    fn shortcut_problems() {
        let good = Config::default().shortcuts;
        let problem = |shortcuts: &[Shortcut; 3], i| problem(&Config { bijoy: true, shortcuts: *shortcuts, ..Config::default() }, i);
        assert_eq!([0, 1, 2].map(|i| problem(&good, i)), [None; 3]);

        let twice = [good[1], good[1], good[2]];
        let used = Some("Another keyboard already uses this shortcut");
        assert_eq!([0, 1, 2].map(|i| problem(&twice, i)), [used, used, None]);
        let avro_only = Config { bijoy: false, shortcuts: twice, ..Config::default() };
        assert_eq!([0, 1, 2].map(|i| super::problem(&avro_only, i)), [None; 3], "nobody can see the other shortcut");

        for (ctrl, shift) in [(false, false), (false, true)] {
            let bare = [good[0], Shortcut { ctrl, shift, alt: false, vk: 'B' as u32 }, good[2]];
            assert_eq!(problem(&bare, 1), Some("Add Ctrl or Alt, or this key can no longer be typed"));
        }
        assert_eq!(problem(&[parse_shortcut("F12").unwrap(), good[1], good[2]], 0), None);
    }
}
