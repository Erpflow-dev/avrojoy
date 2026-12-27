//! The bar: `[ অ ] Avro Phonetic  v  (gear)  (x)`. It never becomes the active window, so the text
//! cursor stays in the document.

use crate::draw::{self, Icon, Look, scaled};
use crate::place::{Rect, pull_back};
use crate::win::{self, with};
use crate::{files, hook, list, tray};
use avrojoy_text::typing::{Mode, mode_name};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{HDC, InvalidateRect};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "AvrojoyBar";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Badge,
    Name,
    Modes,
    Settings,
    Hide,
}

/// Every part with its width at 100% and its tooltip, from left to right.
const PARTS: [(Part, i32, &str); 5] = [
    (Part::Badge, 36, "Switch between English and Bangla"),
    (Part::Name, 136, "Drag to move"),
    (Part::Modes, 28, "Choose a keyboard"),
    (Part::Settings, 32, "Settings"),
    (Part::Hide, 32, "Hide to the tray"),
];
const HEIGHT: i32 = 36;

fn size(dpi: u32) -> (i32, i32) {
    (part_rect(PARTS.len() - 1, dpi).right, scaled(HEIGHT, dpi))
}

fn part_rect(i: usize, dpi: u32) -> Rect {
    let left: i32 = PARTS[..i].iter().map(|p| p.1).sum();
    Rect { left: scaled(left, dpi), top: 0, right: scaled(left + PARTS[i].1, dpi), bottom: scaled(HEIGHT, dpi) }
}

fn part_at(x: i32, y: i32, dpi: u32) -> Option<Part> {
    let inside = |r: Rect| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    (0..PARTS.len()).find(|&i| inside(part_rect(i, dpi))).map(|i| PARTS[i].0)
}

/// The mouse on the bar.
#[derive(Clone, Copy, Default)]
struct Mouse {
    over: Option<Part>,
    pressed: Option<Part>,
    /// Where the mouse and the window were when the button went down.
    from: (i32, i32),
    window: (i32, i32),
    dragging: bool,
}

thread_local! {
    static MOUSE: Cell<Mouse> = const { Cell::new(Mouse { over: None, pressed: None, from: (0, 0), window: (0, 0), dragging: false }) };
    /// The message that announces a new taskbar, after Explorer was restarted.
    static TASKBAR: Cell<u32> = const { Cell::new(u32::MAX) };
    static TIPS: Cell<HWND> = const { Cell::new(null_mut()) };
}

pub fn create() -> HWND {
    unsafe {
        let class = win::wide(CLASS);
        let instance = GetModuleHandleW(null());
        let cursor = LoadCursorW(null_mut(), IDC_ARROW);
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, hCursor: cursor, lpszClassName: class.as_ptr(), ..Default::default() };
        RegisterClassW(&wc);
        TASKBAR.set(RegisterWindowMessageW(win::wide("TaskbarCreated").as_ptr()));
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            win::wide("Avrojoy").as_ptr(),
            WS_POPUP,
            0, 0, 1, 1,
            null_mut(), null_mut(), instance, null(),
        )
    }
}

/// Puts the bar in its place, and shows it unless it was hidden.
pub fn start() {
    place();
    add_tips();
    if with(|a| a.state.shown) {
        unsafe { ShowWindow(win::bar(), SW_SHOWNOACTIVATE) };
    }
}

pub fn show() {
    with(|a| a.state.shown = true);
    place();
    unsafe { ShowWindow(win::bar(), SW_SHOWNOACTIVATE) };
    win::save_files();
}

pub fn hide() {
    with(|a| a.state.shown = false);
    unsafe { ShowWindow(win::bar(), SW_HIDE) };
    tray::tell_once();
    win::save_files();
}

pub fn redraw() {
    unsafe { InvalidateRect(win::bar(), null(), 0) };
}

/// The remembered place, or the top centre of the main screen; pulled back when its screen is gone.
fn place() {
    let hwnd = win::bar();
    let (w, h) = size(draw::dpi(hwnd));
    let at = with(|a| a.state.at);
    let work = draw::work_area(at.map(|(x, y)| (x + w / 2, y + h / 2)));
    let (x, y) = pull_back(at.unwrap_or(((work.left + work.right - w) / 2, work.top)), (w, h), work);
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE) };
}

fn tip(i: usize, dpi: u32) -> TTTOOLINFOW {
    let r = part_rect(i, dpi);
    TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_SUBCLASS,
        hwnd: win::bar(),
        uId: i,
        rect: RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
        ..Default::default()
    }
}

