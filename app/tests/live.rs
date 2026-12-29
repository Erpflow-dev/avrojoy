//! Types on the real keyboard into a real text box, so these tests are run by hand:
//! `cargo test -p avrojoy --test live -- --ignored --test-threads=1`
//! Do not touch the keyboard or mouse meanwhile. A test stops as soon as its window loses the keyboard.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// The same number as in src/win.rs; a test cannot use the program's own code.
const QUIT: u32 = WM_APP + 6;

/// The test window was asked to open its menu, because a lone Alt reached it.
static MENU_KEY: AtomicBool = AtomicBool::new(false);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn find(class: &str) -> HWND {
    unsafe { FindWindowW(wide(class).as_ptr(), null()) }
}

fn wait(what: &str, seconds: f32, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs_f32(seconds);
    while !done() {
        assert!(Instant::now() < end, "waited too long for: {what}");
        pump(10);
    }
}

/// Lets our own window work for some milliseconds.
fn pump(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
        if left == 0 {
            return;
        }
        // Wakes up at once for a key, as a real program does.
        unsafe { MsgWaitForMultipleObjects(0, null(), 0, left, QS_ALLINPUT) };
    }
}

/// False when Windows refuses, as on the lock screen.
fn try_input(input: INPUT) -> bool {
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) == 1 }
}

fn key_input(vk: u16, up: bool) -> INPUT {
    let extended = matches!(vk, VK_RMENU | VK_RCONTROL | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END);
    let flags = if up { KEYEVENTF_KEYUP } else { 0 } | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let ki = KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

/// A real left click at this place of the screen, only if `window` is there.
fn click_at(p: POINT, window: HWND) {
    unsafe { SetCursorPos(p.x, p.y) };
    pump(50);
    assert!(unsafe { WindowFromPoint(p) } == window, "something covers the place to click");
    for flags in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
        let mi = MOUSEINPUT { dwFlags: flags, ..Default::default() };
        assert!(try_input(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }), "Windows refuses the click");
        pump(50);
    }
}

/// A started program that never outlives its test.
struct Running(Child);

impl Running {
    fn start(dir: &Path, role: Option<&str>) -> Running {
        Running(Command::new(env!("CARGO_BIN_EXE_avrojoy")).args(role).env("APPDATA", dir).spawn().unwrap())
    }

