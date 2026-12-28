//! Messages, and the window of "Check document". Both are Windows' own, so keyboard and screen readers work.

use crate::commands::Row;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};
use windows::Win32::UI::Controls::{
    ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, LIST_VIEW_ITEM_STATE_FLAGS, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT,
    LVIS_STATEIMAGEMASK, LVITEMW, LVM_GETITEMSTATE, LVM_INSERTCOLUMNW, LVM_INSERTITEMW, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMSTATE,
    LVM_SETITEMTEXTW, LVS_EX_CHECKBOXES, LVS_EX_FULLROWSELECT, LVS_NOSORTHEADER, LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW, EndDialog, EnumThreadWindows, GWLP_USERDATA, GetClassNameW, GetDlgItem, GetWindowLongPtrW,
    IDCANCEL, IDOK, IDYES, IsWindowVisible, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MapDialogRect, MessageBoxW,
    SendMessageW, SetWindowLongPtrW, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

/// The window of Word that waits for the answer. While another program is in front none is active: then any of Word's.
fn owner() -> Option<HWND> {
    unsafe extern "system" fn one(window: HWND, out: LPARAM) -> BOOL {
        let mut name = [0u16; 16];
        let length = unsafe { GetClassNameW(window, &mut name) } as usize;
        let words = unsafe { IsWindowVisible(window) }.as_bool() && String::from_utf16_lossy(&name[..length]) == "OpusApp";
        if words {
            unsafe { *(out.0 as *mut Option<HWND>) = Some(window) };
        }
        (!words).into()
    }
    let mut found = Some(unsafe { GetActiveWindow() }).filter(|w| !w.is_invalid());
    if found.is_none() {
        let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(one), LPARAM(&raw mut found as isize)) };
    }
    found
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(owner(), &HSTRING::from(text), w!("Avrojoy"), style) }
}
pub fn say(text: &str) {
    message(text, MB_ICONINFORMATION);
}
pub fn ask(text: &str) -> bool {
    message(text, MB_ICONQUESTION | MB_YESNO) == IDYES
}
/// Yes, No, or None for Cancel.
pub fn ask_three(text: &str) -> Option<bool> {
    let answer = message(text, MB_ICONQUESTION | MB_YESNOCANCEL);
    (answer != IDCANCEL).then(|| answer == IDYES)
}

/// This add-on's own handle, not Word's.
pub fn module() -> windows::Win32::Foundation::HMODULE {
    let mut found = Default::default();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let _ = unsafe { GetModuleHandleExW(flags, PCWSTR(module as *const () as *const u16), &mut found) };
    found
}

/// Where this add-on is. The program and its fonts are in the same folder.
pub fn own_file() -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    let length = unsafe { GetModuleFileNameW(Some(module()), &mut path) } as usize;
    (length > 0 && length < path.len()).then(|| OsString::from_wide(&path[..length]).into())
}

const LIST: i32 = 100;

/// Shows what was found. True when "Fix ticked" was pressed; the ticks are then in `rows`.
pub fn choose(rows: &mut Vec<Row>) -> bool {
    let controls = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES };
    let layout = layout();
    unsafe {
        let _ = InitCommonControlsEx(&controls);
        DialogBoxIndirectParamW(Some(module().into()), layout.as_ptr().cast::<DLGTEMPLATE>(), owner(), Some(answer), LPARAM(rows as *mut Vec<Row> as isize)) == 1
    }
}

/// The window in the form Windows reads: sizes follow the font, so it fits every screen scaling.
fn layout() -> Vec<u32> {
    let mut out: Vec<u16> = Vec::new();
    let long = |out: &mut Vec<u16>, n: u32| out.extend([n as u16, (n >> 16) as u16]);
    let text = |out: &mut Vec<u16>, s: &str| out.extend(s.encode_utf16().chain([0]));
    let style = WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    long(&mut out, style);
    long(&mut out, 0);
    out.extend([4, 0, 0, 400, 200, 0, 0]); // number of controls, place and size, no menu, usual class
    text(&mut out, "Avrojoy: check document");
    out.push(9);
    text(&mut out, "Segoe UI");
    let mut add = |class: &str, id: i32, style: u32, place: [u16; 4], label: &str| {
        out.resize(out.len().next_multiple_of(2), 0);
        long(&mut out, WS_CHILD.0 | WS_VISIBLE.0 | style);
        long(&mut out, 0);
        out.extend(place);
        out.push(id as u16);
        text(&mut out, class);
        text(&mut out, label);
        out.push(0);
    };
    add("Static", -1, 0, [7, 7, 386, 10], "Tick what you want to repair. Nothing changes until you press Fix ticked.");
    let list = LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_NOSORTHEADER;
    add("SysListView32", LIST, WS_BORDER.0 | WS_TABSTOP.0 | list, [7, 20, 386, 152], "Found in this document");
    add("Button", IDOK.0, WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, [283, 179, 53, 14], "Fix ticked");
    add("Button", IDCANCEL.0, WS_TABSTOP.0, [340, 179, 53, 14], "Close");
    out.resize(out.len().next_multiple_of(2), 0);
    out.chunks(2).map(|p| p[0] as u32 | (p[1] as u32) << 16).collect() // u32, because Windows wants it aligned
}

