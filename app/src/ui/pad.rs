//! The writing pad: English letters above, Bangla below, for programs that Avrojoy cannot type in.

use super::{arg, bangla, clipboard, dress};
use crate::files::{self, Settings};
use avrojoy_text::phonetic::convert_text;
use eframe::egui::{self, RichText, TextEdit, Ui, vec2};

struct Pad {
    english: String,
    bangla: String,
    settings: Settings,
    /// What the last button did.
    said: &'static str,
}

pub fn open() {
    let settings = files::parse_settings(&files::read("settings.txt"));
    let english = arg("--text").unwrap_or_default();
    let bangla = convert_text(&english, settings.typing.autocorrect);
    super::run("Avrojoy Writing Pad", [560.0, 420.0], Pad { english, bangla, settings, said: "" })
}

impl eframe::App for Pad {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        dress(ui.ctx(), self.settings.theme);
        egui::Panel::bottom("buttons").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| self.buttons(ui));
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let half = (ui.available_height() - 2.0 * 38.0) / 2.0;
            ui.label("Type Bangla in English letters");
            box_of(ui, "above", half, |ui, size| {
                let edit = TextEdit::multiline(&mut self.english).hint_text("ami banglay gan gai").font(egui::FontId::proportional(17.0));
                let edit = ui.add_sized(size, edit);
                if edit.changed() {
                    self.bangla = convert_text(&self.english, self.settings.typing.autocorrect);
                }
                if ui.ctx().memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
            });
            ui.label("Bangla");
            box_of(ui, "below", half, |ui, size| {
                ui.add_sized(size, TextEdit::multiline(&mut self.bangla.as_str()).font(bangla(21.0)));
            });
        });
    }
}

/// Room for one text box that scrolls when the text gets longer.
fn box_of(ui: &mut Ui, id: &str, height: f32, add: impl FnOnce(&mut Ui, egui::Vec2)) {
    egui::ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).auto_shrink(false).show(ui, |ui| {
        let size = vec2(ui.available_width(), height);
        add(ui, size);
    });
}

impl Pad {
    fn buttons(&mut self, ui: &mut Ui) {
        if ui.button("Copy Bangla").clicked() {
            ui.ctx().copy_text(self.bangla.clone());
            self.said = "Copied.";
        }
        if ui.button("Clear").clicked() {
            self.english.clear();
            self.bangla.clear();
            self.said = "";
        }
        if ui.button("Convert clipboard").on_hover_text("Turns copied English letters into Bangla, ready to paste").clicked() {
            self.said = match clipboard::get().filter(|t| !t.trim().is_empty()) {
                None => "There is no copied text.",
                Some(text) if clipboard::set(&convert_text(&text, self.settings.typing.autocorrect)) => "Ready to paste.",
                Some(_) => "Another program uses the clipboard. Try again.",
            };
        }
        ui.label(self.said);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let words = self.bangla.split_whitespace().count();
            let letters = self.bangla.chars().filter(|c| !c.is_whitespace()).count();
            ui.label(RichText::new(format!("{words} words, {letters} letters")).small().weak());
        });
    }
}