    fn ended(&mut self) -> Option<ExitStatus> {
        self.0.try_wait().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A settings folder of its own, gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("avrojoy-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Avrojoy")).unwrap();
        Folder(dir)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join("Avrojoy").join(name), text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join("Avrojoy").join(name)).unwrap_or_default()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_SYSCOMMAND && wp as u32 & 0xFFF0 == SC_KEYMENU {
        MENU_KEY.store(true, Relaxed);
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// A running Avrojoy with its own settings folder, and a window with a text box to type into.
struct Live {
    child: Running, // ends before its folder goes
    dir: Folder,
    window: HWND,
    edit: HWND,
    mouse: POINT,
    /// Milliseconds after every key.
    pause: u64,
    /// Keys that are down now, and Caps Lock turned on by the test.
    down: Vec<u16>,
    caps: bool,
}

impl Live {
    fn start(name: &str, state: &str) -> Live {
        Live::start_with(name, state, "")
    }

    fn start_with(name: &str, state: &str, settings: &str) -> Live {
        unsafe { SetProcessDPIAware() };
        let list = Command::new("tasklist").output().expect("tasklist runs").stdout;
        let list = String::from_utf8_lossy(&list).to_lowercase();
        for other in ["avrojoy.exe", "avro keyboard.exe", "bijoybayanno.exe", "bijoyrust.exe", "bijoy_rust.exe", "avro-lite.exe"] {
            assert!(!list.contains(other), "close {other} first: two keyboards would fight over the same keys");
        }
        let dir = Folder::new(name);
        dir.write("state.txt", state);
        dir.write("settings.txt", settings);
        let child = Running::start(&dir.0, None);

        let mut mouse = POINT::default();
        let (window, edit) = unsafe {
            GetCursorPos(&mut mouse);
            let class = wide("AvrojoyLiveTest");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window_proc), lpszClassName: class.as_ptr(), ..Default::default() });
            let title = wide("Avrojoy test: please do not type or click");
            let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
            let window = CreateWindowExW(WS_EX_TOPMOST, class.as_ptr(), title.as_ptr(), style, 300, 300, 560, 260, null_mut(), null_mut(), null_mut(), null());
            let mut r = RECT::default();
            GetClientRect(window, &mut r);
            let style = WS_CHILD | WS_VISIBLE | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32;
            let edit = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), style, 0, 0, r.right, r.bottom, window, null_mut(), null_mut(), null());
            (window, edit)
        };
        let mut live = Live { child, dir, window, edit, mouse, pause: 15, down: Vec::new(), caps: false };
        pump(100);
        live.click(250, 120); // a real click makes our window the active one
        wait("the test window to become active", 3.0, || unsafe { GetForegroundWindow() } == window);
        unsafe { SetFocus(edit) };
        wait("Avrojoy to start", 5.0, || !find("AvrojoyBar").is_null());
        pump(300);
        live.check();
        live
    }

    /// Never type into somebody else's window.
    fn check(&mut self) {
        assert!(unsafe { GetForegroundWindow() } == self.window, "the test window lost the keyboard, stopped");
        assert!(self.child.ended().is_none(), "Avrojoy ended by itself");
    }

    fn send(&mut self, vk: u16, up: bool) {
        self.check();
        assert!(try_input(key_input(vk, up)), "Windows refuses the key");
        if up {
            self.down.retain(|&k| k != vk);
        } else {
            self.down.push(vk);
            self.caps ^= vk == VK_CAPITAL;
        }
        pump(self.pause);
    }

    /// The last key, with the others held down.
    fn keys(&mut self, vks: &[u16]) {
        vks.iter().for_each(|&vk| self.send(vk, false));
        vks.iter().rev().for_each(|&vk| self.send(vk, true));
    }

    /// Lowercase letters and spaces.
    fn text(&mut self, s: &str) {
        for c in s.to_ascii_uppercase().bytes() {
            self.keys(&[c as u16]);
        }
    }

    /// A real left click in the text box.
    fn click(&mut self, x: i32, y: i32) {
        let mut p = POINT { x, y };
        unsafe { ClientToScreen(self.edit, &mut p) };
        click_at(p, self.edit);
    }

    fn shown(&self) -> String {
        let mut b = [0u16; 4000];
        let n = unsafe { GetWindowTextW(self.edit, b.as_mut_ptr(), b.len() as i32) };
        String::from_utf16_lossy(&b[..n as usize])
    }

    /// Waits until the box holds exactly this, then empties it.
    fn expect(&mut self, want: &str) {
        let end = Instant::now() + Duration::from_secs(2);
        while self.shown() != want && Instant::now() < end {
            pump(20);
        }
        pump(60); // a doubled letter would come late
        assert_eq!(self.shown(), want);
        self.click(250, 120); // also ends the word
        unsafe { SetWindowTextW(self.edit, wide("").as_ptr()) };
    }

    /// Puts a text box in front that looks like another program's: the system's `kind` under the name `class`.
    fn other_box(&mut self, kind: &str, class: &str, proc: WNDPROC) {
        let (kind, class) = (wide(kind), wide(class));
        unsafe {
            let mut c = WNDCLASSW::default();
            assert!(GetClassInfoW(null_mut(), kind.as_ptr(), &mut c) != 0, "no such text box");
            c.lpfnWndProc = proc.or(c.lpfnWndProc);
            c.lpszClassName = class.as_ptr();
            c.hInstance = null_mut();
            RegisterClassW(&c);
            let style = WS_CHILD | WS_VISIBLE | ES_MULTILINE as u32;
            self.edit = CreateWindowExW(0, class.as_ptr(), null(), style, 0, 0, 540, 200, self.window, null_mut(), null_mut(), null());
            assert!(!self.edit.is_null());
            BringWindowToTop(self.edit);
            SetFocus(self.edit);
        }
    }

    fn quit(mut self) {
        unsafe { PostMessageW(find("AvrojoyBar"), QUIT, 0, 0) };
        wait("Avrojoy to close", 3.0, || self.child.ended().is_some_and(|code| code.success()));
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        // Leave no key down and Caps Lock as it was. Windows may refuse for a while, as during a question
        // for administrator rights.
        let mut last: Vec<INPUT> = self.down.iter().rev().map(|&vk| key_input(vk, true)).collect();
        if self.caps {
            last.extend([key_input(VK_CAPITAL, false), key_input(VK_CAPITAL, true)]);
        }
        for input in last {
            for _ in 0..50 {
                if try_input(input) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        unsafe {
            SetCursorPos(self.mouse.x, self.mouse.y);
            DestroyWindow(self.window);
        }
    }
}

const F12: u16 = VK_F12;
const CLASSIC: [u16; 3] = [VK_LCONTROL, VK_LMENU, 0x42];
const UNICODE: [u16; 3] = [VK_LCONTROL, VK_LMENU, 0x56];

#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn types_into_a_real_text_box() {
    let mut t = Live::start("typing", "");
    t.text("ab");
    t.expect("ab"); // English at the start
    t.keys(&[F12]);
    t.text("ami banglay ");
    t.expect("আমি বাংলা\u{9df} ");
    t.keys(&[VK_LSHIFT, 0x4F]); // Shift+O
    t.expect("ও");
    t.keys(&[VK_CAPITAL]);
    t.text("o");
    t.keys(&[VK_CAPITAL]);
    t.expect("ও");
    t.text("o");
    t.expect("অ");

    // The old bug: letters at the new place were erased.
    let click_away = |t: &mut Live| {
        t.text("k");
        t.click(1, 3); // the start of the box
        t.text("h");
        t.expect("হক");
    };
    click_away(&mut t);
    // Waking up installs the listeners again, and must not double the letters.
    unsafe { PostMessageW(find("AvrojoyBar"), WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize, 0) };
    pump(200);
    click_away(&mut t);

    if avrojoy_text::typing::Config::default().bijoy {
        t.keys(&CLASSIC);
        t.text("gfdm");
        t.expect("Avwg");
        t.keys(&UNICODE);
        t.text("gfdm");
        t.expect("আমি");
        t.text("gf dj");
        t.keys(&[VK_BACK]);
        t.keys(&[VK_BACK]);
        t.text("gf");
        t.expect("আ আ");
        t.keys(&[F12]);
    }
    wait("the state to be saved", 4.0, || t.dir.read("state.txt").contains("last=avro 0"));
    t.quit();

    let mut t = Live::start_with("rightalt", "last=avro 2\nlast_avro=2\n", "key_avro=Alt+Z\n"); // National
    MENU_KEY.store(false, Relaxed);
    t.keys(&[VK_LMENU, 0x5A]);
    assert!(!MENU_KEY.load(Relaxed), "a shortcut with Alt must not open the menu");
    t.keys(&[VK_RMENU, 0x34]);
    assert!(!MENU_KEY.load(Relaxed), "the program must not see the Alt key");
    t.expect("৳");
    t.quit();
}

