//! Listens to the keyboard and mouse, and sends the letters to the program in front.

use crate::caret;
use crate::win::{self, CHANGED, with};
use avrojoy_text::bijoy::Action;
use avrojoy_text::typing::{Mode, Mods};
use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Marks our own keys ("AVRJ"). Keys typed by other programs count as real keys.
const TAG: usize = 0x4156_524A;

/// A narrow space no word contains. Typed and erased again, it takes away what a program added to the word.
const HELPER: u16 = 0x202F;

/// Our Settings and writing pad windows carry this window property.
pub const OWN_WINDOW: &str = "AvrojoyWindow";

thread_local! {
    static KEYS: Cell<HHOOK> = const { Cell::new(null_mut()) };
    static MOUSE: Cell<HHOOK> = const { Cell::new(null_mut()) };
    static FRONT: Cell<HWINEVENTHOOK> = const { Cell::new(null_mut()) };
    /// The program window that had the keyboard last.
    static LAST: Cell<HWND> = const { Cell::new(null_mut()) };
    static MENU: Cell<bool> = const { Cell::new(false) };
}

/// Puts a new listener in the place of the old one. False when Windows refuses; then the old one stays.
fn renew(place: &'static std::thread::LocalKey<Cell<HHOOK>>, kind: WINDOWS_HOOK_ID, listener: HOOKPROC) -> bool {
    unsafe {
        let new = SetWindowsHookExW(kind, listener, GetModuleHandleW(std::ptr::null()), 0);
        if new.is_null() {
            return false;
        }
        let old = place.replace(new);
        if !old.is_null() {
            UnhookWindowsHookEx(old);
        }
        true
    }
}

/// Starts listening, again if needed. Windows silently drops a listener that once answered too late.
/// False when it cannot listen to the keyboard.
pub fn install() -> bool {
    let keys = renew(&KEYS, WH_KEYBOARD_LL, Some(on_key));
    if !MOUSE.get().is_null() {
        renew(&MOUSE, WH_MOUSE_LL, Some(on_mouse));
    }
    unsafe {
        if FRONT.get().is_null() {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            LAST.set(program_in_front().map_or(null_mut(), |w| w as HWND));
            FRONT.set(SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(on_front), 0, 0, flags));
        }
    }
    keys
}

pub fn remove() {
    watch_mouse(false);
    unsafe {
        UnhookWindowsHookEx(KEYS.replace(null_mut()));
        UnhookWinEvent(FRONT.replace(null_mut()));
    }
}

/// The bar never becomes active, so Windows does not close its menu on a click elsewhere or on Esc.
/// While `on`, the listeners do that.
pub fn menu_open(on: bool) {
    MENU.set(on);
    watch_mouse(on);
}

/// The mouse is only listened to while a click can matter.
pub fn watch_mouse(on: bool) {
    let on = on || MENU.get();
    unsafe {
        if on && MOUSE.get().is_null() {
            renew(&MOUSE, WH_MOUSE_LL, Some(on_mouse));
        } else if !on && !MOUSE.get().is_null() {
            UnhookWindowsHookEx(MOUSE.replace(null_mut()));
        }
    }
}

enum Front {
    /// Settings or the writing pad: keys pass through untouched.
    Ours,
    /// The taskbar gets the keyboard for a moment when the tray icon is clicked.
    Taskbar,
    Program(isize),
}

