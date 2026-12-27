//! The always-running process: its shared state, its messages and its start and end.

use crate::files::{self, Settings, State};
use crate::{bar, hook, list, tray, ui};
use avrojoy_text::suggest;
use avrojoy_text::typing::{Mode, Typing, mode_name};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FARPROC, GetLastError, HWND, LPARAM};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForMultipleObjects, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The mode, the list or the picks changed.
pub const CHANGED: u32 = WM_APP + 1;
/// From the tray icon.
pub const TRAY: u32 = WM_APP + 2;
/// From a second start.
pub const SHOW: u32 = WM_APP + 3;
/// From Settings, after it wrote settings.txt.
pub const RELOAD: u32 = WM_APP + 4;
/// The helper thread knows where the text cursor is.
pub const CARET: u32 = WM_APP + 5;
/// Save and close, from Setup and tests.
pub const QUIT: u32 = WM_APP + 6;

/// One-shot timer that writes the files, so the listener never does.
pub const SAVE_TIMER: usize = 1;
/// One-shot timer: no answer about the text cursor.
pub const CARET_TIMER: usize = 2;

pub struct App {
    pub typing: Typing,
    pub settings: Settings,
    pub state: State,
    /// The mode that the bar and the tray icon show.
    drawn: Option<Mode>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Our own bar window, also for the helper threads.
static BAR: AtomicIsize = AtomicIsize::new(0);

/// The shared state. Copy out what you need and leave before calling Windows: Windows can call the
/// listener or the window code again in the middle of such a call, and a second borrow stops the program.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with_borrow_mut(|a| f(a.as_mut().expect("the state is made first")))
}

pub fn bar() -> HWND {
    BAR.load(Relaxed) as HWND
}

pub fn post(msg: u32) {
    unsafe { PostMessageW(bar(), msg, 0, 0) };
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A Windows function that older versions may not have. Looked up while running, because a program
/// that links to a missing function does not start at all.
pub fn function(dll: &str, name: &std::ffi::CStr) -> FARPROC {
    unsafe { GetProcAddress(GetModuleHandleW(wide(dll).as_ptr()), name.as_ptr().cast()) }
}

/// The build number of Windows: 7601 is Windows 7, 17763 is Windows 10 version 1809. GetVersionEx would lie
/// to a program that does not list every Windows in its manifest.
pub fn build() -> u32 {
    let mut info = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    if let Some(f) = function("ntdll.dll", c"RtlGetVersion") {
        let f: unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32 = unsafe { std::mem::transmute(f) };
        unsafe { f(&mut info) };
    }
    info.dwBuildNumber
}

/// Starts this same file as administrator, waits for it and returns its exit code. None: the person said no.
pub fn run_as_administrator(words: &str) -> Option<u32> {
    let own = wide(&std::env::current_exe().ok()?.display().to_string());
    let (verb, words) = (wide("runas"), wide(words));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: own.as_ptr(),
        lpParameters: words.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return None;
        }
        let mut code = 1;
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Some(code)
    }
}

/// The bar of the running copy, also when it is hidden. Null = not running.
pub fn find_bar() -> HWND {
    unsafe { FindWindowW(wide(bar::CLASS).as_ptr(), null()) }
}

/// A change of mode by mouse, from the bar or the tray.
pub fn switch(change: impl FnOnce(&mut Typing)) {
    hook::install(); // the person may click because typing stopped working
    let front = hook::program_in_front();
    with(|a| {
        if let Some(w) = front {
            a.typing.window(w);
        }
        change(&mut a.typing);
    });
    changed();
}

/// Brings the screen and the listeners in line with the mode, and saves soon. Runs on `CHANGED`.
pub fn changed() {
    let (mode, draw, wants_words, save) = with(|a| {
        let mode = a.typing.mode();
        let (last, last_avro) = a.typing.last();
        let save = a.typing.picks_waiting() || (last, last_avro) != (a.state.last, a.state.last_avro);
        (a.state.last, a.state.last_avro) = (last, last_avro);
        let draw = a.drawn.replace(mode) != Some(mode);
        (mode, draw, mode == Mode::Avro(0) && a.typing.config().suggest, save)
    });
    hook::watch_mouse(mode != Mode::English);
    list::update();
    if draw {
        bar::redraw();
        tray::show();
    }
    if wants_words && !suggest::loaded() {
        std::thread::spawn(suggest::preload); // a second call just waits for the first
    }
    if save {
        unsafe { SetTimer(bar(), SAVE_TIMER, 1500, None) };
    }
}

pub fn save_files() {
    let (state, choices) = with(|a| {
        let choices = a.typing.take_picked().then(|| suggest::format_choices(a.typing.choices()));
        (files::format_state(&a.state), choices)
    });
    files::save("state.txt", state);
    if let Some(choices) = choices {
        files::save("choices.txt", choices);
    }
}

pub fn reload() {
    let settings = files::parse_settings(&files::read("settings.txt"));
    with(|a| {
        a.typing.configure(settings.typing.clone());
        a.settings = settings;
        a.drawn = None; // the colours may be new
    });
    changed();
}

