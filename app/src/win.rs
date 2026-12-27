//! The always-running process: its shared state, its messages and its start and end.

use crate::files::{self, Settings, State};
use crate::{bar, hook};
use avrojoy_text::suggest;
use avrojoy_text::typing::{Mode, Typing};
use std::cell::RefCell;
use std::ptr::null;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The mode, the list or the picks changed.
pub const CHANGED: u32 = WM_APP + 1;
/// From a second start.
pub const SHOW: u32 = WM_APP + 3;
/// From Settings, after it wrote settings.txt.
pub const RELOAD: u32 = WM_APP + 4;
/// Save and close, from Setup and tests.
pub const QUIT: u32 = WM_APP + 6;

/// One-shot timer that writes the files, so the listener never does.
pub const SAVE_TIMER: usize = 1;

pub struct App {
    pub typing: Typing,
    pub settings: Settings,
    pub state: State,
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

/// The bar of the running copy, also when it is hidden. Null = not running.
pub fn find_bar() -> HWND {
    unsafe { FindWindowW(wide(bar::CLASS).as_ptr(), null()) }
}

/// Brings the listeners in line with the mode, and saves soon. Runs on `CHANGED`.
pub fn changed() {
    let (mode, wants_words, save) = with(|a| {
        let mode = a.typing.mode();
        let (last, last_avro) = a.typing.last();
        let save = a.typing.picks_waiting() || (last, last_avro) != (a.state.last, a.state.last_avro);
        (a.state.last, a.state.last_avro) = (last, last_avro);
        (mode, mode == Mode::Avro(0) && a.typing.config().suggest, save)
    });
    hook::watch_mouse(mode != Mode::English);
    if wants_words && !suggest::loaded() {
        std::thread::spawn(suggest::preload); // a second call just waits for the first
    }
    if save {
        unsafe { SetTimer(bar(), SAVE_TIMER, 1500, None) };
    }
}

pub fn save_files() {
    let (state, choices) = with(|a| {
        let choices = a.typing.take_picked().then(|| files::format_choices(a.typing.choices()));
        (files::format_state(&a.state), choices)
    });
    // Nothing to tell the person: the only loss is a remembered place or pick.
    let _ = files::write("state.txt", &state);
    if let Some(choices) = choices {
        let _ = files::write("choices.txt", &choices);
    }
}

pub fn reload() {
    let settings = files::parse_settings(&files::read("settings.txt"));
    with(|a| {
        a.typing.configure(settings.typing.clone());
        a.settings = settings;
    });
    changed();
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
    let choices = files::parse_choices(&files::read("choices.txt"));
    let typing = Typing::new(settings.typing.clone(), state.last, state.last_avro, choices);
    APP.set(Some(App { typing, settings, state }));

    BAR.store(bar::create() as isize, Relaxed);
    hook::install();
    changed();
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
