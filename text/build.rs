//! Sets `cfg(bijoy)` when the Bijoy layout files are present; they are not part of the public repo.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(bijoy)");
    println!("cargo::rerun-if-changed=layouts");
    if std::path::Path::new("layouts/01 Bijoy Classic.xml").exists() {
        println!("cargo::rustc-cfg=bijoy");
    }
}
