//! Looks for a newer Avrojoy on GitHub and gets it, only when the person presses the button.

use crate::install::compare;
use crate::{pack, win};
use std::cmp::Ordering;
use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{self, AtomicU64};
use windows_sys::Win32::Networking::WinHttp::*;

const LIST: &str = "/repos/Erpflow-dev/avrojoy/releases";
const FILES: &str = "/Erpflow-dev/avrojoy/releases/download/";
/// The 32-bit program is the one for Windows 7.
const FILE: &str = if cfg!(target_pointer_width = "64") { "AvrojoySetup.exe" } else { "AvrojoySetup-Windows7.exe" };

#[derive(Clone, Debug, PartialEq)]
pub struct Newer {
    pub version: String,
    pub size: u64,
    path: String,
}

/// Is there a version newer than `own`?
pub fn look(own: &str) -> Result<Option<Newer>, String> {
    let mut list = Vec::new();
    get("api.github.com", LIST, |part| {
        list.extend_from_slice(part);
        if list.len() < 8 << 20 { Ok(()) } else { Err("GitHub's answer is too long.".to_string()) }
    })?;
    newer(&list, own)
}

/// Gets the Setup file. `done` counts its bytes.
pub fn fetch(newer: &Newer, done: &AtomicU64) -> Result<PathBuf, String> {
    let path = file();
    let work = || {
        let say = |e: std::io::Error| format!("The new Setup file could not be saved: {e}");
        let mut file = create(&path).map_err(say)?;
        get("github.com", &newer.path, |part| {
            file.write_all(part).map_err(say)?;
            let all = done.fetch_add(part.len() as u64, atomic::Ordering::Relaxed) + part.len() as u64;
            if all <= newer.size { Ok(()) } else { Err(BROKEN.to_string()) }
        })
    };
    work().and_then(|()| {
        let whole = done.load(atomic::Ordering::Relaxed) == newer.size && pack::attached(&path).is_some();
        if whole { Ok(path.clone()) } else { Err(BROKEN.to_string()) }
    })
    .inspect_err(|_| clean())
}

const BROKEN: &str = "The new Setup file did not arrive whole. Try again.";

/// The name is ours alone, so that `clean` takes away no other file.
fn file() -> PathBuf {
    std::env::temp_dir().join("Avrojoy update.exe")
}

/// Nobody else may write or delete the file while it is coming, also not `clean` in a second window.
fn create(path: &Path) -> std::io::Result<File> {
    const ONLY_READ: u32 = 1;
    File::options().write(true).create(true).truncate(true).share_mode(ONLY_READ).open(path)
}

/// Takes away the Setup file of the last update. One that still runs stays.
pub fn clean() {
    let _ = std::fs::remove_file(file());
}

/// The newest release in GitHub's list that has our file and is newer than `own`. Err: this is not such a list.
fn newer(list: &[u8], own: &str) -> Result<Option<Newer>, String> {
    let list: serde_json::Value = serde_json::from_slice(list).unwrap_or_default();
    let releases = list.as_array().ok_or("GitHub gave an answer that Avrojoy does not understand. Try again later.")?;
    let ours = releases.iter().filter_map(|release| {
        let version = release["tag_name"].as_str()?.trim_start_matches('v').to_string();
        let file = release["assets"].as_array()?.iter().find(|f| f["name"] == FILE)?;
        let path = file["browser_download_url"].as_str()?.strip_prefix("https://github.com")?;
        path.starts_with(FILES).then_some(Newer { version, size: file["size"].as_u64()?, path: path.to_string() })
    });
    let newest = ours.max_by(|a, b| compare(&a.version, &b.version));
    Ok(newest.filter(|n| compare(&n.version, own) == Ordering::Greater))
}