#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn list_shows_under_the_cursor() {
    let mut t = Live::start("list", "shown=0\ntold=1\n");
    let shown = || unsafe { IsWindowVisible(find("AvrojoyList")) } != 0;
    assert!(unsafe { IsWindowVisible(find("AvrojoyBar")) } == 0, "it works with a hidden bar");
    t.keys(&[F12]);
    pump(1000); // the first switch to Bangla loads the word list
    t.text("sikkha");
    wait("the list", 3.0, shown);
    let (mut list, mut cursor) = (RECT::default(), POINT::default());
    unsafe {
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(0, &mut info);
        cursor.y = info.rcCaret.bottom;
        ClientToScreen(t.edit, &mut cursor);
        GetWindowRect(find("AvrojoyList"), &mut list);
    }
    assert!((0..=10).contains(&(list.top - cursor.y)), "the list is at {}, the cursor ends at {}", list.top, cursor.y);
    assert_eq!(t.shown(), "সিক্ষা");
    t.keys(&[VK_DOWN]);
    wait("the second word", 1.0, || t.shown() == "শিক্ষা");
    t.text(" ");
    wait("the list to close", 1.0, || !shown());
    t.expect("শিক্ষা ");
    wait("the pick to be saved", 3.0, || t.dir.read("choices.txt").contains("শিক্ষা"));
    t.quit();
}

