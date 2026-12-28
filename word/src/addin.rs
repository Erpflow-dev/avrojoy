//! The part that Word loads: how it finds the add-on, and what its ribbon calls.
#![allow(non_snake_case)] // names given by Office

use crate::obj::{self, Obj, string};
use crate::{commands, fonts, window};
use avrojoy_text::codes::Kind;
use std::cell::{OnceCell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::panic::{AssertUnwindSafe, catch_unwind};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, DISP_E_MEMBERNOTFOUND, DISP_E_UNKNOWNNAME, E_FAIL, E_NOTIMPL, E_POINTER, HWND, S_FALSE, S_OK};
use windows::Win32::System::Com::{
    DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, IClassFactory, IClassFactory_Impl, IConnectionPoint, IConnectionPointContainer, IDispatch, IDispatch_Impl, IDispatch_Vtbl, ITypeInfo, SAFEARRAY,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::{BOOL, BSTR, GUID, HRESULT, HSTRING, IUnknown, IUnknownImpl, Interface, PCWSTR, Ref, Result, implement, interface};

const CLASS: GUID = GUID::from_u128(0xa993c909_d67a_4bc8_a201_fe08beaabb63);
const NAME: &str = "Avrojoy.Word";

#[interface("B65AD801-ABAF-11D0-BB8B-00A0C90F2744")]
unsafe trait IDTExtensibility2: IDispatch {
    fn OnConnection(&self, app: *mut c_void, mode: i32, me: *mut c_void, custom: *mut *mut SAFEARRAY) -> HRESULT;
    fn OnDisconnection(&self, mode: i32, custom: *mut *mut SAFEARRAY) -> HRESULT;
    fn OnAddInsUpdate(&self, custom: *mut *mut SAFEARRAY) -> HRESULT;
    fn OnStartupComplete(&self, custom: *mut *mut SAFEARRAY) -> HRESULT;
    fn OnBeginShutdown(&self, custom: *mut *mut SAFEARRAY) -> HRESULT;
}

#[interface("000C0396-0000-0000-C000-000000000046")]
unsafe trait IRibbonExtensibility: IDispatch {
    fn GetCustomUI(&self, id: *const u16, xml: *mut ManuallyDrop<BSTR>) -> HRESULT;
}

/// What Word tells about its files.
#[interface("00020A01-0000-0000-C000-000000000046")]
unsafe trait ApplicationEvents4: IDispatch {}

/// The number of `DocumentOpen` in it.
const DOCUMENT_OPEN: i32 = 4;

// Not agile: calls from other programs must arrive on the thread of Word that owns the document.
#[implement(IDTExtensibility2, IRibbonExtensibility, Agile = false)]
#[derive(Default)]
struct Addin {
    app: RefCell<Option<Obj>>,
    /// The fonts as the ribbon shows them: Word asks once, and later gives only a place in the list.
    fonts: [OnceCell<Vec<String>>; 2],
    /// Where Word tells about opened files, and the number to stop it.
    events: RefCell<Option<(IConnectionPoint, u32)>>,
}

/// What the ribbon and macros may call. The place in the list is the number Word gets for it.
const CALLS: [&str; 9] = ["Loaded", "Press", "Count", "Label", "Chosen", "Choose", "Run", "Opening", "SetOpening"];

impl Addin {
    fn call(&self, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
        let app = self.app.borrow().clone();
        let control = || args.first().and_then(|a| IDispatch::try_from(a).ok()).map(Obj).and_then(|c| c.text("Id").ok()).unwrap_or_default();
        let number = |i: usize| args.get(i).and_then(|a| i32::try_from(a).ok()).unwrap_or(0).max(0) as usize;
        let wanted = |id: &str| if id == "BijoyFont" { Kind::Bijoy } else { Kind::Unicode };
        let list = |wanted: Kind| self.fonts[(wanted == Kind::Bijoy) as usize].get_or_init(|| fonts::choices(wanted));
        Ok(match (name, app) {
            ("Press", Some(app)) => {
                tell(&app, commands::press(&app, &control(), true));
                VARIANT::default()
            }
            ("Choose", Some(app)) => {
                let wanted = wanted(&control());
                if let Some(font) = list(wanted).get(number(2)) {
                    tell(&app, commands::choose_font(&app, wanted, font, true));
                }
                VARIANT::default()
            }
            ("Count", _) => (list(wanted(&control())).len() as i32).into(),
            ("Label", _) => list(wanted(&control())).get(number(1)).map_or("", String::as_str).into(),
            ("Chosen", _) => {
                let wanted = wanted(&control());
                let chosen = fonts::chosen(wanted);
                (list(wanted).iter().position(|f| *f == chosen).unwrap_or(0) as i32).into()
            }
            ("Opening", _) => fonts::when_opened().into(),
            ("SetOpening", _) => {
                fonts::set_when_opened(args.get(1).is_some_and(|a| bool::try_from(a).unwrap_or(true)));
                VARIANT::default()
            }
            // For macros and tests: the same buttons without windows. Returns what would have been said.
            ("Run", Some(app)) => {
                let button = args.first().and_then(string).unwrap_or_default();
                let done = match button.split_once('=') {
                    Some((list @ ("BanglaFont" | "BijoyFont"), font)) => commands::choose_font(&app, wanted(list), font, false),
                    _ if button == "Fix" => commands::fix_ticked(&app),
                    _ if button == "Opened" => app.obj("ActiveDocument").and_then(|doc| commands::opened(&app, &doc, false)),
                    _ => commands::press(&app, &button, false),
                };
                done.unwrap_or_else(|e| format!("Error: {}", e.0)).as_str().into()
            }
            _ => VARIANT::default(),
        })
    }
}

/// One line goes to Word's status bar, more into a window.
fn tell(app: &Obj, done: obj::Result<String>) {
    match done {
        Ok(text) if text.is_empty() => {}
        Ok(text) if text.contains('\n') || !text.contains("Ctrl+Z") => window::say(&text),
        Ok(text) => drop(app.put("StatusBar", text.as_str())),
        Err(e) => window::say(&format!("Word could not do this.\n\n{}", e.0)),
    }
}

thread_local! {
    /// Files that were opened just now.
    static OPENED: RefCell<Vec<Obj>> = const { RefCell::new(Vec::new()) };
}

/// Word is still busy with the file. A moment later it is on the screen, and a question can stand in front of it.
fn look_soon(doc: Obj) {
    OPENED.with_borrow_mut(|docs| docs.push(doc));
    unsafe { SetTimer(None, 0, 500, Some(look)) };
}

unsafe extern "system" fn look(_: HWND, _: u32, timer: usize, _: u32) {
    let _ = unsafe { KillTimer(None, timer) };
    let docs = OPENED.take();
    // A fault must never reach Word.
    let _ = catch_unwind(AssertUnwindSafe(|| docs.iter().for_each(look_at)));
}

fn look_at(doc: &Obj) {
    let on = |owner: &Obj, name: &str| owner.int(name).is_ok_and(|n| n != 0);
    let Ok(app) = doc.obj("Application") else { return };
    // Only for a person at the screen. A program that works with Word would wait for the answer for ever.
    let person = on(&app, "Visible") && on(&app, "DisplayAlerts") && doc.obj("ActiveWindow").is_ok_and(|w| on(&w, "Visible"));
    if person && fonts::when_opened() {
        tell(&app, commands::opened(&app, doc, true));
    }
}

#[implement(ApplicationEvents4, Agile = false)]
struct Events;

impl ApplicationEvents4_Impl for Events_Impl {}

impl IDispatch_Impl for Events_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> {
        Err(DISP_E_UNKNOWNNAME.into())
    }
    fn Invoke(&self, id: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, params: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        if id == DOCUMENT_OPEN
            && let Some(p) = unsafe { params.as_ref() }
            && p.cArgs == 1
            && let Ok(doc) = IDispatch::try_from(unsafe { &*p.rgvarg })
        {
            look_soon(Obj(doc));
        }
        Ok(())
    }
}

