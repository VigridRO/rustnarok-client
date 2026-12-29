//! Puts the icon in the Windows exe, for Explorer, the taskbar and shortcuts: assets/vigrid.ico as a compiled resource
//! file, which the linker (MSVC's, or LLVM's) takes as it is, so no resource compiler is needed.

use std::path::Path;

const ICON: &str = "assets/vigrid.ico";
/// The resource types: one picture, and the group that lists them.
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = std::fs::read(ICON).expect(ICON);
    let file = Path::new(&std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("icon.res");
    std::fs::write(&file, resources(&icon)).expect("icon.res");
    println!("cargo:rustc-link-arg-bins={}", file.display());
}

/// An .ico's pictures and their group as a .res file. The .ico lists each picture in 16 bytes, the last 8 its length and
/// place in the file; the group has the same list with the picture's resource number for its place.
fn resources(icon: &[u8]) -> Vec<u8> {
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let number = |at: usize| u32::from_le_bytes(icon[at..at + 4].try_into().unwrap()) as usize;
    // A .res file starts with an empty resource.
    let mut file = resource(0, 0, &[]);
    let mut group = icon[..6].to_vec();
    for picture in 1..=count {
        let entry = 6 + usize::from(picture - 1) * 16;
        let (length, start) = (number(entry + 8), number(entry + 12));
        file.extend(resource(RT_ICON, picture, &icon[start..start + length]));
        group.extend(&icon[entry..entry + 12]);
        group.extend(picture.to_le_bytes());
    }
    file.extend(resource(RT_GROUP_ICON, 1, &group));
    file
}

/// One resource: its lengths, its type and name (each a number after 0xFFFF), 16 bytes of version, flags and language,
/// and its data up to a multiple of 4.
fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(32u32.to_le_bytes());
    for value in [0xFFFF, kind, 0xFFFF, name] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([0; 16]);
    bytes.extend(data);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}