/// A text box that completes words by itself, as Excel does under a cell with কলম.
unsafe extern "system" fn completing_box(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let mut edit = WNDCLASSW::default();
        GetClassInfoW(null_mut(), wide("EDIT").as_ptr(), &mut edit);
        let r = CallWindowProcW(edit.lpfnWndProc, hwnd, msg, wp, lp);
        let mut b = [0u16; 100];
        let n = GetWindowTextW(hwnd, b.as_mut_ptr(), 100) as usize;
        let word = wide("কলম");
        if msg == WM_CHAR && wp >= 32 && n > 0 && word.starts_with(&b[..n]) {
            SetWindowTextW(hwnd, word.as_ptr());
            SendMessageW(hwnd, 0xB1, n, -1); // EM_SETSEL: the added letters are selected
        }
        r
    }
}

#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn corrects_words_the_program_completes() {
    let mut t = Live::start("completes", "shown=0\ntold=1\n");
    t.other_box("EDIT", "EXCEL6", Some(completing_box)); // the name of Excel's own box
    t.keys(&[F12]);
    t.text("k");
    wait("the box to complete the word", 1.0, || t.shown() == "কলম");
    t.text("hata");
    t.expect("খাতা");
    t.text("kol");
    t.keys(&[VK_BACK]);
    t.text("k ");
    t.expect("কক ");
    t.quit();
}

/// Notepad of Windows 11 gets its letters as messages, and those come before keys that still wait.
#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn keeps_the_order_in_a_busy_notepad() {
    unsafe { LoadLibraryW(wide("Msftedit.dll").as_ptr()) };
    let mut t = Live::start("notepad", "shown=0\ntold=1\n");
    t.other_box("RICHEDIT50W", "RichEditD2DPT", None);
    t.keys(&[F12]);
    pump(1000);
    // All keys arrive before the box handles the first one.
    let busy = |t: &mut Live, keys: &[u16]| {
        for &vk in keys {
            t.check();
            assert!(try_input(key_input(vk, false)) && try_input(key_input(vk, true)), "Windows refuses the key");
        }
    };
    busy(&mut t, &"AMI KHAI".bytes().map(u16::from).collect::<Vec<_>>());
    busy(&mut t, &[VK_RETURN, 0x47, 0x41, 0x4E, VK_SPACE]); // gan
    t.expect("আমি খাই\r\nগান ");
    busy(&mut t, &[0x47, VK_SPACE, VK_BACK, VK_BACK, 0x4B]); // g, Space, twice Backspace, k
    t.expect("ক");
    t.quit();
}

/// "Number pad types 123": the key itself reaches the program, in its right place also in Notepad.
#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn number_pad_types_123() {
    unsafe { LoadLibraryW(wide("Msftedit.dll").as_ptr()) };
    let mut t = Live::start_with("numpad", "shown=0\ntold=1\n", "numpad_english=1\n");
    t.keys(&[F12]);
    pump(1000);
    for notepad in [false, true] {
        if notepad {
            t.other_box("RICHEDIT50W", "RichEditD2DPT", None);
        }
        for vk in [0x41, 0x4D, 0x49, VK_NUMPAD1, VK_NUMPAD2, VK_DECIMAL, VK_NUMPAD5, 0x41, 0x4D, 0x49] {
            t.check();
            assert!(try_input(key_input(vk, false)) && try_input(key_input(vk, true)), "Windows refuses the key");
        }
        t.expect("আমি12.5আমি");
    }
    t.quit();
}

