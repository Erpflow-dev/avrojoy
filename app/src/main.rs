//! Avrojoy: types Bangla with Avro and Bijoy in every program.
#![windows_subsystem = "windows"]

mod bar;
mod caret;
mod draw;
mod files;
mod fonts;
mod hook;
mod install;
mod list;
mod pack;
mod place;
mod reg;
mod tray;
mod ui;
mod win;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let quiet = words.iter().any(|w| w == "--quiet");
    match words.first().map(String::as_str) {
        Some("--settings") => return ui::settings::open(),
        Some("--pad") => return ui::pad::open(),
        Some("--uninstall") => std::process::exit(ui::setup::uninstall(quiet)),
        _ => {}
    }
    // The same program with fonts attached to its end is a Setup.
    match std::env::current_exe().ok().and_then(|own| Some((pack::attached(&own)?, own))) {
        Some((program, own)) => std::process::exit(ui::setup::open(own, program, quiet)),
        None => win::run(),
    }
}
