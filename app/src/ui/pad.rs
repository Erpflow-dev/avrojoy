//! The writing pad: English letters above, Bangla below, for programs that Avrojoy cannot type in.

use super::{arg, bangla, clipboard, dress, ring};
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

pub const TITLE: &str = "Avrojoy Writing Pad";

pub fn open() {
    let settings = files::parse_settings(&files::read("settings.txt"));
    let english = arg("--text").unwrap_or_default();
    let bangla = convert_text(&english, settings.typing.autocorrect);
    super::run(TITLE, [560.0, 420.0], Pad { english, bangla, settings, said: "" })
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
            let half = (ui.available_height() - 2.0 * 42.0) / 2.0;
            ui.label("Type Bangla in English letters");
            box_of(ui, "above", half, |ui, size| {
                let edit = TextEdit::multiline(&mut self.english).hint_text("ami banglay gan gai").font(egui::FontId::proportional(17.0));
                let edit = ui.add_sized(size, edit);
                ring(ui, &edit);
                if edit.changed() {
                    self.bangla = convert_text(&self.english, self.settings.typing.autocorrect);
                }
                if ui.ctx().memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
            });
            ui.label("Bangla");
            box_of(ui, "below", half, |ui, size| {
                let edit = ui.add_sized(size, TextEdit::multiline(&mut self.bangla.as_str()).font(bangla(21.0)));
                ring(ui, &edit);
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
        // An empty text would wipe what the person copied before.
        if ui.add_enabled(!self.bangla.trim().is_empty(), egui::Button::new("Copy Bangla")).clicked() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, OutputCommand, PointerButton, RawInput, Rect, pos2};

    /// Clicks where "Copy Bangla" is and tells what was copied.
    fn click_copy(english: &str) -> (Vec<OutputCommand>, &'static str) {
        let settings = files::parse_settings("");
        let mut pad = Pad { english: english.into(), bangla: convert_text(english, true), settings, said: "" };
        let ctx = egui::Context::default();
        let at = pos2(30.0, 12.0);
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut copied = Vec::new();
        for events in [vec![], vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)]] {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, 60.0))), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| drop(ui.horizontal(|ui| pad.buttons(ui))));
            out.textures_delta.clear();
            copied.append(&mut out.platform_output.commands);
        }
        (copied, pad.said)
    }

    #[test]
    fn an_empty_pad_leaves_the_clipboard_alone() {
        assert_eq!(click_copy("ami"), (vec![OutputCommand::CopyText("আমি".into())], "Copied."));
        assert_eq!(click_copy(""), (vec![], ""));
    }
}
