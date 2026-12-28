//! The Setup window: keyboards, fonts, install. And the way back out.

use super::picker::{Job, Picker, usual};
use super::{arg, dress};
use crate::files::{self, Theme};
use crate::install::{self, Choice, Outcome, VERSION};
use crate::pack::{Family, Pack};
use crate::{fonts, tray, win};
use avrojoy_text::typing::Config;
use eframe::egui::{self, Button, Key, RichText, Ui, ViewportCommand};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};

enum Page {
    Keyboards,
    Fonts,
    /// Copying the program. The answer comes from a helper thread.
    Copying(Option<Receiver<Outcome>>),
    /// The program is there. The fonts may still be on their way.
    Installed(PathBuf),
    Failed(String),
}

struct Window {
    page: Page,
    /// The page is new, so its main button gets the keyboard.
    fresh: bool,
    /// This file, and how long the program in it is.
    setup: (PathBuf, u64),
    installed: Option<String>,
    choice: Choice,
    word: bool,
    other: Option<&'static str>,
    picker: Picker,
    /// The person changed a tick in the font list.
    touched: bool,
    /// What did not work although Avrojoy is installed.
    problems: Vec<String>,
    theme: Theme,
}

/// Opens the window of a Setup file, or installs without one for `quiet`. Returns the exit code.
pub fn open(setup: PathBuf, program: u64, quiet: bool) -> i32 {
    let pack = match Pack::open(&setup, program) {
        Ok(pack) => pack,
        Err(_) if quiet => return 1,
        Err(_) => {
            win::message("This Setup file is not complete. Download it again.");
            return 1;
        }
    };
    if quiet {
        return alone(&setup, program, &pack).is_err() as i32;
    }
    let (installed, choice) = install::found(&install::places());
    let page = match arg("--page").as_deref() {
        Some("1") => Page::Fonts,
        Some("2") => Page::Copying(None),
        Some("3") => Page::Installed(PathBuf::new()),
        Some("4") => Page::Failed("There is not enough room on the disk. Avrojoy needs 50 MB.".to_string()),
        _ => Page::Keyboards,
    };
    let mut window = Window {
        page,
        fresh: true,
        setup: (setup.clone(), program),
        installed,
        choice,
        word: install::word_is_here(),
        other: tray::other_keyboard(),
        picker: Picker::new(pack),
        touched: false,
        problems: Vec::new(),
        theme: files::parse_settings(&files::read("settings.txt")).theme,
    };
    window.tick_fonts();
    if super::try_run("Avrojoy Setup", [560.0, 500.0], window).is_ok() {
        return 0;
    }
    // No graphics driver, or a remote desktop that cannot draw it.
    if !win::ask("Setup cannot draw its window on this PC. Install Avrojoy with the usual choices?") {
        return 1;
    }
    let done = Pack::open(&setup, program).map_err(|e| e.to_string()).and_then(|pack| alone(&setup, program, &pack));
    win::message(done.as_ref().map_or_else(|e| e.as_str(), |()| "Avrojoy is installed."));
    done.is_err() as i32
}

/// Installs without a window: today's choices, or the usual ones on a new PC.
fn alone(setup: &Path, program: u64, pack: &Pack) -> Result<(), String> {
    let (installed, choice) = install::found(&install::places());
    let (_, mut problems) = copy(setup, program, choice)?;
    let usual = wanted(installed.is_none(), choice.bijoy || choice.word, false, pack).unwrap_or_default();
    let missing: Vec<&Family> = pack.families.iter().filter(|f| usual.contains(&f.name.as_str()) && !fonts::have(&f.name)).collect();
    problems.extend(fonts::add_all(pack, &missing, |_| {}));
    if problems.is_empty() { Ok(()) } else { Err(format!("Avrojoy is installed, but this did not work:\n\n{}", problems.join("\n"))) }
}

/// The copy that runs as administrator, for fonts on older Windows. Shows nothing; returns the exit code.
pub fn fonts_for_everyone(own: &Path, add: Option<&str>) -> i32 {
    let place = fonts::place();
    let Some(names) = add else { return !fonts::remove_added(&place).is_empty() as i32 };
    own_pack(own).map_err(|e| e.to_string()).and_then(|pack| fonts::add_named(&place, &pack, names)).is_err() as i32
}

