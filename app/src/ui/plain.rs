//! Windows drawn without a graphics card. Some PCs have only the old OpenGL that is part of Windows: the driver of
//! the graphics chip is missing, or it is a virtual PC or a remote desktop. egui hands over triangles; this fills them.

use eframe::egui::{self, Color32, ColorImage, TextureId, ViewportCommand, ViewportId};
use eframe::epaint::textures::TexturesDelta;
use eframe::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
use eframe::{App, UserEvent};
use egui_winit::winit;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use winit::window::{Window, WindowId};

/// Runs `app` in a window until it is closed. `dress` gets the new window once.
pub fn run(events: &mut EventLoop<UserEvent>, viewport: egui::ViewportBuilder, app: impl App, dress: fn(&egui::Context, HWND)) -> eframe::Result {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN.saturating_add(1)); // as eframe does
    let bell = events.create_proxy();
    ctx.set_request_repaint_callback(move |info| {
        let when = Instant::now() + info.delay;
        let _ = bell.send_event(UserEvent::RequestRepaint { viewport_id: info.viewport_id, when, cumulative_pass_nr: info.current_cumulative_pass_nr });
    });
    let mut plain = Plain { app, ctx, viewport, dress, open: None, canvas: Canvas::default(), due: None, last: Instant::now(), problem: None };
    events.run_app_on_demand(&mut plain)?;
    plain.problem.map_or(Ok(()), |e| Err(e.into()))
}

struct Plain<A> {
    app: A,
    ctx: egui::Context,
    viewport: egui::ViewportBuilder,
    dress: fn(&egui::Context, HWND),
    open: Option<Open>,
    canvas: Canvas,
    /// When to draw next.
    due: Option<Instant>,
    last: Instant,
    problem: Option<winit::error::OsError>,
}

struct Open {
    window: Window,
    state: egui_winit::State,
    info: egui::ViewportInfo,
}

impl Open {
    fn hwnd(&self) -> HWND {
        match self.window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
            _ => std::ptr::null_mut(),
        }
    }
}

impl<A: App> Plain<A> {
    /// One round: what happened goes in, a new picture comes out.
    fn round(&mut self, events: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        (self.due, self.last) = (None, Instant::now());
        egui_winit::update_viewport_info(&mut open.info, &self.ctx, &open.window, false);
        let mut input = open.state.take_egui_input(&open.window);
        input.viewports.insert(ViewportId::ROOT, open.info.clone());
        self.app.raw_input_hook(&self.ctx, &mut input);
        let closing = open.info.close_requested();
        open.info.events.clear();

        let mut frame = eframe::Frame::_new_kittest(); // an empty one; our windows do not use it
        let mut out = self.ctx.run_ui(input, |ui| {
            self.app.logic(ui.ctx(), &mut frame);
            self.app.ui(ui, &mut frame);
        });
        open.state.handle_platform_output_with_event_loop(&open.window, events, out.platform_output);

        self.canvas.learn(out.textures_delta);
        let size = open.window.inner_size();
        // A minimised window has no room, but its helper threads and its closing still need the round above.
        if size.width > 0 && size.height > 0 {
            self.canvas.start([size.width as usize, size.height as usize], self.ctx.global_style().visuals.panel_fill);
            self.canvas.draw(&self.ctx.tessellate(out.shapes, out.pixels_per_point), out.pixels_per_point);
            self.canvas.show(open.hwnd());
        }

        let commands = out.viewport_output.remove(&ViewportId::ROOT).map(|o| o.commands).unwrap_or_default();
        if closing && !commands.contains(&ViewportCommand::CancelClose) {
            return events.exit();
        }
        let mut wishes = Vec::new();
        egui_winit::process_viewport_commands(&self.ctx, &mut open.info, commands, &open.window, &mut wishes);
        for wish in wishes {
            if let egui_winit::ActionRequested::Screenshot(give) = wish {
                give.complete(Arc::new(self.canvas.picture()));
            }
        }
        if !open.info.events.is_empty() {
            self.due = Some(self.last); // the window was asked to close
        }
    }

