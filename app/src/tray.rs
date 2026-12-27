//! The icon near the clock. It shows the same letter and colour as the bar.

use crate::draw;
use crate::place::Rect;
use crate::win::{self, with};
use crate::{bar, hook};
use avrojoy_text::typing::{Mode, mode_name};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, POINT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    static ICON: Cell<HICON> = const { Cell::new(null_mut()) };
}

/// Text for one of Windows' fixed boxes, cut to fit, with a zero at the end.
fn boxed<const N: usize>(text: &str) -> [u16; N] {
    let mut to = [0; N];
    for (to, c) in to[..N - 1].iter_mut().zip(text.encode_utf16()) {
        *to = c;
    }
    to
}

fn data() -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: win::bar(), uID: 1, ..Default::default() }
}

/// Adds the icon, or brings it up to date. At login the taskbar may not be ready: then
/// `TaskbarCreated` calls this again.
pub fn show() {
    let mode = with(|a| a.typing.mode());
    let mut d = data();
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = win::TRAY;
    d.hIcon = icon(mode);
    d.szTip = boxed(&format!("Avrojoy - {}", mode_name(mode)));
    unsafe {
        if Shell_NotifyIconW(NIM_MODIFY, &d) == 0 {
            Shell_NotifyIconW(NIM_ADD, &d);
        }
        DestroyIcon(ICON.replace(d.hIcon));
    }
}

pub fn remove() {
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &data());
        DestroyIcon(ICON.replace(null_mut()));
    }
}

/// The first time the bar hides, say where it went.
pub fn tell_once() {
    if with(|a| std::mem::replace(&mut a.state.told, true)) {
        return;
    }
    let mut d = data();
    d.uFlags = NIF_INFO;
    d.dwInfoFlags = NIIF_INFO;
    d.szInfoTitle = boxed("Avrojoy");
    d.szInfo = boxed("Avrojoy is still running. Click this icon to switch, right-click for more.");
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
}

fn icon(mode: Mode) -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let head = BITMAPINFOHEADER { biSize: 40, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
        let mut dots = null_mut();
        let colour = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut dots, null_mut(), 0);
        let mask = CreateBitmap(size, size, 1, 1, null());
        let mut icon = null_mut();
        if !dots.is_null() {
            let old = SelectObject(dc, colour);
            paint(dc, size, mode);
            SelectObject(dc, old);
            GdiFlush();
            // Drawing text leaves the pixels see-through.
            std::slice::from_raw_parts_mut(dots.cast::<u32>(), (size * size) as usize).iter_mut().for_each(|p| *p |= 0xFF00_0000);
            icon = CreateIconIndirect(&ICONINFO { fIcon: 1, hbmMask: mask, hbmColor: colour, ..Default::default() });
        }
        DeleteObject(mask);
        DeleteObject(colour);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        icon
    }
}

fn paint(dc: HDC, size: i32, mode: Mode) {
    let (letter, colour) = draw::badge(mode);
    let all = Rect { left: 0, top: 0, right: size, bottom: size };
    draw::fill(dc, all, colour);
    // The sign of the Bijoy letter goes high above the line, so that letter is smaller and lower.
    let (px, lower) = match mode {
        Mode::English => (size * 11 / 16, 0),
        Mode::Avro(_) => (size * 14 / 16, 0),
        Mode::Bijoy(_) => (size * 11 / 16, size / 8),
    };
    let r = Rect { top: lower, bottom: size + lower, ..all };
    draw::with_font(dc, px, true, || draw::text(dc, letter, r, 0xFFFFFF, true));
}

/// A message from the icon. A key press on it arrives as a right click, so everything works without a mouse.
pub fn message(event: u32) {
    match event {
        WM_LBUTTONUP => {
            win::switch(|t| t.toggle());
            hook::give_back();
        }
        WM_RBUTTONUP => menu(),
        _ => {}
    }
}

