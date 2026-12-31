//! Colors, fonts and spacing, modelled on the settings of Gesto for macOS.

use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, IconData, RichText,
    Stroke, TextStyle, Theme, Vec2, Visuals,
};
use gesto_core::Rgb;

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

/// The heavier cut, for text that is painted directly.
pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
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

/// The icon font, for symbols that are painted directly.
pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICONS.into()))
}

/// The colors of the window in one theme.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Whether this is the dark theme.
    pub dark: bool,
    /// Behind the pages.
    pub window: Color32,
    /// Behind the list of pages.
    pub sidebar: Color32,
    /// Behind a group of settings.
    pub card: Color32,
    /// Lines between settings.
    pub separator: Color32,
    /// Normal text.
    pub text: Color32,
    /// Explanations.
    pub secondary: Color32,
    /// The accent color of Windows.
    pub accent: Color32,
    /// The accent color for text and symbols. Brighter on the dark theme, where the accent color
    /// itself is hard to read.
    pub highlight: Color32,
    /// Text on the accent color.
    pub on_accent: Color32,
    /// Buttons, fields and badges.
    pub control: Color32,
    /// Failures and deleting.
    pub error: Color32,
    /// Something that worked.
    pub success: Color32,
}

impl Palette {
    /// The colors of the dark or the light theme with the accent color `accent`.
    pub fn new(dark: bool, accent: Rgb) -> Self {
        let Rgb { red, green, blue } = accent;
        let brightness =
            0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue);
        let gray = Color32::from_gray;
        let accent = Color32::from_rgb(red, green, blue);
        let on_accent = if brightness > 160.0 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        if dark {
            Self {
                dark,
                window: gray(30),
                sidebar: gray(37),
                card: gray(40),
                separator: gray(55),
                text: gray(236),
                secondary: gray(158),
                accent,
                highlight: accent.lerp_to_gamma(Color32::WHITE, 0.45),
                on_accent,
                control: gray(62),
                error: Color32::from_rgb(255, 105, 97),
                success: Color32::from_rgb(94, 203, 94),
            }
        } else {
            Self {
                dark,
                window: gray(245),
                sidebar: gray(234),
                card: Color32::WHITE,
                separator: gray(226),
                text: gray(28),
                secondary: gray(98),
                accent,
                highlight: accent,
                on_accent,
                control: gray(230),
                error: Color32::from_rgb(196, 43, 28),
                success: Color32::from_rgb(26, 138, 46),
            }
        }
    }
}

/// Gives both themes their colors, and the window its spacing and text sizes.
pub fn apply(ctx: &egui::Context, light: &Palette, dark: &Palette) {
    ctx.set_visuals_of(Theme::Light, visuals(light));
    ctx.set_visuals_of(Theme::Dark, visuals(dark));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(12.0, 5.0);
        style.spacing.interact_size = Vec2::new(40.0, 28.0);
        style.spacing.combo_width = 180.0;
        style.spacing.slider_width = 170.0;
        style.interaction.selectable_labels = false;
        for (kind, size) in [
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Small, 12.5),
            (TextStyle::Heading, 20.0),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
    });
}

fn visuals(palette: &Palette) -> Visuals {
    let mut visuals = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let hovered = palette.control.lerp_to_gamma(palette.text, 0.08);
    let pressed = palette.control.lerp_to_gamma(palette.text, 0.16);
    let widgets = &mut visuals.widgets;
    for (state, fill) in [
        (&mut widgets.noninteractive, palette.card),
        (&mut widgets.inactive, palette.control),
        (&mut widgets.hovered, hovered),
        (&mut widgets.active, pressed),
        (&mut widgets.open, hovered),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.0, palette.text);
        state.corner_radius = CornerRadius::same(6);
        state.expansion = 0.0;
    }
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.separator);
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_accent);
    visuals.weak_text_color = Some(palette.secondary);
    visuals.extreme_bg_color = palette.control;
    visuals.text_edit_bg_color = Some(palette.control);
    visuals.error_fg_color = palette.error;
    visuals.panel_fill = palette.window;
    visuals.window_fill = palette.card;
    visuals.window_stroke = Stroke::new(1.0, palette.separator);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.slider_trailing_fill = true;
    visuals.text_cursor.stroke = Stroke::new(1.5, palette.accent);
    // A blinking cursor would draw the window again and again.
    visuals.text_cursor.blink = false;
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(red: u8, green: u8, blue: u8) -> Color32 {
        Palette::new(true, Rgb { red, green, blue }).on_accent
    }

    #[test]
    fn text_on_the_accent_color_stays_readable() {
        // The blue of Windows, and its yellow.
        assert_eq!(on(0x00, 0x78, 0xD4), Color32::WHITE);
        assert_eq!(on(0xFF, 0xB9, 0x00), Color32::BLACK);
    }

    #[test]
    fn text_in_the_accent_color_is_brighter_on_the_dark_theme() {
        let accent = Rgb {
            red: 0x00,
            green: 0x78,
            blue: 0xD4,
        };
        let plain = Color32::from_rgb(accent.red, accent.green, accent.blue);
        let dark = Palette::new(true, accent);

        assert_eq!(dark.accent, plain);
        assert!(dark.highlight.r() > plain.r() && dark.highlight.g() > plain.g());
        assert_eq!(Palette::new(false, accent).highlight, plain);
    }
}