unsafe extern "system" fn answer(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    unsafe {
        match message {
            WM_INITDIALOG => {
                SetWindowLongPtrW(window, GWLP_USERDATA, lparam.0 as _); // 32 bits in a 32-bit Word
                fill(window, &*(lparam.0 as *const Vec<Row>));
                1
            }
            WM_COMMAND if wparam.0 as u32 & 0xFFFF == IDOK.0 as u32 => {
                let rows = &mut *(GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Vec<Row>);
                let list = GetDlgItem(Some(window), LIST).unwrap_or_default();
                for (i, row) in rows.iter_mut().enumerate() {
                    let state = SendMessageW(list, LVM_GETITEMSTATE, Some(WPARAM(i)), Some(LPARAM(LVIS_STATEIMAGEMASK.0 as isize)));
                    row.ticked = state.0 >> 12 == 2;
                }
                let _ = EndDialog(window, 1);
                1
            }
            WM_COMMAND if wparam.0 as u32 & 0xFFFF == IDCANCEL.0 as u32 => {
                let _ = EndDialog(window, 0);
                1
            }
            _ => 0,
        }
    }
}

unsafe fn fill(window: HWND, rows: &[Row]) {
    unsafe {
        let Ok(list) = GetDlgItem(Some(window), LIST) else { return };
        let looks = LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT;
        SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, Some(WPARAM(looks as usize)), Some(LPARAM(looks as isize)));
        for (i, (title, width)) in [("Found", 140), ("Where", 92), ("Repair", 142)].into_iter().enumerate() {
            let mut place = RECT { right: width, ..Default::default() };
            let _ = MapDialogRect(window, &mut place);
            let mut title = HSTRING::from(title).to_vec();
            title.push(0);
            let column = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH, cx: place.right, pszText: PWSTR(title.as_mut_ptr()), ..Default::default() };
            SendMessageW(list, LVM_INSERTCOLUMNW, Some(WPARAM(i)), Some(LPARAM(&raw const column as isize)));
        }
        for (i, row) in rows.iter().enumerate() {
            for (column, text) in [&row.found, &row.place, &row.repair].into_iter().enumerate() {
                let mut text: Vec<u16> = text.encode_utf16().chain([0]).collect();
                let item = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, iSubItem: column as i32, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
                let put = if column == 0 { LVM_INSERTITEMW } else { LVM_SETITEMTEXTW };
                SendMessageW(list, put, Some(WPARAM(if column == 0 { 0 } else { i })), Some(LPARAM(&raw const item as isize)));
            }
            // Picture 0: no box, 1: empty box, 2: ticked.
            let picture = if row.fix.is_none() { 0 } else { 1 + row.ticked as u32 };
            let item = LVITEMW { stateMask: LVIS_STATEIMAGEMASK, state: LIST_VIEW_ITEM_STATE_FLAGS(picture << 12), ..Default::default() };
            SendMessageW(list, LVM_SETITEMSTATE, Some(WPARAM(i)), Some(LPARAM(&raw const item as isize)));
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW};

    unsafe extern "system" fn plain(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(w, m, a, b) }
    }

    #[test]
    fn messages_belong_to_word_also_when_another_program_is_in_front() {
        assert_eq!(owner(), None);
        unsafe {
            RegisterClassW(&WNDCLASSW { lpszClassName: w!("OpusApp"), lpfnWndProc: Some(plain), ..Default::default() });
            let word = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("OpusApp"), w!(""), WS_POPUP, -500, -500, 10, 10, None, None, None, None).unwrap();
            let _ = ShowWindow(word, SW_SHOWNOACTIVATE);
            assert_eq!(owner(), Some(word));
            DestroyWindow(word).unwrap();
        }
    }
}
