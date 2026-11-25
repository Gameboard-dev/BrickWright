//! Puts the program's icon inside the Windows program file.
//!
//! The window's icon is set when the window opens, but File Explorer and a
//! pinned taskbar button show the icon stored in the `.exe` itself, as a
//! resource. This writes that resource from the same two pictures the
//! window uses (`assets/icon-32.png` and `assets/icon-256.png`) and hands
//! it to the linker. It is done here, in a few lines, because the usual way
//! needs the Windows SDK's resource compiler to be found and run, and the
//! crates that do that bring more to compile than this file.
//!
//! A compiled resource file is a list of resources, each a header and its
//! bytes. An icon is one `RT_ICON` resource per picture, and one
//! `RT_GROUP_ICON` resource that lists them with their sizes. Windows takes
//! PNG pictures in icons as they are.
//! https://learn.microsoft.com/en-us/windows/win32/menurc/resourceheader
//! https://learn.microsoft.com/en-us/windows/win32/menurc/newheader
//! https://learn.microsoft.com/en-us/windows/win32/menurc/resdir

use std::path::Path;

/// The kinds of resource used, by Windows' numbers.
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

/// The pictures: file, and the side in pixels as an icon directory writes
/// it, where 0 stands for 256.
const PICTURES: [(&str, u8); 2] = [("assets/icon-32.png", 32), ("assets/icon-256.png", 0)];

/// One resource: its header, then its bytes, padded to a multiple of four.
fn resource(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    // The header's own size: with a kind and a name that are both numbers,
    // it is always 32 bytes.
    out.extend(32u32.to_le_bytes());
    // 0xFFFF says that a number follows and not a name in letters.
    for id in [kind, name] {
        out.extend(0xFFFFu16.to_le_bytes());
        out.extend(id.to_le_bytes());
    }
    // The data version, the memory flags, the language, the version and
    // the characteristics: all left at zero, which means "any".
    out.extend([0u8; 16]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn main() {
    for (file, _) in PICTURES {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    // Only Microsoft's linker takes a resource file as it is. Other
    // systems have no icons in their program files.
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let mut out = Vec::new();
    // A resource file begins with one empty resource.
    resource(&mut out, 0, 0, &[]);
    // The group: a header saying "icons" (1) and how many, then one entry
    // for each picture.
    let mut group = Vec::new();
    for word in [0u16, 1, PICTURES.len() as u16] {
        group.extend(word.to_le_bytes());
    }
    for (number, (file, side)) in PICTURES.iter().enumerate() {
        let png = std::fs::read(file).unwrap_or_else(|e| panic!("{file} could not be read: {e}"));
        let id = number as u16 + 1;
        // Width, height, colours in a palette (none), reserved.
        group.extend([*side, *side, 0, 0]);
        // Colour planes, bits a pixel, the picture's bytes, its resource.
        group.extend(1u16.to_le_bytes());
        group.extend(32u16.to_le_bytes());
        group.extend((png.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
        resource(&mut out, RT_ICON, id, &png);
    }
    // Explorer shows the group with the lowest number.
    resource(&mut out, RT_GROUP_ICON, 1, &group);
    let path = Path::new(&var("OUT_DIR")).join("icon.res");
    std::fs::write(&path, out)
        .unwrap_or_else(|e| panic!("{} could not be written: {e}", path.display()));
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
