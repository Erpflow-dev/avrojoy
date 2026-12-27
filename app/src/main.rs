//! Avrojoy: types Bangla with Avro and Bijoy in every program.
#![windows_subsystem = "windows"]

mod bar;
mod caret;
mod draw;
mod files;
mod hook;
mod list;
mod place;
mod tray;
mod ui;
mod win;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--settings") => ui::settings::open(),
        Some("--pad") => {} // comes with the next step
        _ => win::run(),
    }
}