/// A Setup has the fonts at its end, the installed program beside it.
fn own_pack(own: &Path) -> std::io::Result<Pack> {
    match crate::pack::attached(own) {
        Some(program) => Pack::open(own, program),
        None => Pack::open(&own.with_file_name("fonts.pack"), 0),
    }
}

/// For the buttons in Word: adds fonts by name, with `|` between them. Returns the exit code.
pub fn install_fonts(own: &Path, names: &str) -> i32 {
    let done = own_pack(own).is_ok_and(|pack| {
        let families: Vec<&Family> = pack.families.iter().filter(|f| names.split('|').any(|name| name == f.name)).collect();
        fonts::add_all(&pack, &families, |_| {}).is_empty()
    });
    !done as i32
}

/// Installs the program. A copy that ran before runs again afterwards, whether it worked or not.
fn copy(setup: &Path, program: u64, choice: Choice) -> Outcome {
    let places = install::places();
    let ran = !win::find_bar().is_null();
    let done = install::install(&places, setup, program, choice);
    if ran {
        let _ = Command::new(places.app.join("avrojoy.exe")).spawn();
    }
    done
}

/// Removes Avrojoy. Returns the exit code.
pub fn uninstall(quiet: bool) -> i32 {
    if !quiet && !win::ask("Uninstall Avrojoy from this PC? Your settings are kept.") {
        return 1;
    }
    let places = install::places();
    let files = fonts::added(&fonts::place()).len();
    let keep = quiet || files == 0 || win::ask(&format!("Keep the {files} font files that Avrojoy added? Documents may need them."));
    let still_there = match install::uninstall(&places) {
        Ok(there) => there,
        Err(e) => {
            if !quiet {
                win::message(&e);
            }
            return 1;
        }
    };
    let mut text = "Avrojoy is uninstalled.".to_string();
    if !keep {
        let left = fonts::remove_all();
        if !left.is_empty() {
            let names: Vec<_> = left.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy()).collect();
            text += &format!("\n\nThese font files stay, because another program may be using them: {}", names.join(", "));
        }
    }
    if !quiet {
        win::message(&text);
    }
    if still_there {
        install::remove_self(&places); // this program must end within half a minute
    }
    0
}

/// The fonts to tick, or None to leave the ticks as they are: the person changed them, or it is an update.
fn wanted(new: bool, bijoy: bool, touched: bool, pack: &Pack) -> Option<Vec<&'static str>> {
    (new && !touched).then(|| usual(pack, bijoy))
}

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.step(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        dress(ui.ctx(), self.theme);
        let busy = self.busy();
        let escape = !busy && ui.ctx().input(|i| i.key_pressed(Key::Escape));
        egui::Panel::bottom("buttons").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| self.buttons(ui, busy, escape));
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(6.0);
            match &self.page {
                Page::Keyboards => {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.keyboards(ui));
                }
                Page::Fonts => {
                    ui.heading("Which fonts do you want?");
                    ui.label(RichText::new("You can add more later, in Settings.").small().weak());
                    self.touched |= self.picker.ui(ui);
                }
                Page::Copying(_) => {
                    ui.heading("Installing Avrojoy");
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Copying the program");
                    });
                }
                Page::Installed(_) if busy => {
                    ui.heading("Installing Avrojoy");
                    self.picker.progress(ui);
                }
                Page::Installed(_) => self.installed(ui),
                Page::Failed(e) => {
                    ui.heading("Avrojoy could not be installed");
                    ui.colored_label(ui.visuals().error_fg_color, e);
                    if self.installed.is_some() {
                        ui.label("The version that was there still works.");
                    }
                }
            }
        });
    }
}

impl Window {
    fn go(&mut self, page: Page) {
        (self.page, self.fresh) = (page, true);
    }

    /// What has to go on while the window is minimised too, when nothing is drawn.
    fn step(&mut self, ctx: &egui::Context) {
        self.next_step();
        // Only a picture of the page Copying has no answer to wait for.
        if self.busy() && !matches!(self.page, Page::Copying(None)) {
            super::stay_open(ctx);
        }
    }

    fn busy(&self) -> bool {
        matches!(self.page, Page::Copying(_)) || matches!(self.picker.state(), Job::Working { .. })
    }

