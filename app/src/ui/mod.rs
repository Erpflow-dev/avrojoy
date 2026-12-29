//! The bigger windows. Each runs in its own process, so the always-running bar stays small.

mod clipboard;
pub mod pad;
mod picker;
mod plain;
pub mod settings;
pub mod setup;

use crate::draw::{self, Look};
use crate::files::Theme;
use crate::{hook, win};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};
use egui_winit::winit::event_loop::EventLoop;
use egui_winit::winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The value after `name` on the command line.
fn arg(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

/// Opens a window, or says why it cannot.
pub fn run(title: &str, size: [f32; 2], app: impl eframe::App + 'static) {
    if let Err(e) = try_run(title, size, app) {
        win::message(&format!("Could not open the window: {e}"));
    }
}

/// Opens a window, or brings an open one with this title to the front.
/// `--screenshot <file>` saves a picture of it and closes it, without taking the keyboard.
fn try_run(title: &str, size: [f32; 2], app: impl eframe::App + 'static) -> eframe::Result {
    let shot = arg("--screenshot").map(PathBuf::from);
    let open = unsafe { FindWindowW(std::ptr::null(), win::wide(title).as_ptr()) };
    if shot.is_none() && !open.is_null() && hook::is_ours(open) {
        unsafe {
            if IsIconic(open) != 0 {
                ShowWindow(open, SW_RESTORE);
            }
            SetForegroundWindow(open);
        }
        return Ok(());
    }
    // An empty icon means "none of egui's own"; `dress_window` sets ours.
    let mut viewport = egui::ViewportBuilder::default().with_title(title).with_inner_size(size).with_min_inner_size(size).with_icon(egui::IconData::default());
    if shot.is_some() {
        viewport = viewport.with_active(false).with_window_level(egui::WindowLevel::AlwaysOnBottom);
    }
    let mut events = EventLoop::with_user_event().build()?;
    let mut options = eframe::NativeOptions { viewport: viewport.clone(), centered: shot.is_none(), ..Default::default() };
    // To test this PC as one without a graphics driver: Windows' own OpenGL is too old for egui.
    if std::env::args().any(|a| a == "--old-gl") {
        options.glow_options.hardware_acceleration = eframe::egui_glow::HardwareAcceleration::Off;
    }
    let window = Rc::new(RefCell::new(Some(Window { app, shot, frames: 0 })));
    let taken = window.clone();
    let mut card = eframe::create_native(
        title,
        options,
        Box::new(move |cc| {
            if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
                dress_window(&cc.egui_ctx, h.hwnd.get() as HWND);
            }
            Ok(Box::new(taken.take().ok_or("opened twice")?))
        }),
        &events,
    );
    events.run_app_on_demand(&mut card)?;
    drop(card);
    // eframe gives up before it takes our window when OpenGL is missing or too old.
    match window.take() {
        Some(window) => plain::run(&mut events, viewport, window, dress_window),
        None => Ok(()),
    }
}

/// Marks the window as ours, so the bar leaves its keys alone, and gives it the program's icon and fonts.
fn dress_window(ctx: &egui::Context, hwnd: HWND) {
    add_fonts(ctx);
    unsafe {
        SetPropW(hwnd, win::wide(hook::OWN_WINDOW).as_ptr(), 1 as _);
        for (kind, size) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetrics(size);
            let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON, size, size, LR_SHARED);
            SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
        }
    }
}

/// Windows' own fonts: Segoe UI for English, and a Bangla one (smallest first, to keep memory low).
fn add_fonts(ctx: &egui::Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into())).join("Fonts");
    let add = |names: &[&str], priority: FontPriority, bangla: FontPriority| {
        if let Some(bytes) = names.iter().find_map(|n| std::fs::read(dir.join(n)).ok()) {
            let families = [(FontFamily::Proportional, priority), (FontFamily::Monospace, priority), (bangla_family(), bangla)];
            let families = families.map(|(family, priority)| InsertFontFamily { family, priority });
            ctx.add_font(FontInsert::new(names[0], egui::FontData::from_owned(bytes), families.into()));
        }
    };
    add(&["segoeui.ttf"], FontPriority::Highest, FontPriority::Lowest);
    add(&["vrinda.ttf", "Shonar.ttf", "Nirmala.ttc", "Nirmala.ttf"], FontPriority::Lowest, FontPriority::Highest);
}

