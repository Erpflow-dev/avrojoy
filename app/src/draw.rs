//! Colours, fonts, scaling and the small drawing helpers for the bar, list and tray icon.

use crate::files::Theme;
use crate::place::Rect;
use crate::win;
use avrojoy_text::typing::Mode;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Colours as 0xRRGGBB.
#[derive(Clone, Copy)]
pub struct Look {
    pub back: u32,
    pub text: u32,
    pub line: u32,
    pub hover: u32,
    pub hover_text: u32,
    /// Windows' high contrast mode is on, so only its own colours are used.
    pub contrast: bool,
}

pub const LIGHT: Look = Look { back: 0xFFFFFF, text: 0x0F172A, line: 0xCBD5E1, hover: 0xE2E8F0, hover_text: 0x0F172A, contrast: false };
pub const DARK: Look = Look { back: 0x1E293B, text: 0xF1F5F9, line: 0x475569, hover: 0x334155, hover_text: 0xF1F5F9, contrast: false };

pub fn look(theme: Theme) -> Look {
    let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, (&raw mut h).cast(), 0) };
    if h.dwFlags & HCF_HIGHCONTRASTON != 0 {
        let c = |i| swap(unsafe { GetSysColor(i) });
        return Look {
            back: c(COLOR_WINDOW),
            text: c(COLOR_WINDOWTEXT),
            line: c(COLOR_WINDOWTEXT),
            hover: c(COLOR_HIGHLIGHT),
            hover_text: c(COLOR_HIGHLIGHTTEXT),
            contrast: true,
        };
    }
    let dark = match theme {
        Theme::Auto => windows_is_dark(),
        Theme::Light => false,
        Theme::Dark => true,
    };
    if dark { DARK } else { LIGHT }
}

/// Windows 7 and 8 have no such setting, so they are light.
fn windows_is_dark() -> bool {
    let key = win::wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let (mut light, mut size) = (1u32, 4u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            win::wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut light).cast(),
            &mut size,
        )
    };
    light == 0
}

/// The letter and colour of a mode.
pub fn badge(mode: Mode) -> (&'static str, u32) {
    match mode {
        Mode::English => ("EN", 0x475569),
        Mode::Avro(_) => ("অ", 0x0F766E),
        Mode::Bijoy(_) => ("বি", 0xC2410C),
    }
}

/// Pixels at this screen scaling, from pixels at 100%.
pub fn scaled(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

pub fn dpi(hwnd: HWND) -> u32 {
    type GetDpiForWindow = unsafe extern "system" fn(HWND) -> u32;
    static F: OnceLock<Option<GetDpiForWindow>> = OnceLock::new();
    // Missing before Windows 10 1607, where every screen has the same scaling.
    let f = F.get_or_init(|| unsafe { std::mem::transmute(win::function("user32.dll", c"GetDpiForWindow")) });
    let dpi = f.map_or(0, |f| unsafe { f(hwnd) });
    if dpi != 0 {
        return dpi;
    }
    unsafe {
        let dc = GetDC(null_mut());
        let dpi = GetDeviceCaps(dc, LOGPIXELSX as i32);
        ReleaseDC(null_mut(), dc);
        dpi.max(96) as u32
    }
}

/// 0xRRGGBB to Windows' 0xBBGGRR, and back.
fn swap(rgb: u32) -> u32 {
    (rgb & 0xFF) << 16 | rgb & 0xFF00 | rgb >> 16 & 0xFF
}

fn rect(r: Rect) -> RECT {
    RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

/// Paints a window through a memory picture, so it does not flicker.
pub fn buffered(hwnd: HWND, paint: impl FnOnce(HDC)) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let mem = CreateCompatibleDC(dc);
        let picture = CreateCompatibleBitmap(dc, r.right.max(1), r.bottom.max(1));
        let old = SelectObject(mem, picture);
        paint(mem);
        BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(picture);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }
}

pub fn fill(dc: HDC, r: Rect, colour: u32) {
    unsafe {
        let brush = CreateSolidBrush(swap(colour));
        FillRect(dc, &rect(r), brush);
        DeleteObject(brush);
    }
}

/// A one pixel line around the inside of `r`.
pub fn frame(dc: HDC, r: Rect, colour: u32) {
    unsafe {
        let brush = CreateSolidBrush(swap(colour));
        FrameRect(dc, &rect(r), brush);
        DeleteObject(brush);
    }
}

/// Selects a font for Bangla and English text, runs `f`, and puts the old font back.
pub fn with_font<R>(dc: HDC, px: i32, bold: bool, f: impl FnOnce() -> R) -> R {
    let make = |face: &str| unsafe {
        let weight = if bold { FW_BOLD } else { FW_NORMAL } as i32;
        let quality = CLEARTYPE_QUALITY as u32;
        CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, quality, 0, win::wide(face).as_ptr())
    };
    unsafe {
        let mut font = make("Nirmala UI");
        let old = SelectObject(dc, font);
        let mut name = [0u16; 32];
        let n = GetTextFaceW(dc, 32, name.as_mut_ptr()) as usize;
        if !String::from_utf16_lossy(&name[..n.min(32)]).starts_with("Nirmala UI") {
            // Windows 7 has Vrinda instead.
            let other = make("Vrinda");
            SelectObject(dc, other);
            DeleteObject(font);
            font = other;
        }
        let result = f();
        SelectObject(dc, old);
        DeleteObject(font);
        result
    }
}