/// Menu numbers of the modes start here.
pub const FIRST_MODE: usize = 100;

/// One menu line for every mode, with a tick at the one that is on.
pub fn add_modes(menu: HMENU, modes: &[Mode], now: Mode) {
    for (i, &mode) in modes.iter().enumerate() {
        let tick = if mode == now { MF_CHECKED } else { MF_UNCHECKED };
        // Windows puts what follows the tab at the right edge.
        let keys = with(|a| a.typing.shortcut_of(mode)).map(|s| format!("\t{}", files::shortcut_text(&s))).unwrap_or_default();
        unsafe { AppendMenuW(menu, MF_STRING | tick, FIRST_MODE + i, wide(&format!("{}{keys}", mode_name(mode))).as_ptr()) };
    }
}

/// Opens Settings or the writing pad as its own process, so closing it gives its memory back.
pub fn open(role: &str) {
    let child = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(role).spawn());
    match child {
        Ok(child) => drop(unsafe { AllowSetForegroundWindow(child.id()) }),
        Err(e) => message(&format!("Could not open the window: {e}")),
    }
}

/// Closes the bar and our other windows, and waits up to 3 seconds for them. True if the bar was running.
/// The Writing Pad is asked only for `pad`, because its text goes with it.
pub fn close_all(pad: bool) -> bool {
    unsafe extern "system" fn ours(hwnd: HWND, list: LPARAM) -> i32 {
        if hook::is_ours(hwnd) {
            unsafe { (*(list as *mut Vec<HWND>)).push(hwnd) };
        }
        1
    }
    unsafe {
        let mut open: Vec<HWND> = Vec::new();
        EnumWindows(Some(ours), &raw mut open as LPARAM);
        let keep = if pad { null_mut() } else { FindWindowW(null(), wide(ui::pad::TITLE).as_ptr()) };
        let bar = find_bar();
        let mut wait = Vec::new();
        for (hwnd, message) in open.into_iter().filter(|&w| w != keep).map(|w| (w, WM_CLOSE)).chain([(bar, QUIT)]) {
            let mut id = 0;
            GetWindowThreadProcessId(hwnd, &mut id);
            if id != 0 && id != std::process::id() {
                wait.push(OpenProcess(PROCESS_SYNCHRONIZE, 0, id));
                PostMessageW(hwnd, message, 0, 0);
            }
        }
        wait.retain(|p| !p.is_null());
        if !wait.is_empty() {
            WaitForMultipleObjects(wait.len().min(64) as u32, wait.as_ptr(), 1, 3000);
        }
        for p in wait {
            CloseHandle(p);
        }
        !bar.is_null()
    }
}

/// Yes or No. Yes has the keyboard at first.
pub fn ask(text: &str) -> bool {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Avrojoy").as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) == IDYES }
}

pub fn message(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Avrojoy").as_ptr(), MB_ICONWARNING | MB_SETFOREGROUND) };
}

/// Runs the bar until it is closed.
pub fn run() {
    unsafe { CreateMutexW(null(), 0, wide("AvrojoyBar").as_ptr()) }; // open until the process ends
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Another copy runs, or has just been started: show its bar.
        for _ in 0..40 {
            let other = find_bar();
            if !other.is_null() {
                unsafe { PostMessageW(other, SHOW, 0, 0) };
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        return;
    }
    let settings = files::parse_settings(&files::read("settings.txt"));
    let state = files::parse_state(&files::read("state.txt"));
    let choices = suggest::parse_choices(&files::read("choices.txt"));
    let typing = Typing::new(settings.typing.clone(), state.last, state.last_avro, choices);
    APP.set(Some(App { typing, settings, state, drawn: None }));

    BAR.store(bar::create() as isize, Relaxed);
    bar::start();
    if !hook::install() {
        message("Windows does not let Avrojoy listen to the keyboard, so it cannot type Bangla. Restart the computer and try again.");
    }
    changed();
    tray::warn_about_others();
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_shows_the_shortcuts() {
        let settings = Settings::default();
        let typing = Typing::new(settings.typing.clone(), Mode::Avro(0), 0, Default::default());
        let modes = typing.modes();
        APP.set(Some(App { typing, settings, state: State::default(), drawn: None }));
        let menu = unsafe { CreatePopupMenu() };
        add_modes(menu, &modes, Mode::English);
        let lines: Vec<String> = (0..modes.len())
            .map(|i| {
                let mut text = [0u16; 64];
                let length = unsafe { GetMenuStringW(menu, i as u32, text.as_mut_ptr(), 64, MF_BYPOSITION) };
                String::from_utf16_lossy(&text[..length as usize])
            })
            .collect();
        unsafe { DestroyMenu(menu) };
        assert_eq!(lines[..3], ["English", "Avro Phonetic\tF12", "Probhat"]);
        if modes.contains(&Mode::Bijoy(1)) {
            assert_eq!(lines[lines.len() - 2..], ["Bijoy Classic\tCtrl+Alt+B", "Bijoy Unicode\tCtrl+Alt+V"]);
        }
    }
}
