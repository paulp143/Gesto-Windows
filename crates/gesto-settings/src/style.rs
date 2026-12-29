//! Fonts and the program icon.

use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, IconData, RichText};

use crate::icon_file::largest_image;

/// Names of the font families besides the normal text.
const SEMIBOLD: &str = "semibold";
const ICONS: &str = "icons";

/// Loads the fonts of Windows. Nothing is embedded, which keeps the program small.
///
/// Without Segoe UI there is no text at all, so that is an error. The other two fonts fall back
/// to it.
pub fn install_fonts(ctx: &egui::Context) -> io::Result<()> {
    let windows = std::env::var_os("WINDIR").ok_or(io::ErrorKind::NotFound)?;
    let folder = Path::new(&windows).join("Fonts");
    let read = |file: &str| fs::read(folder.join(file));

    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, bytes: Vec<u8>| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
    };
    let text = "text";
    add(text, read("segoeui.ttf")?);
    // A family that is used but not registered would end the program, so both always exist.
    let mut semibold = vec![text.to_owned()];
    if let Ok(bytes) = read("seguisb.ttf") {
        add(SEMIBOLD, bytes);
        semibold.insert(0, SEMIBOLD.to_owned());
    }
    let mut icons = vec![text.to_owned()];
    if let Ok(bytes) = read("SegoeIcons.ttf").or_else(|_| read("segmdl2.ttf")) {
        add(ICONS, bytes);
        icons.insert(0, ICONS.to_owned());
    }

    for (family, names) in [
        (FontFamily::Proportional, vec![text.to_owned()]),
        (FontFamily::Monospace, vec![text.to_owned()]),
        (FontFamily::Name(SEMIBOLD.into()), semibold),
        (FontFamily::Name(ICONS.into()), icons),
    ] {
        fonts.families.insert(family, names);
    }
    ctx.set_fonts(fonts);
    Ok(())
}

/// A symbol of the icon font.
pub fn icon(glyph: char, size: f32) -> RichText {
    RichText::new(glyph)
        .family(FontFamily::Name(ICONS.into()))
        .size(size)
}

/// Text in the heavier cut that headings use.
pub fn semibold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .family(FontFamily::Name(SEMIBOLD.into()))
        .size(size)
}

/// The icon of Gesto for the title bar and the task bar. `None` leaves the icon of the library.
pub fn program_icon() -> Option<IconData> {
    let png = largest_image(include_bytes!("../../gesto/icons/gesto.ico"))?;
    eframe::icon_data::from_png_bytes(png).ok()
}