/// 200 words as fast as the program takes them: no letter lost or out of order, and little memory.
#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn types_fast_and_stays_small() {
    let mut t = Live::start("fast", "shown=0\ntold=1\n");
    t.pause = 4;
    t.keys(&[F12]);
    for _ in 0..50 {
        t.text("ami banglay gan gai ");
    }
    let id = t.child.0.id();
    let ask = format!("(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter 'IDProcess={id}').WorkingSetPrivate");
    let out = Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap().stdout;
    let mb = String::from_utf8_lossy(&out).trim().parse::<f64>().unwrap() / 1024.0 / 1024.0;
    println!("memory after 200 words: {mb:.1} MB");
    t.expect(&"আমি বাংলা\u{9df} গান গাই ".repeat(50));
    assert!(mb <= 25.0, "{mb:.1} MB is more than the planned 25");
    t.quit();
}

/// Clicks every part of the bar; the text cursor must stay in the text box.
#[test]
#[ignore = "types on the real keyboard for some seconds"]
fn bar_never_takes_the_cursor() {
    let mut t = Live::start("bar", "");
    let bar = find("AvrojoyBar");
    let mut r = RECT::default();
    unsafe { GetWindowRect(bar, &mut r) };
    let (w, y) = (r.right - r.left, (r.top + r.bottom) / 2);
    // Parts are 36, 136, 28, 32 and 32 wide.
    let x = |at: i32| r.left + at * w / 264;
    let press = |at: i32| {
        click_at(POINT { x: x(at), y }, bar);
        pump(100);
        unsafe { assert!(GetForegroundWindow() == t.window && GetFocus() == t.edit, "the bar took the cursor at {at}") };
    };
    press(18); // the letter: Bangla
    press(100); // the name: nothing
    press(186); // the menu opens
    wait("the menu to open", 2.0, || unsafe { IsWindowVisible(find("#32768")) } != 0);
    t.keys(&[VK_ESCAPE]);
    wait("Esc to close the menu", 2.0, || unsafe { IsWindowVisible(find("#32768")) } == 0);
    // The button went down on the bar, but went up where the bar could not see it.
    unsafe {
        PostMessageW(bar, WM_LBUTTONDOWN, 1, (100 * w / 264) as isize | 8 << 16);
        pump(100);
        SetCursorPos(x(100), y - 60);
    }
    pump(200);
    let mut now = RECT::default();
    unsafe { GetWindowRect(bar, &mut now) };
    assert_eq!((now.left, now.top), (r.left, r.top), "the bar must not stick to the mouse");
    unsafe { PostMessageW(bar, WM_LBUTTONUP, 0, -1) };
    t.text("k");
    t.expect("ক");
    t.quit();
}

/// Avrojoy in English, for the tests that do not type and may run while someone works.
struct Quiet {
    child: Running,
    dir: Folder,
}

impl Quiet {
    fn start(name: &str) -> Quiet {
        unsafe { SetProcessDPIAware() };
        assert!(find("AvrojoyBar").is_null(), "close Avrojoy first");
        let dir = Folder::new(name);
        let mut q = Quiet { child: Running::start(&dir.0, None), dir };
        q.ready();
        q
    }

    fn ready(&mut self) {
        wait("Avrojoy to start", 5.0, || !find("AvrojoyBar").is_null());
        pump(300);
        assert!(self.child.ended().is_none(), "Avrojoy ended by itself");
    }

    fn quit(&mut self) {
        unsafe { PostMessageW(find("AvrojoyBar"), QUIT, 0, 0) };
        wait("Avrojoy to close", 3.0, || self.child.ended().is_some_and(|code| code.success()));
    }
}