fn class(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

/// After a click on the tray icon: the keyboard goes back to where the person was typing, unless
/// they have gone to another program already.
pub fn give_back() {
    if program_in_front().is_none() {
        unsafe { SetForegroundWindow(LAST.get()) };
    }
}

pub fn program_in_front() -> Option<isize> {
    match front(unsafe { GetForegroundWindow() }) {
        Front::Program(w) => Some(w),
        _ => None,
    }
}

pub fn is_ours(hwnd: HWND) -> bool {
    !unsafe { GetPropW(hwnd, win::wide(OWN_WINDOW).as_ptr()) }.is_null()
}

fn front(hwnd: HWND) -> Front {
    match class(hwnd).as_str() {
        _ if is_ours(hwnd) => Front::Ours,
        crate::bar::CLASS => Front::Ours,
        "Shell_TrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" => Front::Taskbar,
        _ => Front::Program(hwnd as isize),
    }
}

fn down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

fn mods() -> Mods {
    Mods {
        shift: down(VK_SHIFT),
        caps: unsafe { GetKeyState(VK_CAPITAL as i32) & 1 != 0 },
        lctrl: down(VK_LCONTROL),
        rctrl: down(VK_RCONTROL),
        lalt: down(VK_LMENU),
        ralt: down(VK_RMENU),
        win: down(VK_LWIN) || down(VK_RWIN),
    }
}

/// One real key. True = hide it from the program.
fn key(vk: u32, up: bool) -> bool {
    if up {
        return with(|a| a.typing.release(vk));
    }
    if vk == VK_ESCAPE as u32 && MENU.get() {
        unsafe { EndMenu() };
        return true;
    }
    let front = front(unsafe { GetForegroundWindow() });
    if matches!(front, Front::Ours) {
        return false;
    }
    let (m, mut out) = (mods(), Vec::new());
    let (hide, changed, bangla) = with(|a| {
        let t = &mut a.typing;
        let (mode, listed) = (t.mode(), t.list().0.len() > 1);
        if let Front::Program(w) = front {
            t.window(w);
        }
        let hide = t.press(vk, m, &mut out);
        (hide, listed || mode != t.mode() || t.list().0.len() > 1, t.mode() != Mode::English)
    });
    send(&out);
    if changed {
        win::post(CHANGED);
    }
    let plain = !(m.shift || m.lctrl || m.rctrl || m.lalt || m.ralt || m.win);
    hide || bangla && plain && passes_as_message(vk as u16)
}

unsafe extern "system" fn on_key(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        // Our own keys come through here in the middle of `send`.
        if k.dwExtraInfo != TAG && key(k.vkCode, k.flags & LLKHF_UP != 0) {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

/// A click can move the text cursor within the same window.
unsafe extern "system" fn on_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wp as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let listed = with(|a| {
            let listed = a.typing.list().0.len() > 1;
            a.typing.forget();
            listed
        });
        if listed {
            win::post(CHANGED);
        }
        let at = unsafe { (*(lp as *const MSLLHOOKSTRUCT)).pt };
        if MENU.get() && class(unsafe { WindowFromPoint(at) }) != "#32768" {
            unsafe { EndMenu() }; // the click was not in a menu
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

unsafe extern "system" fn on_front(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    if let Front::Program(w) = front(hwnd) {
        LAST.set(hwnd);
        install(); // Windows may have dropped the listeners during a freeze or sleep
        with(|a| a.typing.window(w));
        win::post(CHANGED);
    }
}

/// Types into the program in front.
pub fn send(actions: &[Action]) {
    if actions.is_empty() {
        return;
    }
    let focus = caret::focus();
    let class = class(focus);
    if class == NOTEPAD && post_to(focus, actions) {
        return;
    }
    let browser = class == "Chrome_WidgetWin_1";
    let completes = class.starts_with("EXCEL") || browser && caret::in_address_bar();
    let v = inputs(actions, completes);
    unsafe { SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) };
    if browser {
        caret::watch(focus);
    }
}

/// The text box of Notepad in Windows 11. It loses some of several Backspaces that come at once, unless they
/// are messages.
const NOTEPAD: &str = "RichEditD2DPT";

/// Messages come before keys that still wait, so a quick key between two words must be a message as well.
fn passes_as_message(vk: u16) -> bool {
    if !matches!(vk, VK_SPACE | VK_RETURN | VK_BACK | VK_NUMPAD0..=VK_ADD | VK_SUBTRACT..=VK_DIVIDE) {
        return false;
    }
    let focus = caret::focus();
    class(focus) == NOTEPAD && if matches!(vk, VK_RETURN | VK_BACK) { post_key(focus, vk) } else { post(focus, WM_CHAR, letter(vk, layout_of(focus)), 1) }
}

/// The letter a key types without Shift.
fn letter(vk: u16, layout: HKL) -> u16 {
    unsafe { MapVirtualKeyExW(vk as u32, MAPVK_VK_TO_CHAR, layout) as u16 }
}

/// The Windows keyboard of the program with this window. Each program has its own.
fn layout_of(window: HWND) -> HKL {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(window, null_mut())) }
}

fn post(to: HWND, msg: u32, wp: u16, lp: u32) -> bool {
    unsafe { PostMessageW(to, msg, wp as WPARAM, lp as i32 as LPARAM) != 0 }
}

fn post_key(to: HWND, vk: u16) -> bool {
    let place = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } << 16 | 1;
    post(to, WM_KEYDOWN, vk, place) && post(to, WM_KEYUP, vk, place | 0xC000_0000)
}

/// False if that is not possible here.
fn post_to(text_box: HWND, actions: &[Action]) -> bool {
    if !actions.iter().all(|a| matches!(a, Action::Text(_) | Action::Backspace)) {
        return false;
    }
    for (i, a) in actions.iter().enumerate() {
        let sent = match a {
            Action::Text(t) => t.encode_utf16().all(|u| post(text_box, WM_CHAR, u, 1)),
            _ => post_key(text_box, VK_BACK),
        };
        if !sent && i == 0 {
            return false; // Windows refuses, so nothing was typed
        }
    }
    true
}