fn add_tips() {
    let bar = win::bar();
    let dpi = draw::dpi(bar);
    unsafe {
        let init = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
        InitCommonControlsEx(&init);
        let style = WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX; // the bar is never active, so "always"
        let tips = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, null(), style, 0, 0, 0, 0, bar, null_mut(), GetModuleHandleW(null()), null());
        for (i, part) in PARTS.iter().enumerate() {
            let mut words = win::wide(part.2);
            let mut t = tip(i, dpi);
            t.lpszText = words.as_mut_ptr();
            SendMessageW(tips, TTM_ADDTOOLW, 0, &raw const t as LPARAM);
        }
        TIPS.set(tips);
    }
}

fn paint(dc: HDC, dpi: u32, look: &Look, mode: Mode, over: Option<Part>) {
    let (w, h) = size(dpi);
    let all = Rect { left: 0, top: 0, right: w, bottom: h };
    draw::fill(dc, all, look.back);
    draw::frame(dc, all, look.line);
    let (letter, colour) = draw::badge(mode);
    for (i, &(part, ..)) in PARTS.iter().enumerate() {
        let r = part_rect(i, dpi);
        let (back, text) = if over == Some(part) { (look.hover, look.hover_text) } else { (look.back, look.text) };
        match part {
            Part::Badge => {
                let (back, text) = if look.contrast { (look.hover, look.hover_text) } else { (colour, 0xFFFFFF) };
                draw::fill(dc, r, back);
                let px = if mode == Mode::English { 15 } else { 20 };
                draw::with_font(dc, scaled(px, dpi), true, || draw::text(dc, letter, r, text, true));
            }
            Part::Name => {
                let r = Rect { left: r.left + scaled(10, dpi), ..r };
                draw::with_font(dc, scaled(15, dpi), false, || draw::text(dc, mode_name(mode), r, look.text, false));
            }
            Part::Modes | Part::Settings | Part::Hide => {
                let gap = scaled(3, dpi);
                let inside = Rect { left: r.left, top: r.top + gap, right: r.right - gap, bottom: r.bottom - gap };
                draw::fill(dc, inside, back);
                let (icon, px) = match part {
                    Part::Modes => (Icon::Down, 12),
                    Part::Settings => (Icon::Gear, 17),
                    _ => (Icon::Close, 12),
                };
                draw::icon(dc, icon, inside, scaled(px, dpi), text, back);
            }
        }
    }
}

fn click(part: Part) {
    match part {
        Part::Badge => win::switch(|t| t.toggle()),
        Part::Name => {}
        Part::Modes => choose_mode(),
        Part::Settings => win::open("--settings"),
        Part::Hide => hide(),
    }
}

/// The list of keyboards under the `v`.
fn choose_mode() {
    let bar = win::bar();
    let r = part_rect(2, draw::dpi(bar));
    let mut corner = POINT { x: r.right, y: r.bottom };
    let mut edge = RECT::default();
    unsafe {
        windows_sys::Win32::Graphics::Gdi::ClientToScreen(bar, &mut corner);
        GetWindowRect(bar, &mut edge);
    }
    let modes = with(|a| (a.typing.modes(), a.typing.mode()));
    hook::menu_open(true);
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        win::add_modes(menu, &modes.0, modes.1);
        let keep_free = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: edge };
        let id = TrackPopupMenuEx(menu, TPM_RIGHTALIGN | TPM_VERTICAL | TPM_RETURNCMD | TPM_NONOTIFY, corner.x, corner.y, bar, &keep_free);
        DestroyMenu(menu);
        id as usize
    };
    hook::menu_open(false);
    match chosen.checked_sub(win::FIRST_MODE).and_then(|i| modes.0.get(i)) {
        Some(&mode) => win::switch(|t| t.set_mode(mode)),
        None => win::changed(), // the mouse listener again as the mode needs it
    }
}

fn window_at(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) };
    (r.left, r.top)
}

fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn mouse(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
    let mut m = MOUSE.get();
    let part = part_at(lp as i16 as i32, (lp >> 16) as i16 as i32, draw::dpi(hwnd));
    match msg {
        WM_LBUTTONDOWN => {
            m = Mouse { over: part, pressed: part, from: cursor(), window: window_at(hwnd), dragging: false };
            MOUSE.set(m);
            unsafe { SetCapture(hwnd) };
        }
        WM_MOUSEMOVE => {
            if wp & 1 == 0 {
                (m.pressed, m.dragging) = (None, false); // the left button went up somewhere else
            }
            if m.over != part {
                m.over = part;
                redraw();
            }
            let now = cursor();
            let (dx, dy) = (now.0 - m.from.0, now.1 - m.from.1);
            if matches!(m.pressed, Some(Part::Badge | Part::Name)) {
                m.dragging |= unsafe { dx.abs() >= GetSystemMetrics(SM_CXDRAG) || dy.abs() >= GetSystemMetrics(SM_CYDRAG) };
            }
            MOUSE.set(m);
            if m.dragging {
                unsafe { SetWindowPos(hwnd, null_mut(), m.window.0 + dx, m.window.1 + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            }
            let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut leave) };
        }
        WM_LBUTTONUP => {
            MOUSE.set(Mouse { over: part, ..Default::default() });
            unsafe { ReleaseCapture() };
            if m.dragging {
                for _ in 0..2 {
                    let at = window_at(hwnd);
                    with(|a| a.state.at = Some(at));
                    place(); // fully on the screen, and then that place counts
                }
                win::save_files();
            } else if let Some(part) = part.filter(|_| part == m.pressed) {
                click(part);
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        win::CHANGED => win::changed(),
        win::TRAY => tray::message(lp as u32),
        win::SHOW => show(),
        win::CARET => list::answered(false),
        win::RELOAD => win::reload(),
        win::QUIT => {
            unsafe { DestroyWindow(hwnd) };
        }
        WM_PAINT => {
            let (theme, mode) = with(|a| (a.settings.theme, a.typing.mode()));
            let (look, dpi) = (draw::look(theme), draw::dpi(hwnd));
            draw::buffered(hwnd, |dc| paint(dc, dpi, &look, mode, MOUSE.get().over));
        }
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => mouse(hwnd, msg, wp, lp),
        WM_MOUSELEAVE => {
            MOUSE.set(Mouse { over: None, ..MOUSE.get() });
            redraw();
        }
        WM_DISPLAYCHANGE => place(),
        WM_DPICHANGED => {
            let (w, h) = size(draw::dpi(hwnd));
            unsafe { SetWindowPos(hwnd, null_mut(), 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
            for i in 0..PARTS.len() {
                let t = tip(i, draw::dpi(hwnd));
                unsafe { SendMessageW(TIPS.get(), TTM_NEWTOOLRECTW, 0, &raw const t as LPARAM) };
            }
            redraw();
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => redraw(),
        WM_TIMER if wp == win::SAVE_TIMER => {
            unsafe { KillTimer(hwnd, win::SAVE_TIMER) };
            win::save_files();
        }
        WM_TIMER if wp == win::CARET_TIMER => list::answered(true),
        // Windows can drop the key listener during sleep.
        WM_POWERBROADCAST => {
            if matches!(wp as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) {
                hook::install();
            }
            return 1;
        }
        WM_ENDSESSION if wp != 0 => {
            win::save_files();
            files::finish_saving();
        }
        WM_DESTROY => {
            hook::remove();
            tray::remove();
            win::save_files();
            files::finish_saving();
            unsafe { PostQuitMessage(0) };
        }
        _ if msg == TASKBAR.get() => tray::show(),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::{OffsetViewportOrgEx, SetViewportOrgEx};

    /// The bar in every colour and scaling, written to %AVROJOY_PICTURES%\\bar.bmp.
    #[test]
    #[ignore = "makes a picture to look at"]
    fn picture() {
        let dir = std::path::PathBuf::from(std::env::var_os("AVROJOY_PICTURES").expect("set AVROJOY_PICTURES to a folder"));
        let contrast = Look { back: 0x000000, text: 0xFFFFFF, line: 0xFFFFFF, hover: 0x1AEBFF, hover_text: 0x000000, contrast: true };
        let looks = [draw::LIGHT, draw::DARK, contrast];
        let bars = [
            (Mode::English, None),
            (Mode::Avro(0), Some(Part::Modes)),
            (Mode::Avro(2), Some(Part::Settings)),
            (Mode::Bijoy(0), Some(Part::Hide)),
        ];
        draw::save_picture(&dir.join("bar.bmp"), 1240, 1000, |dc| {
            draw::fill(dc, Rect { left: 0, top: 0, right: 1240, bottom: 1000 }, 0x94A3B8);
            for (row, look) in looks.iter().enumerate() {
                for (i, &(mode, over)) in bars.iter().enumerate() {
                    unsafe { SetViewportOrgEx(dc, 20, 20 + row as i32 * 320 + i as i32 * 76, null_mut()) };
                    for dpi in [96, 120, 144] {
                        paint(dc, dpi, look, mode, over);
                        unsafe { OffsetViewportOrgEx(dc, size(dpi).0 + 30, 0, null_mut()) };
                    }
                }
            }
        });
    }
}