fn listen(app: &IDispatch) -> Result<(IConnectionPoint, u32)> {
    let events: ApplicationEvents4 = Events.into();
    unsafe {
        let point = app.cast::<IConnectionPointContainer>()?.FindConnectionPoint(&ApplicationEvents4::IID)?;
        let number = point.Advise(&events.cast::<IUnknown>()?)?;
        Ok((point, number))
    }
}

impl IDispatch_Impl for Addin_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(&self, _: *const GUID, names: *const PCWSTR, count: u32, _: u32, ids: *mut i32) -> Result<()> {
        if names.is_null() || ids.is_null() || count == 0 {
            return Err(E_POINTER.into());
        }
        let name = unsafe { (*names).to_string() }.unwrap_or_default();
        let Some(i) = CALLS.iter().position(|c| c.eq_ignore_ascii_case(&name)) else { return Err(DISP_E_UNKNOWNNAME.into()) };
        unsafe { *ids = i as i32 + 1 };
        Ok(())
    }
    fn Invoke(&self, id: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, params: *const DISPPARAMS, out: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        let Some(name) = usize::try_from(id - 1).ok().and_then(|i| CALLS.get(i)) else { return Err(DISP_E_MEMBERNOTFOUND.into()) };
        // A fault must never reach Word.
        let done = catch_unwind(AssertUnwindSafe(|| {
            let mut args: Vec<VARIANT> = Vec::new();
            if let Some(p) = unsafe { params.as_ref() }
                && p.cArgs > 0
            {
                args.extend(unsafe { std::slice::from_raw_parts(p.rgvarg, p.cArgs as usize) }.iter().rev().cloned());
            }
            self.call(name, &args)
        }));
        match done {
            Ok(value) => {
                let value = value?;
                if !out.is_null() {
                    unsafe { out.write(value) };
                }
                Ok(())
            }
            Err(_) => {
                if *name != "Run" {
                    window::say("Something went wrong inside Avrojoy. Word itself is fine.\n\nIf the document looks half changed, press Ctrl+Z once.");
                }
                Err(E_FAIL.into())
            }
        }
    }
}

