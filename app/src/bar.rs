//! The bar window.

use crate::{hook, win};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "AvrojoyBar";

pub fn create() -> HWND {
    unsafe {
        let class = win::wide(CLASS);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class.as_ptr(), ..Default::default() };
        RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            win::wide("Avrojoy").as_ptr(),
            WS_POPUP,
            0, 0, 0, 0,
            null_mut(), null_mut(), instance, null(),
        )
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        win::CHANGED => win::changed(),
        win::RELOAD => win::reload(),
        win::QUIT => {
            unsafe { DestroyWindow(hwnd) };
        }
        WM_TIMER if wp == win::SAVE_TIMER => {
            unsafe { KillTimer(hwnd, win::SAVE_TIMER) };
            win::save_files();
        }
        // Windows can drop the key listener during sleep.
        WM_POWERBROADCAST if matches!(wp as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => hook::install(),
        WM_ENDSESSION if wp != 0 => win::save_files(),
        WM_DESTROY => {
            hook::remove();
            win::save_files();
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    if msg == WM_POWERBROADCAST { 1 } else { 0 }
}