    fn tick_fonts(&mut self) {
        let bijoy = self.choice.bijoy || self.choice.word; // the buttons in Word need a Bijoy font too
        if let Some(families) = wanted(self.installed.is_none(), bijoy, self.touched, self.picker.pack()) {
            self.picker.tick(&families);
        }
    }

    /// After the program come the fonts.
    fn next_step(&mut self) {
        let Page::Copying(Some(answer)) = &self.page else { return };
        match answer.try_recv() {
            Ok(Ok((exe, problems))) => {
                self.problems = problems;
                if !self.picker.chosen().is_empty() {
                    self.picker.start();
                }
                self.go(Page::Installed(exe));
            }
            Ok(Err(e)) => self.go(Page::Failed(e)),
            Err(_) => {}
        }
    }

    fn keyboards(&mut self, ui: &mut Ui) {
        let c = &mut self.choice;
        ui.heading("Avrojoy");
        let old = self.installed.as_ref().filter(|v| *v != VERSION).map(|v| format!(" Version {v} is on this PC.")).unwrap_or_default();
        ui.label(RichText::new(format!("Types Bangla in every program. Version {VERSION}.{old}")).small().weak());
        // A copy without the Bijoy layouts has nothing to choose.
        if Config::default().bijoy {
            super::settings::part(ui, "Which keyboards do you want?");
            for ((avro, bijoy), name) in [((true, true), "Avro and Bijoy"), ((true, false), "Avro only"), ((false, true), "Bijoy only")] {
                if ui.radio((c.avro, c.bijoy) == (avro, bijoy), name).clicked() {
                    (c.avro, c.bijoy) = (avro, bijoy);
                }
            }
        }
        ui.add_space(12.0);
        let tick = super::settings::tick;
        if self.word {
            tick(ui, &mut c.word, "Add buttons to Microsoft Word", "They turn Bijoy writing into Unicode and back, and find missing fonts.");
        }
        tick(ui, &mut c.start, "Start with Windows", "");
        if let Some(other) = self.other {
            ui.add_space(8.0);
            let text = format!("{other} is running. Two keyboards will fight over the same keys. Turn one of them off.");
            ui.colored_label(ui.visuals().error_fg_color, text);
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Free for non-commercial use.").small().weak());
    }

    fn installed(&mut self, ui: &mut Ui) {
        ui.heading("Avrojoy is installed");
        if !self.problems.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, "But this did not work:");
            self.problems.iter().for_each(|p| drop(ui.label(p)));
        }
        if let Job::Done(problems) = self.picker.state()
            && !problems.is_empty()
        {
            ui.colored_label(ui.visuals().error_fg_color, "But these fonts could not be added:");
            problems.iter().for_each(|p| drop(ui.label(p)));
        }
        if self.choice.word {
            ui.label("In Word, look for the Avrojoy tab. If Word is open, close it and start it again.");
        }
        ui.label("You can uninstall Avrojoy in its Settings, or in Windows under Installed apps.");
    }

    /// The row at the bottom. The main button is the last one, on the right.
    fn buttons(&mut self, ui: &mut Ui, busy: bool, escape: bool) {
        let close = |ui: &Ui| ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        let (back, main) = match &self.page {
            Page::Keyboards => ("Cancel", "Next".to_string()),
            Page::Fonts => ("Back", install::button(self.installed.as_deref(), VERSION)),
            Page::Failed(_) => ("Close", "Try again".to_string()),
            Page::Copying(_) | Page::Installed(_) => ("Close", "Open Avrojoy".to_string()),
        };
        let back = ui.add_enabled(!busy, Button::new(back));
        let go_back = back.clicked() || escape;
        // On the page with the fonts, Enter in the search box must not install anything.
        let enter = matches!(self.page, Page::Keyboards) && enter(ui, &back);
        if matches!(self.page, Page::Fonts) {
            ui.label(RichText::new(self.picker.sum()).small().weak());
        }
        let main = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let chosen = ui.visuals().selection;
            let button = Button::new(RichText::new(main).color(chosen.stroke.color)).fill(chosen.bg_fill);
            ui.add_enabled(!busy, button)
        });
        if self.fresh && !busy {
            main.inner.request_focus();
            self.fresh = false;
        }
        let forward = main.inner.clicked() || enter;
        match &self.page {
            Page::Keyboards if go_back => close(ui),
            Page::Keyboards if forward => {
                self.tick_fonts();
                self.go(Page::Fonts);
            }
            Page::Fonts if go_back => self.go(Page::Keyboards),
            Page::Failed(_) if forward => self.go(Page::Fonts),
            Page::Fonts if forward => {
                let (send, answer) = channel();
                let ((setup, program), choice) = (self.setup.clone(), self.choice);
                std::thread::spawn(move || send.send(copy(&setup, program, choice)));
                self.go(Page::Copying(Some(answer)));
            }
            Page::Installed(exe) if forward => {
                match Command::new(exe).spawn() {
                    Ok(_) => close(ui),
                    Err(e) => self.go(Page::Failed(e.to_string())),
                }
            }
            Page::Installed(_) | Page::Failed(_) if go_back => close(ui),
            _ => {}
        }
    }
}

