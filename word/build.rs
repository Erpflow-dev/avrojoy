//! Windows 7 has no combase.dll. Only weak references need it, which Word never asks for,
//! so it is loaded when first used and not together with the add-on.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-cdylib-link-arg=/DELAYLOAD:combase.dll");
    println!("cargo::rustc-cdylib-link-arg=delayimp.lib");
}