impl IDTExtensibility2_Impl for Addin_Impl {
    unsafe fn OnConnection(&self, app: *mut c_void, _: i32, me: *mut c_void, _: *mut *mut SAFEARRAY) -> HRESULT {
        unsafe {
            *self.app.borrow_mut() = IDispatch::from_raw_borrowed(&app).map(|a| Obj(a.clone()));
            // Without it everything else still works.
            *self.events.borrow_mut() = IDispatch::from_raw_borrowed(&app).and_then(|a| listen(a).ok());
            if let (Some(entry), Ok(own)) = (IDispatch::from_raw_borrowed(&me), self.to_interface::<IDTExtensibility2>().cast::<IDispatch>()) {
                let _ = Obj(entry.clone()).put("Object", own);
            }
        }
        S_OK
    }
    unsafe fn OnDisconnection(&self, _: i32, _: *mut *mut SAFEARRAY) -> HRESULT {
        if let Some((point, number)) = self.events.take() {
            let _ = unsafe { point.Unadvise(number) };
        }
        OPENED.take();
        self.app.borrow_mut().take();
        S_OK
    }
    unsafe fn OnAddInsUpdate(&self, _: *mut *mut SAFEARRAY) -> HRESULT {
        S_OK
    }
    unsafe fn OnStartupComplete(&self, _: *mut *mut SAFEARRAY) -> HRESULT {
        S_OK
    }
    unsafe fn OnBeginShutdown(&self, _: *mut *mut SAFEARRAY) -> HRESULT {
        S_OK
    }
}

impl IRibbonExtensibility_Impl for Addin_Impl {
    unsafe fn GetCustomUI(&self, _: *const u16, xml: *mut ManuallyDrop<BSTR>) -> HRESULT {
        if xml.is_null() {
            return E_POINTER;
        }
        unsafe { xml.write(ManuallyDrop::new(BSTR::from(include_str!("ribbon.xml")))) };
        S_OK
    }
}

#[implement(IClassFactory, Agile = false)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, wanted: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let addin: IDTExtensibility2 = Addin::default().into();
        unsafe { addin.query(wanted, out).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn DllGetClassObject(class: *const GUID, wanted: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if class.is_null() || wanted.is_null() || out.is_null() {
        return E_POINTER;
    }
    if unsafe { *class } != CLASS {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory.into();
    unsafe { factory.query(wanted, out) }
}

/// Word keeps the add-on until it closes.
#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

fn keys() -> [String; 3] {
    [format!(r"Software\Classes\CLSID\{{{CLASS:?}}}"), format!(r"Software\Classes\{NAME}"), format!(r"Software\Microsoft\Office\Word\Addins\{NAME}")]
}

/// `regsvr32 avrojoy_word.dll`: tells Word about the add-on, for the current user only.
#[unsafe(no_mangle)]
extern "system" fn DllRegisterServer() -> HRESULT {
    let Some(path) = window::own_file().map(|p| p.display().to_string()) else { return E_FAIL };
    let [class, name, word] = keys();
    let texts = [
        (class.clone(), "", "Avrojoy for Word"),
        (format!(r"{class}\InprocServer32"), "", path.as_str()),
        (format!(r"{class}\InprocServer32"), "ThreadingModel", "Apartment"),
        (format!(r"{class}\ProgID"), "", NAME),
        (format!(r"{name}\CLSID"), "", &format!("{{{CLASS:?}}}")),
        (word.clone(), "FriendlyName", "Avrojoy"),
        (word.clone(), "Description", "Bijoy and Unicode Bangla in Word"),
    ];
    let set = |key: &str, name: &str, kind: u32, data: &[u8]| unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), kind, Some(data.as_ptr().cast()), data.len() as u32).to_hresult()
    };
    for (key, name, text) in &texts {
        let data: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        let done = set(key, name, REG_SZ.0, &data);
        if done.is_err() {
            return done;
        }
    }
    set(&word, "LoadBehavior", REG_DWORD.0, &3u32.to_le_bytes()) // load when Word starts
}

/// `regsvr32 /u avrojoy_word.dll`
#[unsafe(no_mangle)]
extern "system" fn DllUnregisterServer() -> HRESULT {
    for key in keys().iter().map(String::as_str).chain([fonts::SETTINGS]) {
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
    }
    S_OK
}
