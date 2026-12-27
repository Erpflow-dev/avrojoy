//! Puts `app.manifest` (sharp drawing on every screen, current-looking controls) and the icon into avrojoy.exe.

use std::path::Path;

fn main() {
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rerun-if-changed=app.manifest");
    println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{}", Path::new(&here).join("app.manifest").display());

    println!("cargo::rerun-if-changed=../assets/avrojoy.ico");
    let res = Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.res");
    std::fs::write(&res, icon_resource(&std::fs::read("../assets/avrojoy.ico").unwrap())).unwrap();
    println!("cargo::rustc-link-arg-bins={}", res.display());
}

/// An .ico file as the resource file that the linker reads: every picture on its own, then a list of them
/// with the number 1. Saves a resource compiler, which not every PC has.
fn icon_resource(ico: &[u8]) -> Vec<u8> {
    const PICTURE: u16 = 3;
    const LIST: u16 = 14;
    let add = |out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]| {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(32u32.to_le_bytes()); // size of this head
        for n in [0xFFFF, kind, 0xFFFF, id, 0, 0, 0x1010, 0, 0, 0, 0, 0] {
            out.extend(n.to_le_bytes());
        }
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    };
    let mut out = Vec::new();
    add(&mut out, 0, 0, &[]); // every resource file starts with an empty one
    let mut list = ico[..6].to_vec();
    for (i, entry) in ico[6..].chunks(16).take(ico[4] as usize).enumerate() {
        let number = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
        let id = i as u16 + 1;
        add(&mut out, PICTURE, id, &ico[number(12)..][..number(8)]);
        list.extend(&entry[..12]);
        list.extend(id.to_le_bytes());
    }
    add(&mut out, LIST, 1, &list);
    out
}