/// One line of text with the selected font, in the middle of the height of `r`. DrawTextW joins Bangla letters.
pub fn text(dc: HDC, s: &str, r: Rect, colour: u32, centre: bool) {
    let mut s: Vec<u16> = s.encode_utf16().collect();
    let align = if centre { DT_CENTER } else { DT_LEFT | DT_END_ELLIPSIS };
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, swap(colour));
        DrawTextW(dc, s.as_mut_ptr(), s.len() as i32, &mut rect(r), align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    }
}

pub fn text_width(dc: HDC, s: &str) -> i32 {
    let mut s: Vec<u16> = s.encode_utf16().collect();
    let mut r = RECT::default();
    unsafe { DrawTextW(dc, s.as_mut_ptr(), s.len() as i32, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX) };
    r.right
}

#[derive(Clone, Copy)]
pub enum Icon {
    Down,
    Gear,
    Close,
}

/// A line icon in the middle of `r`. Drawn four times too big and shrunk, so its edges are smooth.
/// Windows 7 has no icon font to take these from.
pub fn icon(dc: HDC, icon: Icon, r: Rect, px: i32, colour: u32, back: u32) {
    let s = px * 4;
    // Points are given in hundredths of the icon's size.
    let at = |x: f32, y: f32| POINT { x: (x * s as f32 / 100.0) as i32, y: (y * s as f32 / 100.0) as i32 };
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let picture = CreateCompatibleBitmap(dc, s, s);
        let old = SelectObject(mem, picture);
        fill(mem, Rect { left: 0, top: 0, right: s, bottom: s }, back);
        let pen = CreatePen(PS_SOLID, s / 11, swap(colour));
        let old_pen = SelectObject(mem, pen);
        let old_brush = SelectObject(mem, GetStockObject(NULL_BRUSH));
        let line = |points: &[POINT]| {
            Polyline(mem, points.as_ptr(), points.len() as i32);
        };
        match icon {
            Icon::Down => line(&[at(18.0, 34.0), at(50.0, 66.0), at(82.0, 34.0)]),
            Icon::Close => {
                line(&[at(18.0, 18.0), at(82.0, 82.0)]);
                line(&[at(82.0, 18.0), at(18.0, 82.0)]);
            }
            Icon::Gear => {
                let ring = |radius: f32| {
                    let (a, b) = (at(50.0 - radius, 50.0 - radius), at(50.0 + radius, 50.0 + radius));
                    Ellipse(mem, a.x, a.y, b.x, b.y);
                };
                ring(33.0);
                ring(13.0);
                for i in 0..8 {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    line(&[at(50.0 + 35.0 * cos, 50.0 + 35.0 * sin), at(50.0 + 45.0 * cos, 50.0 + 45.0 * sin)]);
                }
            }
        }
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        let (x, y) = (r.left + (r.width() - px) / 2, r.top + (r.height() - px) / 2);
        StretchBlt(dc, x, y, px, px, mem, 0, 0, s, s, SRCCOPY);
        SelectObject(mem, old_brush);
        SelectObject(mem, old_pen);
        SelectObject(mem, old);
        DeleteObject(pen);
        DeleteObject(picture);
        DeleteDC(mem);
    }
}

/// The usable part (without the taskbar) of the screen nearest to a point; None = the main screen.
pub fn work_area(at: Option<(i32, i32)>) -> Rect {
    unsafe {
        let (x, y) = at.unwrap_or_default();
        let monitor = MonitorFromPoint(POINT { x, y }, if at.is_some() { MONITOR_DEFAULTTONEAREST } else { MONITOR_DEFAULTTOPRIMARY });
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info);
        let r = info.rcWork;
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

/// Draws into a .bmp file, to look at without a window on the screen.
#[cfg(test)]
pub fn save_picture(path: &std::path::Path, w: i32, h: i32, paint: impl FnOnce(HDC)) {
    let head = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut info = BITMAPINFO { bmiHeader: head, ..Default::default() };
    let mut dots = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let picture = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, picture);
        paint(mem);
        SelectObject(mem, old);
        GetDIBits(mem, picture, 0, h as u32, dots.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(picture);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
    }
    let mut file = b"BM".to_vec();
    for n in [54 + dots.len() as u32, 0, 54, 40, w as u32, -h as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        file.extend(n.to_le_bytes());
    }
    file.extend(dots);
    std::fs::write(path, file).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How readable white is on a colour (WCAG), 1 to 21.
    fn white_on(rgb: u32) -> f64 {
        let part = |shift: u32| {
            let c = (rgb >> shift & 0xFF) as f64 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        1.05 / (0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05)
    }

    #[test]
    fn every_mode_has_letter_and_colour() {
        assert_eq!(badge(Mode::English), ("EN", 0x475569));
        for i in 0..6 {
            assert_eq!(badge(Mode::Avro(i)), ("অ", 0x0F766E));
        }
        for i in 0..2 {
            assert_eq!(badge(Mode::Bijoy(i)), ("বি", 0xC2410C));
        }
        for mode in [Mode::English, Mode::Avro(0), Mode::Bijoy(0)] {
            assert!(white_on(badge(mode).1) >= 4.5, "{mode:?}");
        }
    }

    #[test]
    fn scaling() {
        assert_eq!([96, 120, 144, 192].map(|dpi| scaled(36, dpi)), [36, 45, 54, 72]);
    }
}
