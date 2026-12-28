//! Embeds `app.manifest` into the program: common controls version 6 and per-monitor DPI
//! awareness. The resource file is written here, as the Gesto build does, so that the build needs
//! neither a resource compiler nor a dependency.

use std::path::PathBuf;
use std::{env, fs};

/// Resource type of a side-by-side manifest.
const RT_MANIFEST: u16 = 24;
/// English (United States). The manifest does not depend on the language.
const LANGUAGE: u16 = 0x0409;
/// Length of an entry header whose type and name are numbers.
const HEADER_SIZE: u32 = 32;

fn main() -> Result<(), String> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=app.manifest");
    let target = |name| env::var(name).map_err(|error| format!("{name}: {error}"));
    // Only the linker of Microsoft takes a `.res` file.
    if target("CARGO_CFG_TARGET_OS")? != "windows" || target("CARGO_CFG_TARGET_ENV")? != "msvc" {
        return Ok(());
    }

    let manifest = fs::read("app.manifest").map_err(|error| format!("app.manifest: {error}"))?;
    let mut resources = Vec::new();
    // A compiled resource file begins with an empty entry of type and name 0.
    push_entry(&mut resources, 0, 0, 0, &[]);
    push_entry(&mut resources, RT_MANIFEST, 1, LANGUAGE, &manifest);

    let out = PathBuf::from(target("OUT_DIR")?).join("manifest.res");
    fs::write(&out, &resources).map_err(|error| format!("{}: {error}", out.display()))?;
    println!("cargo::rustc-link-arg={}", out.display());
    Ok(())
}

/// Appends one resource with a numeric type and name, padded to a multiple of four bytes.
fn push_entry(resources: &mut Vec<u8>, kind: u16, name: u16, language: u16, data: &[u8]) {
    let length = data.len() as u32;
    resources.extend_from_slice(&length.to_le_bytes());
    resources.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    // 0xFFFF says that a number follows instead of a name.
    for number in [0xFFFF, kind, 0xFFFF, name] {
        resources.extend_from_slice(&number.to_le_bytes());
    }
    // Data version, memory flags, language, version and characteristics.
    resources.extend_from_slice(&0_u32.to_le_bytes());
    resources.extend_from_slice(&0x0030_u16.to_le_bytes());
    resources.extend_from_slice(&language.to_le_bytes());
    resources.extend_from_slice(&[0; 8]);
    resources.extend_from_slice(data);
    resources.resize(resources.len().next_multiple_of(4), 0);
}