/// `completes`: the program may have added letters of its own after the cursor, and selected them.
fn inputs(actions: &[Action], completes: bool) -> Vec<INPUT> {
    let mut v: Vec<INPUT> = Vec::with_capacity(16);
    let mut put = |vk: u16, scan: u16, flags: u32| {
        let ki = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: TAG };
        v.push(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
    };
    let mut erasing = false;
    for a in actions {
        let more = std::mem::replace(&mut erasing, *a == Action::Backspace);
        if completes && erasing && !more {
            put(0, HELPER, KEYEVENTF_UNICODE);
            put(0, HELPER, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
            put(VK_BACK, 0, 0);
            put(VK_BACK, 0, KEYEVENTF_KEYUP);
        }
        match a {
            Action::Text(t) => {
                for u in t.encode_utf16() {
                    put(0, u, KEYEVENTF_UNICODE);
                    put(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
                }
            }
            Action::Backspace => {
                put(VK_BACK, 0, 0);
                put(VK_BACK, 0, KEYEVENTF_KEYUP);
            }
            Action::Left | Action::Right => {
                // A held Shift would turn the move into a selection.
                let shifts: Vec<u16> = [VK_LSHIFT, VK_RSHIFT].into_iter().filter(|vk| down(*vk)).collect();
                shifts.iter().for_each(|&vk| put(vk, 0, KEYEVENTF_KEYUP));
                let vk = if *a == Action::Left { VK_LEFT } else { VK_RIGHT };
                put(vk, 0, KEYEVENTF_EXTENDEDKEY);
                put(vk, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP);
                shifts.iter().for_each(|&vk| put(vk, 0, 0));
            }
            Action::Mask => {
                put(0xE8, 0, 0); // no key has this number
                put(0xE8, 0, KEYEVENTF_KEYUP);
            }
            Action::WithAlt(vk) => {
                put(VK_RMENU, 0, KEYEVENTF_EXTENDEDKEY);
                put(*vk as u16, 0, 0);
                put(*vk as u16, 0, KEYEVENTF_KEYUP);
                put(VK_RMENU, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program that completed the word has its own letters selected; the first Backspace takes only those.
    #[test]
    fn a_helper_letter_takes_the_completed_part_away() {
        let codes = |completes| {
            let actions = [Action::Backspace, Action::Backspace, Action::Text("খ".into())];
            let sent = inputs(&actions, completes).into_iter().map(|i| unsafe { i.Anonymous.ki });
            sent.filter(|k| k.dwFlags & KEYEVENTF_KEYUP == 0).map(|k| k.wVk.max(k.wScan)).collect::<Vec<_>>()
        };
        assert_eq!(codes(false), [VK_BACK, VK_BACK, 0x996]);
        assert_eq!(codes(true), [HELPER, VK_BACK, VK_BACK, VK_BACK, 0x996]);
        assert_eq!(inputs(&[Action::Text("ক".into())], true).len(), 2, "nothing to erase, no helper");
        // The program completes again after the text in between.
        let twice = [Action::Backspace, Action::Text("ক".into()), Action::Backspace];
        assert_eq!(inputs(&twice, true).len(), inputs(&twice, false).len() + 2 * 4);
    }

    #[test]
    fn letters_of_keys() {
        let keys = [VK_SPACE, VK_NUMPAD0, VK_NUMPAD9, VK_MULTIPLY, VK_ADD, VK_SUBTRACT, VK_DIVIDE];
        let own = layout_of(null_mut());
        assert_eq!(String::from_utf16(&keys.map(|vk| letter(vk, own))).unwrap(), " 09*+-/");
    }

    #[test]
    #[ignore = "adds the German keyboard to Windows for a moment"]
    fn decimal_key_of_another_keyboard() {
        unsafe {
            let german = LoadKeyboardLayoutW(windows_sys::w!("00000407"), KLF_NOTELLSHELL);
            let typed = letter(VK_DECIMAL, german);
            UnloadKeyboardLayout(german);
            assert_eq!(typed, b',' as u16);
        }
    }

    /// Windows drops a slow listener without a word, so both must be new after waking up.
    #[test]
    #[ignore = "listens to the real keyboard and mouse for a moment"]
    fn both_listeners_are_renewed() {
        install();
        watch_mouse(true);
        let old = (KEYS.get(), MOUSE.get());
        install();
        let new = (KEYS.get(), MOUSE.get());
        remove();
        assert!(!old.0.is_null() && !old.1.is_null());
        assert_ne!(old.0, new.0, "keyboard");
        assert_ne!(old.1, new.1, "mouse");
        assert!(KEYS.get().is_null() && MOUSE.get().is_null());
        install();
        assert!(MOUSE.get().is_null(), "the mouse is not listened to in English");
        remove();
    }
}
