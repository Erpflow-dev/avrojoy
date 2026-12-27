//! The Settings window: Keyboards, Typing, Fonts, Layouts. Every change is saved at once.

use super::picker::{Job, Picker};
use super::{arg, bangla, dress};
use crate::files::{self, Settings, Theme, shortcut_text};
use crate::pack::Pack;
use crate::win;
use avrojoy_text::bijoy::{self, Shortcut};
use avrojoy_text::layout::{self, KEY_ROWS, key_code};
use avrojoy_text::typing::Config;
use eframe::egui::{self, Button, RichText, Ui, vec2};
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

const PAGES: [&str; 4] = ["Keyboards", "Typing", "Fonts", "Layouts"];

struct Window {
    page: usize,
    now: Settings,
    saved: Settings,
    start: bool,
    error: Option<String>,
    /// 0-4 = Avro's fixed layouts, then Bijoy.
    layout: usize,
    bijoy: Option<bijoy::Layout>,
    /// Opened with the Fonts page. Err: the file with the fonts cannot be read.
    fonts: Option<Result<Picker, ()>>,
    adding: bool,
}

pub fn open() {
    let saved = files::parse_settings(&files::read("settings.txt"));
    let number = |name: &str| arg(name).and_then(|v| v.parse().ok()).unwrap_or(0);
    super::run(
        "Avrojoy Settings",
        [660.0, 480.0],
        Window {
            page: number("--page"),
            now: saved.clone(),
            saved,
            start: starts_with_windows(),
            error: None,
            layout: number("--layout"),
            bijoy: bijoy::builtin_layouts().pop(), // the last one is Unicode
            fonts: None,
            adding: false,
        },
    )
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
                _ => self.layouts(ui),
            });
        });
        self.save();
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.heading(text);
    ui.add_space(6.0);
}

fn tick(ui: &mut Ui, on: &mut bool, text: &str, more: &str) -> bool {
    let changed = ui.checkbox(on, text).changed();
    if !more.is_empty() {
        ui.add_space(-8.0);
        egui::Frame::new().inner_margin(egui::Margin { left: 24, ..Default::default() }).show(ui, |ui| ui.label(RichText::new(more).small().weak()));
    }
    changed
}

fn part(ui: &mut Ui, text: &str) {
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
        });
        tick(ui, &mut t.per_window, "Remember the language for each window", "");
        if tick(ui, &mut self.start, "Start with Windows", "") {
            self.error = start_with_windows(self.start).err();
            self.start = starts_with_windows();
        }
        part(ui, "Colours");
        for (theme, name) in [(Theme::Auto, "Same as Windows"), (Theme::Light, "Light"), (Theme::Dark, "Dark")] {
            ui.radio_value(&mut self.now.theme, theme, name);
        }
    }

    fn fonts(&mut self, ui: &mut Ui) {
        title(ui, "Fonts");
        let file = std::env::current_exe().unwrap_or_default().with_file_name("fonts.pack");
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

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// This program in quotes, as Windows wants it. None if it cannot tell where it is.
fn own_path() -> Option<String> {
    Some(format!("\"{}\"", std::env::current_exe().ok()?.display()))
}

fn starts_with_windows() -> bool {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let (key, name) = (win::wide(RUN), win::wide("Avrojoy"));
    let found = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut size)
    };
    let end = text.iter().position(|&c| c == 0).unwrap_or(0);
    found == 0 && own_path().is_some_and(|own| own.eq_ignore_ascii_case(&String::from_utf16_lossy(&text[..end])))
}

fn start_with_windows(on: bool) -> Result<(), String> {
    let (key, name) = (win::wide(RUN), win::wide("Avrojoy"));
    let error = unsafe {
        if on {
            let own = win::wide(&own_path().ok_or("the program's own place is unknown")?);
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, own.as_ptr().cast(), own.len() as u32 * 2)
        } else {
            match RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) {
                ERROR_FILE_NOT_FOUND => 0,
                e => e,
            }
        }
    };
    if error == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(error as i32).to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::parse_shortcut;
    use avrojoy_text::typing::Config;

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
