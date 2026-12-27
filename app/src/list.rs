//! The words to choose from, under the text cursor. Never active, and clicks go through it.

use crate::draw::{self, Look, scaled};
use crate::place::{Rect, list_at};
use crate::win::{self, with};
use crate::caret;
use avrojoy_text::typing::Mode;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetDC, HDC, InvalidateRect, ReleaseDC};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "AvrojoyList";
const ROWS: usize = 8;
const ROW: i32 = 28;
const FONT: i32 = 17;
const SIDE: i32 = 12;
/// How long the program may take to say where its cursor is.
const PATIENCE: u32 = 150;

#[derive(Clone, Copy)]
enum Place {
    Hidden,
    /// Question number.
    Asked(u32),
    /// Stays there until the list closes, so the words do not jump while typing.
    At(Rect),
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static PLACE: Cell<Place> = const { Cell::new(Place::Hidden) };
    static ASKED: Cell<u32> = const { Cell::new(0) };
}

/// The visible words and which of them is selected.
fn rows() -> (Vec<String>, usize) {
    with(|a| {
        let (words, sel) = a.typing.list();
        let first = first_row(sel);
        (words.iter().skip(first).take(ROWS).cloned().collect(), sel - first)
    })
}

fn first_row(sel: usize) -> usize {
    sel.saturating_sub(ROWS - 1)
}

/// Shows, moves, redraws or hides the list, as the typing now needs.
pub fn update() {
    if with(|a| a.typing.list().0.len()) < 2 {
        return hide();
    }
    match PLACE.get() {
        Place::Hidden => match caret::now() {
            Some(caret) => show(caret),
            None => {
                let id = ASKED.get().wrapping_add(1);
                ASKED.set(id);
                PLACE.set(Place::Asked(id));
                caret::ask(id);
                unsafe { SetTimer(win::bar(), win::CARET_TIMER, PATIENCE, None) };
            }
        },
        Place::Asked(_) => {}
        Place::At(caret) => show(caret),
    }
}

/// The program answered, or `late`: it did not in time. Then the list goes near the mouse.
pub fn answered(late: bool) {
    let Place::Asked(id) = PLACE.get() else { return };
    let caret = caret::take(id);
    if caret.is_none() && !late {
        return; // no use, or for an older word: the timer decides
    }
    unsafe { KillTimer(win::bar(), win::CARET_TIMER) };
    show(caret.unwrap_or_else(|| {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) };
        Rect { left: p.x + 12, top: p.y, right: p.x + 13, bottom: p.y + 16 } // the list goes 4 lower
    }));
}

pub fn hide() {
    if !matches!(PLACE.replace(Place::Hidden), Place::Hidden) {
        unsafe {
            KillTimer(win::bar(), win::CARET_TIMER);
            ShowWindow(WINDOW.get(), SW_HIDE);
        }
    }
}

fn show(caret: Rect) {
    PLACE.set(Place::At(caret));
    if WINDOW.get().is_null() {
        WINDOW.set(create());
    }
    let hwnd = WINDOW.get();
    let at = (caret.left, caret.top);
    unsafe {
        // First to the right screen, whose scaling counts.
        SetWindowPos(hwnd, null_mut(), at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let (words, _) = rows();
        let dc = GetDC(hwnd);
        let (w, h) = size(dc, &words, draw::dpi(hwnd));
        ReleaseDC(hwnd, dc);
        let (x, y) = list_at(caret, (w, h), draw::work_area(Some(at)));
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hwnd, null(), 0);
    }
}

fn create() -> HWND {
    unsafe {
        let class = win::wide(CLASS);
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class.as_ptr(), ..Default::default() });
        // Layered and transparent together let clicks through to the program below.
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let hwnd = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null());
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        hwnd
    }
}

fn size(dc: HDC, words: &[String], dpi: u32) -> (i32, i32) {
    let widest = draw::with_font(dc, scaled(FONT, dpi), false, || words.iter().map(|w| draw::text_width(dc, w)).max());
    let w = widest.unwrap_or(0) + 2 * scaled(SIDE, dpi) + 2;
    (w.max(scaled(120, dpi)), words.len() as i32 * scaled(ROW, dpi) + 2)
}

fn paint(dc: HDC, (w, h): (i32, i32), dpi: u32, look: &Look, words: &[String], sel: usize) {
    let all = Rect { left: 0, top: 0, right: w, bottom: h };
    draw::fill(dc, all, look.back);
    draw::frame(dc, all, look.line);
    let (row, side) = (scaled(ROW, dpi), scaled(SIDE, dpi));
    draw::with_font(dc, scaled(FONT, dpi), false, || {
        for (i, word) in words.iter().enumerate() {
            let top = 1 + i as i32 * row;
            let r = Rect { left: 1, top, right: w - 1, bottom: top + row };
            let mut text = look.text;
            if i == sel {
                let (back, on_back) = if look.contrast { (look.hover, look.hover_text) } else { (draw::badge(Mode::Avro(0)).1, 0xFFFFFF) };
                draw::fill(dc, r, back);
                text = on_back;
            }
            draw::text(dc, word, Rect { left: r.left + side, ..r }, text, false);
        }
    });
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let look = draw::look(with(|a| a.settings.theme));
            let ((words, sel), dpi) = (rows(), draw::dpi(hwnd));
            draw::buffered(hwnd, |dc| paint(dc, size(dc, &words, dpi), dpi, &look, &words, sel));
            0
        }
        WM_ERASEBKGND => 1,
        WM_DPICHANGED => 0, // `show` has the size for the new screen
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_word_stays_in_view() {
        assert_eq!([0, 1, 7, 8, 12].map(first_row), [0, 0, 0, 1, 5]);
    }

    /// The list in every colour and scaling, written to %AVROJOY_PICTURES%\list.bmp.
    #[test]
    #[ignore = "makes a picture to look at"]
    fn picture() {
        use windows_sys::Win32::Graphics::Gdi::SetViewportOrgEx;
        let dir = std::path::PathBuf::from(std::env::var_os("AVROJOY_PICTURES").expect("set AVROJOY_PICTURES to a folder"));
        let words = ["সিক্ষা", "শিক্ষা", "শিক্ষার", "শিক্ষাপ্রতিষ্ঠানগুলোর", "শিক্ষক", "ক্ষুদ্র", "র‍্যাব", "sikkha"].map(String::from);
        let contrast = Look { back: 0, text: 0xFFFFFF, line: 0xFFFFFF, hover: 0x1AEBFF, hover_text: 0, contrast: true };
        draw::save_picture(&dir.join("list.bmp"), 1240, 760, |dc| {
            draw::fill(dc, Rect { left: 0, top: 0, right: 1240, bottom: 760 }, 0x94A3B8);
            for (row, dpi) in [96, 144].into_iter().enumerate() {
                for (col, look) in [draw::LIGHT, draw::DARK, contrast].iter().enumerate() {
                    unsafe { SetViewportOrgEx(dc, 20 + col as i32 * 400, 20 + row as i32 * 270, null_mut()) };
                    paint(dc, size(dc, &words, dpi), dpi, look, &words, 1);
                }
            }
        });
    }
}
