//! Copy and paste with other programs. egui alone only copies within its own window (its Windows
//! part is a package of its own), so this puts the texts into Windows' clipboard and back.

use eframe::egui::{self, Event, OutputCommand};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

const UNICODE: u32 = 13; // CF_UNICODETEXT

/// egui reports Ctrl+V only when its own clipboard is not empty, which is why `copy` puts a space
/// there. Here the real text takes its place.
pub fn paste(input: &mut egui::RawInput) {
    for e in &mut input.events {
        if let Event::Paste(text) = e {
            *text = get().unwrap_or_default();
        }
    }
}

/// After each round of drawing: hands a text that was copied in it to Windows.
pub fn copy(ctx: &egui::Context, first: bool) {
    let copied = ctx.output(|o| {
        o.commands.iter().rev().find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
    });
    if let Some(text) = copied {
        set(&text);
    }
    // Only after the look above, or this space would replace what the person copied elsewhere.
    if first {
        ctx.copy_text(" ".into());
    }
}

/// Another program may be using the clipboard for a moment.
fn open() -> bool {
    (0..10).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        unsafe { OpenClipboard(null_mut()) != 0 }
    })
}

pub fn get() -> Option<String> {
    if !open() {
        return None;
    }
    unsafe {
        let memory = GetClipboardData(UNICODE);
        let p = if memory.is_null() { null_mut() } else { GlobalLock(memory) }.cast::<u16>();
        let text = (!p.is_null()).then(|| {
            let all = std::slice::from_raw_parts(p, GlobalSize(memory) / 2);
            let end = all.iter().position(|&c| c == 0).unwrap_or(all.len());
            let text = String::from_utf16_lossy(&all[..end]).replace("\r\n", "\n");
            GlobalUnlock(memory);
            text
        });
        CloseClipboard();
        text
    }
}

pub fn set(text: &str) -> bool {
    let text: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
    if !open() {
        return false;
    }
    unsafe {
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let p = if memory.is_null() { null_mut() } else { GlobalLock(memory) }.cast::<u16>();
        let mut done = false;
        if !p.is_null() {
            p.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory);
            done = !SetClipboardData(UNICODE, memory).is_null();
        }
        if !done && !memory.is_null() {
            GlobalFree(memory); // else the memory is Windows' now
        }
        CloseClipboard();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::StationsAndDesktops::{CreateWindowStationW, GetProcessWindowStation, SetProcessWindowStation};

    /// Runs in a window station of its own, which has its own clipboard: the person's stays as it is.
    #[test]
    #[ignore = "moves the whole test process to another window station, so it runs alone"]
    fn text_goes_through_windows() {
        unsafe {
            let ours = GetProcessWindowStation();
            let other = CreateWindowStationW(std::ptr::null(), 0, 0x37F, std::ptr::null());
            assert!(!other.is_null() && SetProcessWindowStation(other) != 0);
            assert_ne!(ours, GetProcessWindowStation());
        }
        assert!(set("আমি বাংলায়\nগান গাই 🙂"));
        assert_eq!(get().as_deref(), Some("আমি বাংলায়\nগান গাই 🙂"));

        let ctx = egui::Context::default();
        let round = |first: bool, text: &str| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                if !text.is_empty() {
                    ui.ctx().copy_text(text.into());
                }
                copy(ui.ctx(), first);
            });
            out.textures_delta.clear(); // egui insists that someone looks at these
            out.platform_output.commands.len()
        };
        assert_eq!(round(true, ""), 1, "egui's own clipboard gets its space");
        assert_eq!(get().as_deref(), Some("আমি বাংলায়\nগান গাই 🙂"), "opening a window leaves the clipboard alone");
        round(false, "কপি");
        let mut input = egui::RawInput { events: vec![Event::Paste(" ".into())], ..Default::default() };
        paste(&mut input);
        assert_eq!(input.events, [Event::Paste("কপি".into())]);
    }
}