#[test]
#[ignore = "needs that no other Avrojoy runs"]
fn starts_once_and_closes() {
    let mut q = Quiet::start("once");
    q.quit();
    // Two starts at the same moment, as after an impatient double click.
    let mut both = [Running::start(&q.dir.0, None), Running::start(&q.dir.0, None)];
    let mut ended = || both.iter_mut().filter_map(Running::ended).filter(ExitStatus::success).count();
    wait("one of the two to end", 5.0, || ended() == 1);
    pump(300);
    assert_eq!(ended(), 1, "exactly one keeps running");
    unsafe { PostMessageW(find("AvrojoyBar"), QUIT, 0, 0) };
    wait("Avrojoy to close", 3.0, || ended() == 2);
}

#[test]
#[ignore = "needs that no other Avrojoy runs"]
fn hides_and_comes_back() {
    let mut q = Quiet::start("hide");
    let visible = || unsafe { IsWindowVisible(find("AvrojoyBar")) } != 0;
    let click_hide = || unsafe {
        let mut r = RECT::default();
        GetClientRect(find("AvrojoyBar"), &mut r);
        let at = (r.right * 248 / 264) as isize | ((r.bottom / 2) as isize) << 16;
        PostMessageW(find("AvrojoyBar"), WM_LBUTTONDOWN, 1, at);
        PostMessageW(find("AvrojoyBar"), WM_LBUTTONUP, 0, at);
    };
    assert!(visible());
    click_hide();
    wait("the bar to hide", 2.0, || !visible());
    wait("the state file", 2.0, || ["shown=0", "told=1"].iter().all(|s| q.dir.read("state.txt").contains(s)));
    let mut second = Running::start(&q.dir.0, None);
    wait("a second start to show the bar", 5.0, visible);
    wait("the second copy to end", 3.0, || second.ended().is_some());
    click_hide();
    wait("the bar to hide again", 2.0, || !visible());
    q.quit();
    q.child = Running::start(&q.dir.0, None);
    q.ready();
    assert!(!visible(), "a hidden bar stays hidden at the next start");
    q.quit();
}

/// Settings only marks its window; the bar must not listen while such a window is in front, and a
/// second start brings the first one forward.
#[test]
#[ignore = "opens the Settings window for a moment"]
fn settings_opens_once_and_leaves_the_clipboard() {
    let dir = Folder::new("settings");
    let open = || Running::start(&dir.0, Some("--settings"));
    let window = || unsafe { FindWindowW(null(), wide("Avrojoy Settings").as_ptr()) };
    let copies = unsafe { GetClipboardSequenceNumber() };
    let mut first = open();
    wait("the window", 10.0, || !window().is_null() && unsafe { !GetPropW(window(), wide("AvrojoyWindow").as_ptr()).is_null() });
    pump(1500); // some rounds of drawing
    let mut second = open();
    wait("the second start to end", 5.0, || second.ended().is_some());
    assert!(first.ended().is_none(), "the first window stays");
    unsafe { PostMessageW(window(), WM_CLOSE, 0, 0) };
    wait("the process to end with its window", 5.0, || first.ended().is_some_and(|code| code.success()));
    assert_eq!(copies, unsafe { GetClipboardSequenceNumber() }, "the clipboard was changed");
    assert!(!dir.0.join("Avrojoy/settings.txt").exists(), "nothing was changed, so nothing is saved");
}

#[test]
#[ignore = "needs that no other Avrojoy runs"]
fn tray_icon_survives_a_new_taskbar() {
    let mut q = Quiet::start("tray");
    let bar = find("AvrojoyBar");
    let icon = || unsafe {
        let id = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: bar, uID: 1, ..Default::default() };
        Shell_NotifyIconGetRect(&id, &mut RECT::default()) == 0
    };
    wait("the tray icon", 3.0, icon);
    unsafe {
        // The real thing starts with an empty taskbar, so take the icon away first.
        let data = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: bar, uID: 1, ..Default::default() };
        Shell_NotifyIconW(NIM_DELETE, &data);
        wait("the icon to go", 2.0, || !icon());
        PostMessageW(bar, RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), 0, 0);
    }
    wait("the tray icon to come back", 3.0, icon);
    q.quit();
    assert!(!icon(), "no dead icon stays behind");
}
