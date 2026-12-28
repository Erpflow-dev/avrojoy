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
mod update;
mod win;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let own = std::env::current_exe().unwrap_or_default();
    let quiet = words.iter().any(|w| w == "--quiet");
    match words.first().map(String::as_str) {
        Some("--settings") => return ui::settings::open(),
        Some("--pad") => return ui::pad::open(),
        Some("--uninstall") => std::process::exit(ui::setup::uninstall(quiet)),
        Some("--add-fonts") => std::process::exit(ui::setup::fonts_for_everyone(&own, Some(words.get(1).map_or("", String::as_str)))),
        Some("--install-fonts") => std::process::exit(ui::setup::install_fonts(&own, words.get(1).map_or("", String::as_str))),
        Some("--remove-fonts") => std::process::exit(ui::setup::fonts_for_everyone(&own, None)),
        _ => {}
    }
    // The same program with fonts attached to its end is a Setup.
    match pack::attached(&own) {
        Some(program) => std::process::exit(ui::setup::open(own, program, quiet)),
        None if pack::cut_off(&own) => {
            if !quiet {
                win::message("This Setup file is not complete. Download it again.");
            }
            std::process::exit(1);
        }
        None => {
            // The folder that Setup or a person started it from, maybe on a USB stick, must not stay in use.
            let _ = own.parent().map(std::env::set_current_dir);
            win::run()
        }
    }
}
