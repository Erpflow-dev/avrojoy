//! Puts `app.manifest` (sharp drawing on every screen, current-looking controls), the icon and the version into
//! avrojoy.exe.

use std::path::Path;

fn main() {
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rerun-if-changed=app.manifest");
    println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{}", Path::new(&here).join("app.manifest").display());

    println!("cargo::rerun-if-changed=../assets/avrojoy.ico");
    let res = Path::new(&std::env::var("OUT_DIR").unwrap()).join("avrojoy.res");
    std::fs::write(&res, resources(&std::fs::read("../assets/avrojoy.ico").unwrap())).unwrap();
    println!("cargo::rustc-link-arg-bins={}", res.display());
}

/// The resource file that the linker reads. The icon: every picture on its own, then a list of them with the
/// number 1. Then the version. Saves a resource compiler, which not every PC has.
fn resources(ico: &[u8]) -> Vec<u8> {
    const PICTURE: u16 = 3;
    const LIST: u16 = 14;
    const VERSION: u16 = 16;
    let add = |out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]| {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(32u32.to_le_bytes()); // size of this head
        for n in [0xFFFF, kind, 0xFFFF, id, 0, 0, 0x1010, 0x0409, 0, 0, 0, 0] {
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
    add(&mut out, VERSION, 1, &version());
    out
}

/// What Windows shows under Properties > Details, and Task Manager as the name.
fn version() -> Vec<u8> {
    /// One part: its length, the length of its value, is it text, its name, the value, the parts in it.
    fn part(name: &str, value: &[u8], text: bool, inside: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0; 2];
        out.extend((if text { value.len() / 2 } else { value.len() } as u16).to_le_bytes());
        out.extend((text as u16).to_le_bytes());
        out.extend(letters(name));
        for more in [value].into_iter().chain(inside.iter().map(Vec::as_slice)) {
            out.resize(out.len().next_multiple_of(4), 0);
            out.extend(more);
        }
        let length = out.len() as u16;
        out[..2].copy_from_slice(&length.to_le_bytes());
        out
    }
    fn letters(text: &str) -> Vec<u8> {
        text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let n: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
    let number = [n[0] << 16 | n[1], n[2] << 16];
    // The mark, the shape of this list, the file and the product, no flags, for Windows, a program.
    let fixed = [0xFEEF04BD, 0x10000, number[0], number[1], number[0], number[1], 0x3F, 0, 0x40004, 1, 0, 0, 0];
    let fixed: Vec<u8> = fixed.into_iter().flat_map(u32::to_le_bytes).collect();
    let texts = [
        ("CompanyName", "Avrojoy"),
        ("FileDescription", "Avrojoy"),
        ("FileVersion", &version),
        ("LegalCopyright", "Free for non-commercial use"),
        ("OriginalFilename", "avrojoy.exe"),
        ("ProductName", "Avrojoy"),
        ("ProductVersion", &version),
    ];
    let texts: Vec<Vec<u8>> = texts.iter().map(|(name, text)| part(name, &letters(text), true, &[])).collect();
    // English, in UTF-16.
    let texts = part("StringFileInfo", &[], true, &[part("040904B0", &[], true, &texts)]);
    let language = part("VarFileInfo", &[], true, &[part("Translation", &[0x09, 0x04, 0xB0, 0x04], false, &[])]);
    part("VS_VERSION_INFO", &fixed, false, &[texts, language])
}