/// The Bangla font first. A sign and the letter or circle it sits on only join within one font.
fn bangla_family() -> FontFamily {
    FontFamily::Name("bangla".into())
}

pub fn bangla(size: f32) -> FontId {
    FontId::new(size, bangla_family())
}

/// The frame of the text box that has the keyboard. Its own frame would be in the colour of marked text: white.
fn ring(ui: &egui::Ui, text_box: &egui::Response) {
    if text_box.has_focus() {
        ui.painter().rect_stroke(text_box.rect, 4.0, ui.visuals().widgets.active.bg_stroke, egui::StrokeKind::Inside);
    }
}

/// The same colours as the bar.
pub fn dress(ctx: &egui::Context, theme: Theme) {
    let look = draw::look(theme);
    ctx.set_visuals(visuals(&look));
    ctx.all_styles_mut(|s| {
        for (style, size) in [(TextStyle::Heading, 21.0), (TextStyle::Body, 15.0), (TextStyle::Button, 15.0), (TextStyle::Small, 12.5)] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.icon_width = 18.0;
    });
}

fn visuals(look: &Look) -> Visuals {
    let c = |rgb: u32| Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    let dark = (look.back >> 8 & 0xFF) < 128;
    let teal = 0x0F766E;
    // The ring around the part that has the keyboard, and the red of a problem, must stand out on the back colour.
    let (ring, red) = if dark { (0x5EEAD4, 0xFCA5A5) } else { (teal, 0xB91C1C) };
    let (chosen, on_chosen, ring, red) = if look.contrast { (look.hover, look.hover_text, look.hover, look.text) } else { (teal, 0xFFFFFF, ring, red) };

    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = c(look.back);
    v.window_fill = c(look.back);
    v.extreme_bg_color = c(look.back);
    v.error_fg_color = c(red);
    v.weak_text_alpha = if look.contrast { 1.0 } else { 0.75 };
    v.selection.bg_fill = c(chosen);
    v.selection.stroke = Stroke::new(1.0, c(on_chosen));
    let w = &mut v.widgets;
    for (part, fill, text, line) in [
        (&mut w.noninteractive, look.back, look.text, Stroke::new(1.0, c(look.line))),
        (&mut w.inactive, look.back, look.text, Stroke::new(1.0, c(look.line))),
        (&mut w.open, look.hover, look.hover_text, Stroke::new(1.0, c(look.line))),
        (&mut w.hovered, look.hover, look.hover_text, Stroke::new(1.0, c(look.line))),
        (&mut w.active, look.back, look.text, Stroke::new(2.0, c(ring))),
    ] {
        (part.bg_fill, part.weak_bg_fill) = (c(fill), c(fill));
        part.bg_stroke = line;
        part.fg_stroke = Stroke::new(1.5, c(text));
        part.corner_radius = CornerRadius::same(4);
        part.expansion = 0.0;
    }
    v
}

struct Window<A> {
    app: A,
    shot: Option<PathBuf>,
    frames: u32,
}

impl<A: eframe::App> eframe::App for Window<A> {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        clipboard::paste(input);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
        clipboard::copy(ui.ctx(), self.frames == 0);
        self.frames += 1;
        let Some(path) = &self.shot else { return };
        ui.ctx().request_repaint();
        if self.frames == 30 {
            let (path, ctx) = (path.clone(), ui.ctx().clone());
            ui.ctx().request_screenshot(move |picture| {
                if let Err(e) = save_png(&path, &picture) {
                    win::message(&format!("Could not save the picture: {e}"));
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx.request_repaint();
            });
        }
    }
}

/// Keeps a window open while a helper thread works, and looks again soon. Belongs into `logic`: a minimised window
/// runs no `ui`, but can be closed from the taskbar.
fn stay_open(ctx: &egui::Context) {
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    if ctx.input(|i| i.viewport().close_requested()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
}

fn save_png(path: &Path, picture: &egui::ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    let mut file = png::Encoder::new(std::fs::File::create(path)?, picture.width() as u32, picture.height() as u32);
    file.set_color(png::ColorType::Rgba);
    file.set_depth(png::BitDepth::Eight);
    let dots: Vec<u8> = picture.pixels().iter().flat_map(|c| c.to_array()).collect();
    file.write_header()?.write_image_data(&dots)?;
    Ok(())
}