/// Closes itself.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Result<Handle, String> {
        if handle.is_null() { Err(NO_ANSWER.to_string()) } else { Ok(Handle(handle)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

const NO_ANSWER: &str = "GitHub does not answer. Check the internet connection and try again.";

/// Reads a page with https and gives it on in parts. Windows follows GitHub to the server that has the file.
fn get(host: &str, path: &str, mut each: impl FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let must = |done: i32| if done == 0 { Err(NO_ANSWER.to_string()) } else { Ok(()) };
    let (name, host, path, verb) = (win::wide("Avrojoy"), win::wide(host), win::wide(path), win::wide("GET"));
    unsafe {
        // Windows 7 does not know the first way to find a proxy, and has to be told to use TLS 1.2.
        let open = |proxy| WinHttpOpen(name.as_ptr(), proxy, null(), null(), 0);
        let session = Handle::new(open(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY)).or_else(|_| Handle::new(open(WINHTTP_ACCESS_TYPE_DEFAULT_PROXY)))?;
        if win::build() < 9600 {
            let tls = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            WinHttpSetOption(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, (&raw const tls).cast(), 4);
        }
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 20_000, 20_000);
        let server = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(server.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        must(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        must(WinHttpReceiveResponse(request.0, null_mut()))?;
        let (mut status, mut size) = (0u32, 4u32);
        let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        must(WinHttpQueryHeaders(request.0, what, null(), (&raw mut status).cast(), &mut size, null_mut()))?;
        if status != 200 {
            return Err(format!("GitHub cannot answer now ({status}). Try again later."));
        }
        let mut part = vec![0u8; 64 << 10];
        loop {
            let mut read = 0;
            must(WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read))?;
            if read == 0 {
                return Ok(());
            }
            each(&part[..read as usize])?;
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    impl Newer {
        pub fn test(version: &str) -> Newer {
            Newer { version: version.to_string(), size: 1, path: String::new() }
        }
    }

    /// A release as GitHub describes it, with only what we read.
    fn release(tag: &str, file: &str, size: u64) -> String {
        let url = format!("https://github.com/Erpflow-dev/avrojoy/releases/download/{tag}/{file}");
        format!(r#"{{"tag_name":"{tag}","prerelease":true,"assets":[{{"name":"other.txt","size":1,"browser_download_url":"x"}},{{"name":"{file}","size":{size},"browser_download_url":"{url}"}}]}}"#)
    }

    fn look(releases: &[String], own: &str) -> Option<(String, u64)> {
        newer(format!("[{}]", releases.join(",")).as_bytes(), own).unwrap().map(|n| (n.version, n.size))
    }

    #[test]
    fn finds_the_newest_release() {
        let all = [release("v0.9.0", FILE, 9), release("v0.10.0", FILE, 10), release("v0.2.0", FILE, 2)];
        assert_eq!(look(&all, "0.2.0"), Some(("0.10.0".into(), 10)), "10 is more than 9");
        assert_eq!(look(&all, "0.10.0"), None);
        assert_eq!(look(&all, "1.0.0"), None, "never back to an older one");
        assert_eq!(look(&[], "0.2.0"), None);
    }

    #[test]
    fn passes_over_a_release_without_our_file() {
        let all = [release("phone-v3.0", "avrojoy.apk", 5), release("v0.3.0", "source.zip", 5), release("v0.2.5", FILE, 7)];
        assert_eq!(look(&all, "0.2.0"), Some(("0.2.5".into(), 7)));
    }

    #[test]
    fn takes_files_only_from_our_own_page() {
        let foreign = release("v9.0.0", FILE, 5).replace("github.com/Erpflow-dev", "example.com/Erpflow-dev");
        assert_eq!(look(&[foreign], "0.2.0"), None);
    }

    /// Settings opened a second time cleans up, but not while the first one still gets the file.
    #[test]
    fn a_file_that_is_still_coming_cannot_be_deleted() {
        let path = std::env::temp_dir().join(format!("avrojoy-coming-{}", std::process::id()));
        let file = create(&path).unwrap();
        let deleted = std::fs::remove_file(&path).is_ok();
        drop(file);
        assert!(!deleted);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn an_odd_answer_is_an_error() {
        for odd in ["", "<html>", r#"{"message":"API rate limit exceeded"}"#] {
            assert!(newer(odd.as_bytes(), "0.2.0").is_err(), "{odd}");
        }
    }

    /// Reads the real page and gets the real file. By hand: `cargo test -p avrojoy -- --ignored from_github`
    #[test]
    #[ignore = "needs the internet"]
    fn from_github() {
        let newer = super::look("0.0.1").unwrap().expect("there is a release");
        assert_eq!(super::look("999.0.0").unwrap(), None);
        let done = std::sync::atomic::AtomicU64::new(0);
        let file = fetch(&newer, &done).unwrap();
        assert_eq!(done.into_inner(), newer.size);
        assert!(crate::pack::attached(&file).is_some());
        std::fs::remove_file(file).unwrap();
    }
}
