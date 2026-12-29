//! Embeds the icons into Windows programs. It writes the compiled resource file (`.res`) itself,
//! so that the build needs neither a resource compiler nor a dependency.

use std::path::{Path, PathBuf};
use std::{env, fs};

/// The icon groups by resource ID. Explorer shows the one with the lowest ID for the program. The
/// paths are written so that they also hold for `gesto-settings`, which uses this script too.
const ICONS: [(u16, &str); 2] = [
    (1, "../gesto/icons/gesto.ico"),
    (2, "../gesto/icons/gesto-paused.ico"),
];

/// Resource type of one image.
const RT_ICON: u16 = 3;
/// Resource type of the list of images that belong together.
const RT_GROUP_ICON: u16 = 14;
/// `MOVEABLE | DISCARDABLE`, as resource compilers set it for images.
const IMAGE_FLAGS: u16 = 0x1010;
/// `MOVEABLE | PURE | DISCARDABLE`, as resource compilers set it for groups.
const GROUP_FLAGS: u16 = 0x1030;
/// English (United States). The icons do not depend on the language.
const LANGUAGE: u16 = 0x0409;
/// Length of an entry header whose type and name are numbers.
const HEADER_SIZE: u32 = 32;
/// Length of the header of an `.ico` file and of each entry of its directory.
const ICO_HEADER: usize = 6;
const ICO_ENTRY: usize = 16;

fn main() -> Result<(), String> {
    println!("cargo::rerun-if-changed=../gesto/build.rs");
    for (_, path) in ICONS {
        println!("cargo::rerun-if-changed={path}");
    }
    let target = |name| env::var(name).map_err(|error| format!("{name}: {error}"));
    // Only the linker of Microsoft takes a `.res` file.
    if target("CARGO_CFG_TARGET_OS")? != "windows" || target("CARGO_CFG_TARGET_ENV")? != "msvc" {
        return Ok(());
    }

    let mut resources = Vec::new();
    // A compiled resource file begins with an empty entry of type and name 0.
    push_entry(&mut resources, 0, 0, 0, 0, &[])?;
    // Images of all groups share one range of IDs.
    let mut next_image = 1;
    for (group, path) in ICONS {
        let ico = fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        push_icon(&mut resources, group, &mut next_image, &ico)
            .map_err(|error| format!("{path} is not a usable icon file: {error}"))?;
    }

    let out = PathBuf::from(target("OUT_DIR")?).join("icons.res");
    write(&out, &resources)?;
    println!("cargo::rustc-link-arg={}", out.display());
    Ok(())
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    fs::write(path, data).map_err(|error| format!("{}: {error}", path.display()))
}

/// Appends the images of an `.ico` file and the group that lists them.
fn push_icon(
    resources: &mut Vec<u8>,
    group: u16,
    next_image: &mut u16,
    ico: &[u8],
) -> Result<(), String> {
    let header = ico.get(..ICO_HEADER).ok_or("it is shorter than a header")?;
    let count = u16::from_le_bytes([header[4], header[5]]);
    if header[..4] != [0, 0, 1, 0] || count == 0 {
        return Err("the header does not announce any icon".to_owned());
    }
    let directory = ico
        .get(ICO_HEADER..ICO_HEADER + ICO_ENTRY * usize::from(count))
        .ok_or("the directory is cut off")?;

    // The group has the header of the file, and its entries end with the ID of the image where
    // the file has the position.
    let mut list = header.to_vec();
    for entry in directory.as_chunks::<ICO_ENTRY>().0 {
        let length = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let start = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let image = start
            .checked_add(length)
            .and_then(|end| ico.get(start..end))
            .filter(|image| !image.is_empty())
            .ok_or("an image lies outside the file")?;
        push_entry(
            resources,
            RT_ICON,
            *next_image,
            IMAGE_FLAGS,
            LANGUAGE,
            image,
        )?;
        list.extend_from_slice(&entry[..12]);
        list.extend_from_slice(&next_image.to_le_bytes());
        *next_image += 1;
    }
    push_entry(
        resources,
        RT_GROUP_ICON,
        group,
        GROUP_FLAGS,
        LANGUAGE,
        &list,
    )
}

/// Appends one resource: header, data, and zeros up to the next multiple of four bytes.
fn push_entry(
    resources: &mut Vec<u8>,
    kind: u16,
    name: u16,
    flags: u16,
    language: u16,
    data: &[u8],
) -> Result<(), String> {
    let length = u32::try_from(data.len()).map_err(|error| error.to_string())?;
    resources.extend_from_slice(&length.to_le_bytes());
    resources.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    // 0xFFFF says that a number follows instead of a name.
    for number in [0xFFFF, kind, 0xFFFF, name] {
        resources.extend_from_slice(&u16::to_le_bytes(number));
    }
    // Data version.
    resources.extend_from_slice(&0_u32.to_le_bytes());
    resources.extend_from_slice(&flags.to_le_bytes());
    resources.extend_from_slice(&language.to_le_bytes());
    // Version and characteristics.
    resources.extend_from_slice(&[0; 8]);
    resources.extend_from_slice(data);
    resources.resize(resources.len().next_multiple_of(4), 0);
    Ok(())
}
