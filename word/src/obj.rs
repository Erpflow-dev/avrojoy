//! Calls Word by name, the way its own macros do. Works with every Word version from 2010.

use windows::Win32::System::Com::{DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO, IDispatch};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
use windows::core::{GUID, HSTRING, PCWSTR};

const ENGLISH: u32 = 0x409;

/// Why something did not work, in Word's words. The library's own error type needs Windows 8 to carry a text.
#[derive(Debug)]
pub struct Error(pub String);
pub type Result<T> = std::result::Result<T, Error>;

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Error(e.message())
    }
}

/// The text in a value, if it is one.
pub fn string(value: &VARIANT) -> Option<String> {
    let inner = unsafe { &value.Anonymous.Anonymous };
    (inner.vt == VT_BSTR).then(|| unsafe { &*inner.Anonymous.bstrVal }.to_string())
}

#[derive(Clone)]
pub struct Obj(pub IDispatch);

impl Obj {
    fn invoke(&self, name: &str, kind: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
        let wide = HSTRING::from(name);
        let mut id = 0;
        unsafe { self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(wide.as_ptr()), 1, ENGLISH, &mut id)? };
        let mut args: Vec<VARIANT> = args.iter().rev().cloned().collect();
        let mut value = DISPID_PROPERTYPUT;
        let mut params = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
        if kind == DISPATCH_PROPERTYPUT {
            params.rgdispidNamedArgs = &mut value;
            params.cNamedArgs = 1;
        }
        let (mut out, mut why) = (VARIANT::default(), EXCEPINFO::default());
        unsafe { self.0.Invoke(id, &GUID::zeroed(), ENGLISH, kind, &params, Some(&mut out), Some(&mut why), None) }.map_err(|e| {
            let text = std::mem::take(&mut *why.bstrDescription).to_string();
            let _ = (std::mem::take(&mut *why.bstrSource), std::mem::take(&mut *why.bstrHelpFile));
            Error(if text.is_empty() { format!("{name}: {}", e.message()) } else { text })
        })?;
        Ok(out)
    }
    pub fn call(&self, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, args)
    }
    pub fn put(&self, name: &str, value: impl Into<VARIANT>) -> Result<()> {
        self.invoke(name, DISPATCH_PROPERTYPUT, &[value.into()]).map(drop)
    }
    pub fn int(&self, name: &str) -> Result<i32> {
        Ok(i32::try_from(&self.call(name, &[])?)?)
    }
    pub fn text(&self, name: &str) -> Result<String> {
        string(&self.call(name, &[])?).ok_or_else(|| Error(format!("{name} is not a text.")))
    }
    pub fn obj(&self, name: &str) -> Result<Obj> {
        self.item(name, &[])
    }
    pub fn item(&self, name: &str, args: &[VARIANT]) -> Result<Obj> {
        Ok(Obj(IDispatch::try_from(&self.call(name, args)?)?))
    }
    /// Every member of a collection such as Styles. Members that Word refuses to give are left out.
    pub fn members(&self) -> impl Iterator<Item = Obj> {
        (1..=self.int("Count").unwrap_or(0)).filter_map(|i| self.item("Item", &[i.into()]).ok())
    }
}
