//! Where the text cursor is on the screen.

use crate::place::Rect;
use crate::win;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation as com;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
use windows::core::Interface;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn in_front() -> GUITHREADINFO {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(0, &mut info) };
    info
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

type Question = (isize, u32);
static ANSWER: Mutex<Option<(u32, Option<Rect>)>> = Mutex::new(None);

/// Asks the program through accessibility, on a helper thread because a busy program answers late.
/// The bar gets `CARET` when the answer to question `id` is there.
pub fn ask(id: u32) {
    static HELPER: OnceLock<SyncSender<Question>> = OnceLock::new();
    let helper = HELPER.get_or_init(|| {
        let (to, from) = sync_channel(1); // a frozen program cannot pile up questions
        std::thread::spawn(|| answer(from));
        to
    });
    let info = in_front();
    let window = if info.hwndFocus.is_null() { unsafe { GetForegroundWindow() } } else { info.hwndFocus };
    let _ = helper.try_send((window as isize, id));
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
        if let Ok(mut a) = ANSWER.lock() {
            *a = Some((id, r));
        }
        win::post(win::CARET);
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
