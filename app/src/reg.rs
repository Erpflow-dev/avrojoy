//! Small registry helpers. The root key is a parameter, so tests never touch the real places.
//! A 32-bit program sees some keys in a place of its own; asking for the 64-bit side gives everybody the same ones.

use crate::win::wide;
use std::io::{Error, Result};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA};
use windows_sys::Win32::System::Registry::*;

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn check(error: u32) -> Result<()> {
    if error == 0 { Ok(()) } else { Err(Error::from_raw_os_error(error as i32)) }
}

/// Missing is fine when something has to go.
fn gone(done: Result<()>) -> Result<()> {
    done.or_else(|e| if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) { Ok(()) } else { Err(e) })
}

fn open(root: HKEY, key: &str) -> Result<Key> {
    let mut out = null_mut();
    check(unsafe { RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_READ | KEY_WOW64_64KEY, &mut out) })?;
    Ok(Key(out))
}

fn change(root: HKEY, key: &str, make: bool) -> Result<Key> {
    let (mut out, access) = (null_mut(), KEY_ALL_ACCESS | KEY_WOW64_64KEY);
    check(unsafe {
        match make {
            true => RegCreateKeyExW(root, wide(key).as_ptr(), 0, null(), REG_OPTION_NON_VOLATILE, access, null(), &mut out, null_mut()),
            false => RegOpenKeyExW(root, wide(key).as_ptr(), 0, access, &mut out),
        }
    })?;
    Ok(Key(out))
}

pub fn text(root: HKEY, key: &str, name: &str) -> Option<String> {
    texts(root, key).into_iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, text)| text)
}

/// All texts of a key: name and value.
pub fn texts(root: HKEY, key: &str) -> Vec<(String, String)> {
    let Ok(key) = open(root, key) else { return Vec::new() };
    let mut out = Vec::new();
    for i in 0.. {
        let (mut name, mut data) = ([0u16; 512], [0u16; 2048]);
        let (mut length, mut size, mut kind) = (name.len() as u32, size_of_val(&data) as u32, 0);
        match unsafe { RegEnumValueW(key.0, i, name.as_mut_ptr(), &mut length, null(), &mut kind, data.as_mut_ptr().cast(), &mut size) } {
            0 if kind == REG_SZ => {
                let text = String::from_utf16_lossy(&data[..size as usize / 2]);
                out.push((String::from_utf16_lossy(&name[..length as usize]), text.trim_end_matches('\0').to_string()));
            }
            0 | ERROR_MORE_DATA => {} // something else, or longer than anything we look for
            _ => break,
        }
    }
    out
}

fn set(root: HKEY, key: &str, name: &str, kind: u32, data: &[u8]) -> Result<()> {
    let key = change(root, key, true)?;
    check(unsafe { RegSetValueExW(key.0, wide(name).as_ptr(), 0, kind, data.as_ptr(), data.len() as u32) })
}

pub fn set_text(root: HKEY, key: &str, name: &str, value: &str) -> Result<()> {
    set(root, key, name, REG_SZ, &wide(value).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>())
}

pub fn set_number(root: HKEY, key: &str, name: &str, value: u32) -> Result<()> {
    set(root, key, name, REG_DWORD, &value.to_le_bytes())
}

pub fn remove_value(root: HKEY, key: &str, name: &str) -> Result<()> {
    gone(change(root, key, false).and_then(|key| check(unsafe { RegDeleteValueW(key.0, wide(name).as_ptr()) })))
}

/// With everything below it.
pub fn remove_key(root: HKEY, key: &str) -> Result<()> {
    let (above, last) = key.rsplit_once('\\').unwrap_or(("", key));
    gone(change(root, above, false).and_then(|above| check(unsafe { RegDeleteTreeW(above.0, wide(last).as_ptr()) })))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// A root key of its own for each test, gone at the end.
    pub struct Root {
        name: String,
        pub key: HKEY,
    }

    impl Root {
        pub fn new() -> Root {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(r"Software\AvrojoyTest-{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed));
            let key = change(HKEY_CURRENT_USER, &name, true).unwrap();
            Root { name, key: std::mem::ManuallyDrop::new(key).0 }
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.key) };
            let _ = remove_key(HKEY_CURRENT_USER, &self.name);
        }
    }

    #[test]
    fn values_come_and_go() {
        let root = Root::new();
        assert_eq!((text(root.key, r"A\B", "x"), texts(root.key, r"A\B")), (None, vec![]));
        remove_value(root.key, r"A\B", "x").unwrap();
        remove_key(root.key, r"A\B").unwrap();
        set_text(root.key, r"A\B", "x", r"C:\আমার & ঘর").unwrap();
        set_text(root.key, r"A\B", "", "").unwrap();
        set_number(root.key, r"A\B", "n", 7).unwrap();
        assert_eq!(text(root.key, r"A\B", "X").as_deref(), Some(r"C:\আমার & ঘর"));
        assert_eq!(texts(root.key, r"A\B"), [("x", r"C:\আমার & ঘর"), ("", "")].map(|(a, b)| (a.to_string(), b.to_string())));
        remove_value(root.key, r"A\B", "x").unwrap();
        assert_eq!(text(root.key, r"A\B", "x"), None);
        remove_key(root.key, "A").unwrap();
        assert!(texts(root.key, r"A\B").is_empty() && open(root.key, "A").is_err());
    }
}