    fn soon(&mut self, when: Instant) {
        self.due = Some(self.due.map_or(when, |due| due.min(when)));
    }
}

impl<A: App> ApplicationHandler<UserEvent> for Plain<A> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        // Hidden until there is something to see, and in the middle of the screen.
        let mut viewport = self.viewport.clone().with_visible(false);
        if let (Some(screen), Some(size)) = (events.primary_monitor(), viewport.inner_size) {
            let screen = screen.size().to_logical::<f32>(screen.scale_factor());
            viewport = viewport.with_position([(screen.width - size.x) / 2.0, (screen.height - size.y) / 2.0]);
        }
        let window = match egui_winit::create_window(&self.ctx, events, &viewport) {
            Ok(window) => window,
            Err(e) => {
                self.problem = Some(e);
                return events.exit();
            }
        };
        let state = egui_winit::State::new(self.ctx.clone(), ViewportId::ROOT, events, Some(window.scale_factor() as f32), window.theme(), Some(4096));
        let mut info = egui::ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        let open = self.open.insert(Open { window, state, info });
        (self.dress)(&self.ctx, open.hwnd());
        self.round(events);
        if let Some(open) = &self.open {
            open.window.set_visible(true);
        }
        self.due = Some(self.last);
    }

    fn user_event(&mut self, _: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::RequestRepaint { viewport_id, when, cumulative_pass_nr } = event;
        // Not for a wish from before the last round.
        if self.ctx.cumulative_pass_nr_for(viewport_id) <= cumulative_pass_nr + 1 {
            self.soon(when);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        match event {
            WindowEvent::RedrawRequested => return self.round(events),
            WindowEvent::CloseRequested => open.info.events.push(egui::ViewportEvent::Close),
            _ => {}
        }
        let answer = open.state.on_window_event(&open.window, &event);
        match event {
            WindowEvent::Resized(size) if size.width > 0 => self.round(events), // at once, or the edge flickers
            _ if answer.repaint || event == WindowEvent::CloseRequested => self.soon(Instant::now()),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let hidden = self.open.as_ref().is_some_and(|o| o.window.is_minimized() == Some(true));
        let pause = Duration::from_millis(if hidden { 100 } else { 15 });
        if self.due.is_some_and(|due| due.max(self.last + pause) <= Instant::now()) {
            self.round(events);
        }
        events.set_control_flow(match self.due {
            _ if events.exiting() => ControlFlow::Poll, // or it would wait for one more message before it ends
            Some(due) => ControlFlow::WaitUntil(due.max(self.last + pause)),
            None => ControlFlow::Wait,
        });
    }
}

/// The picture of a window: 0x00RRGGBB for each dot, the top row first, as Windows takes it.
#[derive(Default)]
struct Canvas {
    size: [usize; 2],
    dots: Vec<u32>,
    /// The letters, and the samples of the fonts.
    pictures: HashMap<TextureId, ColorImage>,
    /// Pictures that nobody needs after the round that is being drawn.
    old: Vec<TextureId>,
}

impl Canvas {
    fn learn(&mut self, mut changes: TexturesDelta) {
        for id in self.old.drain(..) {
            self.pictures.remove(&id);
        }
        for (id, changes) in changes.set.drain() {
            for change in changes {
                let ImageData::Color(new) = change.image;
                let Some([x, y]) = change.pos else {
                    self.pictures.insert(id, Arc::unwrap_or_clone(new));
                    continue;
                };
                let Some(picture) = self.pictures.get_mut(&id) else { continue };
                let (width, part) = (picture.width(), new.width());
                for (row, dots) in new.pixels().chunks_exact(part.max(1)).enumerate() {
                    let from = (y + row) * width + x;
                    picture.pixels_mut()[from..from + part].copy_from_slice(dots);
                }
            }
        }
        self.old.extend(changes.free.drain());
    }

    fn start(&mut self, size: [usize; 2], back: Color32) {
        self.size = size;
        self.dots.clear();
        self.dots.resize(size[0] * size[1], number(back));
    }

    fn draw(&mut self, pieces: &[ClippedPrimitive], scale: f32) {
        for piece in pieces {
            let Primitive::Mesh(mesh) = &piece.primitive else { continue };
            let Some(picture) = self.pictures.get(&mesh.texture_id) else { continue };
            let edge = |at: f32, end: usize| (at * scale).round().clamp(0.0, end as f32) as i64;
            let (from, to) = (piece.clip_rect.min, piece.clip_rect.max);
            let clip = [edge(from.x, self.size[0]), edge(from.y, self.size[1]), edge(to.x, self.size[0]), edge(to.y, self.size[1])];
            for corners in mesh.indices.as_chunks::<3>().0 {
                fill(&mut self.dots, self.size[0], clip, picture, corners.map(|i| mesh.vertices[i as usize]), scale);
            }
        }
    }

    /// Puts the picture on the screen.
    fn show(&self, window: HWND) {
        let [width, height] = self.size.map(|n| n as i32);
        let head = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // the top row first
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
        unsafe {
            let dc = GetDC(window);
            SetDIBitsToDevice(dc, 0, 0, width as u32, height as u32, 0, 0, 0, height as u32, self.dots.as_ptr().cast(), &info, DIB_RGB_COLORS);
            ReleaseDC(window, dc);
        }
    }

    fn picture(&self) -> ColorImage {
        ColorImage::new(self.size, self.dots.iter().map(|&d| Color32::from_rgb((d >> 16) as u8, (d >> 8) as u8, d as u8)).collect())
    }
}

fn number(c: Color32) -> u32 {
    (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
}

/// Fills one triangle with the colours of its corners times its part of the picture, as a graphics card does.
fn fill(dots: &mut [u32], width: usize, clip: [i64; 4], picture: &ColorImage, mut corners: [Vertex; 3], scale: f32) {
    // Whole numbers, 256 to a dot: neighbours then agree exactly on which of them fills a dot on their common edge.
    let whole = |at: f32| ((at * scale).clamp(-1e6, 1e6) * 256.0).round() as i64;
    let mut p = corners.map(|c| [whole(c.pos.x), whole(c.pos.y)]);
    let turn = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
    if turn == 0 {
        return;
    }
    if turn < 0 {
        p.swap(1, 2);
        corners.swap(1, 2);
    }
    let area = turn.abs() as f32;
    // How far a dot is inside an edge: `start` at the left end of the row, `step` more with each dot.
    let edges = [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (p[i], p[j][0] - p[i][0], p[j][1] - p[i][1]));
    let start = |(from, dx, dy): ([i64; 2], i64, i64), y: i64| dx * (y * 256 + 128 - from[1]) - dy * (128 - from[0]);

    let [a, b, c] = corners;
    let one_colour = a.color == b.color && b.color == c.color && a.uv == b.uv && b.uv == c.uv;
    let colour = times(a.color.to_array().map(f32::from), dot(picture, a.uv.x, a.uv.y));
    let values = |v: Vertex| {
        let [r, g, b, a] = v.color.to_array().map(f32::from);
        [r, g, b, a, v.uv.x, v.uv.y]
    };
    let [a, b, c] = [a, b, c].map(values);

    let (top, bottom) = (p.iter().map(|p| p[1]).min().unwrap_or(0) >> 8, (p.iter().map(|p| p[1]).max().unwrap_or(0) >> 8) + 1);
    for y in top.max(clip[1])..bottom.min(clip[3]) {
        let (mut from, mut to) = (clip[0], clip[2]);
        for edge in edges {
            let (step, begin) = (-edge.2 * 256, start(edge, y));
            // A dot exactly on an edge belongs to the triangle on its right or below it.
            let inside = begin - i64::from(!(edge.2 < 0 || edge.2 == 0 && edge.1 > 0));
            match step.signum() {
                1 => from = from.max(-inside.div_euclid(step)),
                -1 => to = to.min(inside.div_euclid(-step) + 1),
                _ if inside < 0 => to = from,
                _ => {}
            }
        }
        if from >= to {
            continue;
        }
        let row = &mut dots[y as usize * width..][from as usize..to as usize];
        if one_colour {
            match colour[3] {
                255.0 => row.fill(over(0, colour)),
                _ => row.iter_mut().for_each(|d| *d = over(*d, colour)),
            }
            continue;
        }
        // The share of the second and third corner in the first dot of the row, and how it changes.
        let share = |edge: ([i64; 2], i64, i64)| ((start(edge, y) - edge.2 * 256 * from) as f32 / area, -edge.2 as f32 * 256.0 / area);
        let ((second, second_step), (third, third_step)) = (share(edges[2]), share(edges[0]));
        let first: [f32; 6] = std::array::from_fn(|i| a[i] + second * (b[i] - a[i]) + third * (c[i] - a[i]));
        let step: [f32; 6] = std::array::from_fn(|i| second_step * (b[i] - a[i]) + third_step * (c[i] - a[i]));
        for (n, d) in row.iter_mut().enumerate() {
            let [r, g, b, a, u, v] = std::array::from_fn(|i| first[i] + step[i] * n as f32);
            let dot = dot(picture, u, v);
            if dot != [0.0; 4] {
                *d = over(*d, times([r, g, b, a], dot));
            }
        }
    }
}

fn times(colour: [f32; 4], dot: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| colour[i] * dot[i] / 255.0)
}

/// The colour of a picture at a place between 0 and 1, mixed from the four dots around it.
fn dot(picture: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [width, height] = picture.resolution();
    let place = |at: f32, end: usize| {
        let at = (at * end as f32 - 0.5).clamp(0.0, end as f32 - 1.0);
        (at as usize, (at as usize + 1).min(end - 1), at.fract())
    };
    let ((left, right, x), (above, below, y)) = (place(u, width), place(v, height));
    let get = |x: usize, y: usize| picture.pixels()[y * width + x].to_array();
    if x < 0.01 && y < 0.01 {
        return get(left, above).map(f32::from); // letters: egui puts them exactly on the dots
    }
    let four = [get(left, above), get(right, above), get(left, below), get(right, below)];
    std::array::from_fn(|i| {
        let [a, b, c, d] = four.map(|c| c[i] as f32);
        (a + (b - a) * x) * (1.0 - y) + (c + (d - c) * x) * y
    })
}

/// A colour on top of what is there. Its alpha is already multiplied in.
fn over(below: u32, [r, g, b, a]: [f32; 4]) -> u32 {
    if a == 0.0 && r + g + b == 0.0 {
        return below;
    }
    let part = |shift: u32, new: f32| {
        let old = (below >> shift & 0xFF) as f32;
        ((new + old * (1.0 - a / 255.0) + 0.5) as u32).min(255) << shift
    };
    part(16, r) | part(8, g) | part(0, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Rect, TextureOptions, pos2};
    use eframe::epaint::{ImageDelta, Mesh};

    const FONT: TextureId = TextureId::Managed(0);

    fn change(delta: ImageDelta) -> TexturesDelta {
        let mut all = TexturesDelta::default();
        all.set.entry(FONT).or_default().push(delta);
        all
    }

    /// A black window of 8 x 8 dots, and a picture of 2 x 2 dots, the first one white.
    fn canvas() -> Canvas {
        let mut c = Canvas::default();
        let picture = ColorImage::new([2, 2], vec![Color32::WHITE, Color32::RED, Color32::GREEN, Color32::BLUE]);
        c.learn(change(ImageDelta::full(picture, TextureOptions::LINEAR)));
        c.start([8, 8], Color32::BLACK);
        c
    }

    fn square(from: Pos2, to: Pos2, uv: [Pos2; 2], color: Color32) -> Mesh {
        let corner = |x: bool, y: bool| Vertex {
            pos: pos2(if x { to.x } else { from.x }, if y { to.y } else { from.y }),
            uv: pos2(uv[x as usize].x, uv[y as usize].y),
            color,
        };
        let vertices = vec![corner(false, false), corner(true, false), corner(false, true), corner(true, true)];
        Mesh { indices: vec![0, 1, 2, 2, 1, 3], vertices, texture_id: FONT }
    }

    fn shown(c: &mut Canvas, mesh: Mesh, clip: Rect, scale: f32) -> Vec<String> {
        c.draw(&[ClippedPrimitive { clip_rect: clip, primitive: Primitive::Mesh(mesh) }], scale);
        c.dots.chunks(8).map(|row| row.iter().map(|d| format!("{d:06x} ")).collect::<String>().trim_end().to_string()).collect()
    }

    const PLAIN: [Pos2; 2] = [Pos2::ZERO, Pos2::ZERO];

    #[test]
    fn fills_every_dot_once() {
        // Half see-through: a dot that both triangles fill would be brighter, one that both leave out would be black.
        let half = Color32::from_rgba_premultiplied(128, 128, 128, 128);
        for shift in [0.0, 0.3, 0.5] {
            let square = square(pos2(1.0 + shift, 1.0 + shift), pos2(3.0 + shift, 3.0 + shift), PLAIN, half);
            let rows = shown(&mut canvas(), square, Rect::EVERYTHING, 2.0);
            let filled: Vec<&String> = rows.iter().filter(|r| r.contains("808080")).collect();
            assert_eq!(filled.len(), 4, "{shift}: {rows:#?}");
            assert!(filled.iter().all(|r| r.matches("808080").count() == 4 && r.matches("000000").count() == 4), "{shift}: {rows:#?}");
        }
    }

    #[test]
    fn stays_inside_its_frame_and_the_window() {
        let clip = Rect::from_min_max(pos2(2.0, 3.0), pos2(4.0, 4.0));
        let rows = shown(&mut canvas(), square(pos2(-1e9, -50.0), pos2(f32::MAX, 50.0), PLAIN, Color32::WHITE), clip, 1.0);
        assert_eq!(rows[3], "000000 000000 ffffff ffffff 000000 000000 000000 000000");
        assert_eq!(rows.concat().matches("ffffff").count(), 2);
        shown(&mut canvas(), square(pos2(f32::NAN, 0.0), pos2(3.0, 3.0), PLAIN, Color32::WHITE), Rect::EVERYTHING, 1.0); // must not end the program
    }

    #[test]
    fn shows_pictures_dot_by_dot() {
        let whole = [Pos2::ZERO, pos2(1.0, 1.0)];
        let mut c = canvas();
        let at = |c: &mut Canvas, color| shown(c, square(pos2(3.0, 3.0), pos2(5.0, 5.0), whole, color), Rect::EVERYTHING, 1.0);
        assert_eq!(at(&mut c, Color32::WHITE)[3..5], ["000000 000000 000000 ffffff ff0000 000000 000000 000000", "000000 000000 000000 00ff00 0000ff 000000 000000 000000"]);
        // One new letter: only a part of the picture changes.
        c.learn(change(ImageDelta::partial([1, 0], ColorImage::filled([1, 1], Color32::TRANSPARENT), TextureOptions::LINEAR)));
        c.start([8, 8], Color32::BLACK);
        assert_eq!(at(&mut c, Color32::from_rgb(255, 0, 0))[3], "000000 000000 000000 ff0000 000000 000000 000000 000000");
    }

    #[test]
    fn mixes_the_colours_of_the_corners() {
        let mut mesh = square(pos2(0.0, 0.0), pos2(8.0, 8.0), PLAIN, Color32::BLACK);
        for right in [1, 3] {
            mesh.vertices[right].color = Color32::WHITE;
        }
        let rows = shown(&mut canvas(), mesh, Rect::EVERYTHING, 1.0);
        assert_eq!(rows[0], "101010 303030 505050 707070 8f8f8f afafaf cfcfcf efefef");
        assert!(rows.iter().all(|r| *r == rows[0]), "{rows:#?}");
    }
}