/// Enter means the main button, also while a tick has the keyboard. Not while the other button has it.
fn enter(ui: &Ui, back: &egui::Response) -> bool {
    // Taken away, so that the tick does not change as well.
    !back.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::tests::pack;

    /// Presses Enter while the back button or the tick has the keyboard. Returns: go on, go back, the tick.
    fn press_enter(on_back: bool) -> (bool, bool, bool) {
        let (ctx, mut tick, mut out) = (egui::Context::default(), false, (false, false));
        for frame in 0..3 {
            let key = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            let input = egui::RawInput { events: if frame == 2 { vec![key] } else { Vec::new() }, ..Default::default() };
            let mut done = ctx.run_ui(input, |ui| {
                let back = ui.button("Cancel");
                out = (enter(ui, &back), back.clicked());
                let part = ui.checkbox(&mut tick, "Start with Windows");
                if frame == 0 {
                    if on_back { back.request_focus() } else { part.request_focus() }
                }
            });
            done.textures_delta.clear(); // nothing is painted here
        }
        (out.0, out.1, tick)
    }

    /// One step of a minimised window that copies, and is asked to close. Returns the page's name and "stays open".
    fn minimised(answer: Option<Outcome>) -> (&'static str, bool) {
        let (send, receive) = channel();
        answer.into_iter().for_each(|a| send.send(a).unwrap());
        let mut window = Window {
            page: Page::Copying(Some(receive)),
            fresh: false,
            setup: (PathBuf::new(), 0),
            installed: None,
            choice: Choice { avro: true, bijoy: false, start: false, word: false },
            word: false,
            other: None,
            picker: Picker::new(pack(&[("unicode", "SutonnyOMJ")])),
            touched: false,
            problems: Vec::new(),
            theme: Theme::Light,
        };
        let mut input = egui::RawInput::default();
        input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        let done = egui::Context::default().run_logic(&input, |ctx| window.step(ctx));
        let stays = done.viewport_commands.values().flatten().any(|c| *c == ViewportCommand::CancelClose);
        let page = match window.page {
            Page::Copying(_) => "copying",
            Page::Installed(_) => "installed",
            _ => "other",
        };
        (page, stays)
    }

    #[test]
    fn goes_on_while_minimised() {
        assert_eq!(minimised(None), ("copying", true), "closing now would leave half of it");
        assert_eq!(minimised(Some(Ok((PathBuf::new(), Vec::new())))), ("installed", false));
        assert_eq!(minimised(Some(Err("no room".to_string()))), ("other", false));
    }

    #[test]
    fn enter_goes_on() {
        assert_eq!(press_enter(false), (true, false, false), "the tick stays as it was");
        assert_eq!(press_enter(true), (false, true, false));
    }

    #[test]
    fn fonts_ticked_at_first() {
        let pack = pack(&[("unicode", "SutonnyOMJ"), ("bijoy", "SutonnyMJ")]);
        assert_eq!(wanted(true, true, false, &pack), Some(vec!["SutonnyOMJ", "SutonnyMJ"]));
        assert_eq!(wanted(true, false, false, &pack), Some(vec!["SutonnyOMJ"]), "follows the keyboards");
        assert_eq!(wanted(true, true, true, &pack), None, "the person changed a tick");
        assert_eq!(wanted(false, true, false, &pack), None, "an update adds nothing by itself");
    }
}
