//! The icons that `build.rs` embeds. Only Windows programs carry resources.

#![cfg(windows)]

use windows::Win32::System::LibraryLoader::{
    FindResourceW, GetModuleHandleW, LoadResource, LockResource, SizeofResource,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, RT_GROUP_ICON,
};
use windows::core::PCWSTR;

const ACTIVE: u16 = 1;
const PAUSED: u16 = 2;

/// A numeric resource ID in the form Windows takes it.
fn resource(id: u16) -> PCWSTR {
    PCWSTR(usize::from(id) as *const u16)
}

/// The edge lengths that the directory of an icon group lists. `LoadImageW` scales whatever it
/// finds, so loading alone would not show that a size is there.
fn sizes(id: u16) -> Vec<u32> {
    // SAFETY: Without a name it returns the handle of the running program.
    let module = unsafe { GetModuleHandleW(None) }.expect("the program has a handle");
    // SAFETY: Both arguments are numeric IDs.
    let found = unsafe { FindResourceW(Some(module), resource(id), RT_GROUP_ICON) };
    assert!(!found.is_invalid(), "no icon group {id}");
    // SAFETY: The resource was found in this module.
    let loaded = unsafe { LoadResource(Some(module), found) }.expect("the group loads");
    // SAFETY: The resource was found in this module.
    let length = unsafe { SizeofResource(Some(module), found) } as usize;
    // SAFETY: The handle belongs to a loaded resource.
    let data = unsafe { LockResource(loaded) }.cast::<u8>();
    assert!(!data.is_null());
    // SAFETY: The resource is `length` bytes long and stays loaded as long as the program.
    let group = unsafe { std::slice::from_raw_parts(data, length) };
    // Six bytes of header, then 14 per image, which begin with the width. 0 stands for 256.
    let count = usize::from(u16::from_le_bytes([group[4], group[5]]));
    assert_eq!(length, 6 + 14 * count);
    group[6..]
        .as_chunks::<14>()
        .0
        .iter()
        .map(|entry| match entry[0] {
            0 => 256,
            width => u32::from(width),
        })
        .collect()
}

fn loads(id: u16, size: u32) {
    // SAFETY: Without a name it returns the handle of the running program.
    let module = unsafe { GetModuleHandleW(None) }.expect("the program has a handle");
    let edge = size as i32;
    // SAFETY: The name is a numeric ID.
    let icon = unsafe {
        LoadImageW(
            Some(module.into()),
            resource(id),
            IMAGE_ICON,
            edge,
            edge,
            LR_DEFAULTCOLOR,
        )
    }
    .unwrap_or_else(|error| panic!("icon {id} at {size}: {error}"));
    // SAFETY: The icon was loaded without sharing and is destroyed only here.
    unsafe { DestroyIcon(HICON(icon.0)) }.expect("the icon is destroyed");
}

#[test]
fn the_active_icon_has_every_size() {
    assert_eq!(sizes(ACTIVE), [16, 20, 24, 32, 40, 48, 256]);
    for size in sizes(ACTIVE) {
        loads(ACTIVE, size);
    }
}

#[test]
fn the_paused_icon_has_every_tray_size() {
    assert_eq!(sizes(PAUSED), [16, 20, 24, 32, 40, 48]);
    for size in sizes(PAUSED) {
        loads(PAUSED, size);
    }
}
