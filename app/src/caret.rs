//! Where the text cursor is on the screen.

use crate::place::Rect;
use crate::win;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation as com;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
use windows::core::Interface;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn in_front() -> GUITHREADINFO {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(0, &mut info) };
    info
}

/// The window that gets the typing.
pub fn focus() -> HWND {
    let focus = in_front().hwndFocus;
    if focus.is_null() { unsafe { GetForegroundWindow() } } else { focus }
}

/// The quick way. None in programs that draw their own cursor, such as Chrome.
/// shortcut: in old blurry programs on a scaled screen the place is a bit off, convert it if someone minds.
pub fn now() -> Option<Rect> {
    let info = in_front();
    let r = info.rcCaret;
    if info.hwndCaret.is_null() || r.bottom <= r.top {
        return None;
    }
    let mut p = POINT { x: r.left, y: r.top };
    unsafe { ClientToScreen(info.hwndCaret, &mut p) };
    Some(Rect { left: p.x, top: p.y, right: p.x + r.right - r.left, bottom: p.y + r.bottom - r.top })
}

/// A window, and the number of the question or `WATCH`.
type Question = (isize, u32);
const WATCH: u32 = 0;
static WATCHING: AtomicBool = AtomicBool::new(false);
static IN_ADDRESS_BAR: AtomicBool = AtomicBool::new(false);
static ANSWER: Mutex<Option<(u32, Option<Rect>)>> = Mutex::new(None);

/// Asks the program through accessibility, on a helper thread because a busy program answers late.
/// The bar gets `CARET` when the answer to question `id` is there.
pub fn ask(id: u32) {
    put((focus() as isize, id));
}

/// Finds out whether the cursor is in the address bar of this Chrome window, or of a relative such as Edge.
pub fn watch(window: HWND) {
    if !WATCHING.swap(true, Relaxed) {
        put((window as isize, WATCH));
    }
}

/// As of the last `watch`, which takes some milliseconds.
pub fn in_address_bar() -> bool {
    IN_ADDRESS_BAR.load(Relaxed)
}

fn put(question: Question) {
    static HELPER: OnceLock<SyncSender<Question>> = OnceLock::new();
    let helper = HELPER.get_or_init(|| {
        let (to, from) = sync_channel(2); // a frozen program cannot pile up questions; one place is for `watch`
        std::thread::spawn(|| answer(from));
        to
    });
    if helper.try_send(question).is_err() && question.1 == WATCH {
        WATCHING.store(false, Relaxed);
    }
}

/// The answer to question `id`; an answer to an older question is dropped.
pub fn take(id: u32) -> Option<Rect> {
    let (of, r) = ANSWER.lock().ok()?.take()?;
    r.filter(|_| of == id)
}

fn answer(questions: Receiver<Question>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    for (window, id) in questions {
        let r = through_accessibility(window).ok().filter(|r| r.height() > 0);
        if id == WATCH {
            IN_ADDRESS_BAR.store(r.is_some_and(|r| outside_pages(window as HWND, r)), Relaxed);
            WATCHING.store(false, Relaxed);
            continue;
        }
        if let Ok(mut a) = ANSWER.lock() {
            *a = Some((id, r));
        }
        win::post(win::CARET);
    }
}

/// Chrome keeps an invisible window over every page. False when there is none.
fn outside_pages(window: HWND, caret: Rect) -> bool {
    let (class, mut page, mut pages) = (win::wide("Chrome_RenderWidgetHostHWND"), std::ptr::null_mut(), 0);
    loop {
        page = unsafe { FindWindowExW(window, page, class.as_ptr(), std::ptr::null()) };
        if page.is_null() {
            return pages > 0;
        }
        let mut r = RECT::default();
        unsafe { GetWindowRect(page, &mut r) };
        if (r.left..=r.right).contains(&caret.left) && (r.top..r.bottom).contains(&caret.top) {
            return false;
        }
        pages += 1;
    }
}

fn through_accessibility(window: isize) -> windows::core::Result<Rect> {
    let mut found = std::ptr::null_mut();
    let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
    unsafe {
        AccessibleObjectFromWindow(com::HWND(window as _), OBJID_CARET as u32, &IAccessible::IID, &mut found)?;
        if found.is_null() {
            return Err(com::E_FAIL.into()); // a program that says yes and gives nothing
        }
        let caret = IAccessible::from_raw(found);
        caret.accLocation(&mut x, &mut y, &mut w, &mut h, &0i32.into())?;
    }
    Ok(Rect { left: x, top: y, right: x + w, bottom: y + h })
}