fn menu() {
    const BAR: usize = 1;
    const PAD: usize = 2;
    const SETTINGS: usize = 3;
    const EXIT: usize = 4;
    let bar = win::bar();
    let (modes, mode, shown, avro) = with(|a| (a.typing.modes(), a.typing.mode(), a.state.shown, a.typing.config().avro));
    let mut at = POINT::default();
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        let line = |id: usize, text: &str| {
            AppendMenuW(menu, MF_STRING, id, win::wide(text).as_ptr());
        };
        win::add_modes(menu, &modes, mode);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        line(BAR, if shown { "Hide bar" } else { "Show bar" });
        if avro {
            line(PAD, "Writing pad");
        }
        line(SETTINGS, "Settings");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        line(EXIT, "Exit");
        GetCursorPos(&mut at);
        SetForegroundWindow(bar); // else the menu stays open after a click elsewhere
        let id = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, bar, null());
        DestroyMenu(menu);
        id as usize
    };
    if !matches!(chosen, PAD | SETTINGS) {
        hook::give_back();
    }
    match chosen {
        BAR if shown => bar::hide(),
        BAR => bar::show(),
        PAD => win::open("--pad"),
        SETTINGS => win::open("--settings"),
        EXIT => win::post(win::QUIT),
        _ => {
            if let Some(&mode) = chosen.checked_sub(win::FIRST_MODE).and_then(|i| modes.get(i)) {
                win::switch(|t| t.set_mode(mode));
            }
        }
    }
}

const OTHERS: [(&str, &str); 5] = [
    ("avro keyboard.exe", "Avro Keyboard"),
    ("bijoybayanno.exe", "Bijoy Bayanno"),
    ("bijoyrust.exe", "Bijoy Rust"),
    ("bijoy_rust.exe", "Bijoy Rust"),
    ("avro-lite.exe", "Avro Lite"),
];

/// Another Bangla keyboard that is running, by the name people know.
pub fn other_keyboard() -> Option<&'static str> {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = None;
        let mut more = Process32FirstW(all, &mut p);
        while more != 0 && found.is_none() {
            let end = p.szExeFile.iter().position(|&c| c == 0).unwrap_or(p.szExeFile.len());
            let exe = String::from_utf16_lossy(&p.szExeFile[..end]).to_lowercase();
            found = OTHERS.iter().find(|(name, _)| *name == exe).map(|(_, known)| *known);
            more = Process32NextW(all, &mut p);
        }
        CloseHandle(all);
        found
    }
}

/// Two keyboards that both listen fight over the same keys. We only say so, and never close the other one.
pub fn warn_about_others() {
    let Some(other) = other_keyboard() else { return };
    let text = format!("{other} is also running. Two keyboards will fight over the same keys.");
    // Windows 7 and 8 have no such page.
    let page = unsafe {
        let (class, value) = (win::wide("ms-settings"), win::wide("URL Protocol"));
        RegGetValueW(HKEY_CLASSES_ROOT, class.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0
    };
    if !page {
        return win::message(&format!("{text} Close {other}, and turn off its start with Windows."));
    }
    let text = win::wide(&format!("{text}\n\nOpen Windows' Startup apps page?"));
    unsafe {
        let style = MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND;
        if MessageBoxW(null_mut(), text.as_ptr(), win::wide("Avrojoy").as_ptr(), style) == IDYES {
            let page = win::wide("ms-settings:startupapps");
            ShellExecuteW(null_mut(), null(), page.as_ptr(), null(), null(), SW_SHOWNORMAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::scaled;

    /// The tray icon of every mode at 100, 150 and 200%, written to %AVROJOY_PICTURES%\tray.bmp.
    #[test]
    #[ignore = "makes a picture to look at"]
    fn picture() {
        let dir = std::path::PathBuf::from(std::env::var_os("AVROJOY_PICTURES").expect("set AVROJOY_PICTURES to a folder"));
        draw::save_picture(&dir.join("tray.bmp"), 640, 420, |dc| {
            draw::fill(dc, Rect { left: 0, top: 0, right: 640, bottom: 420 }, 0x1E293B);
            for (row, mode) in [Mode::English, Mode::Avro(0), Mode::Bijoy(0)].into_iter().enumerate() {
                let mut x = 10;
                for dpi in [96, 144, 192] {
                    let size = scaled(16, dpi);
                    unsafe {
                        // Each one four times bigger, to see the pixels.
                        let mem = CreateCompatibleDC(dc);
                        let picture = CreateCompatibleBitmap(dc, size, size);
                        let old = SelectObject(mem, picture);
                        paint(mem, size, mode);
                        StretchBlt(dc, x, 10 + row as i32 * 136, size * 4, size * 4, mem, 0, 0, size, size, SRCCOPY);
                        BitBlt(dc, x + size * 4 + 10, 10 + row as i32 * 136, size, size, mem, 0, 0, SRCCOPY);
                        SelectObject(mem, old);
                        DeleteObject(picture);
                        DeleteDC(mem);
                    }
                    x += size * 5 + 30;
                }
            }
        });
    }
}
