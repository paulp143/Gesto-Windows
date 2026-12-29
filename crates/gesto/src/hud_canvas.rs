//! Draws the HUD into a memory bitmap with Direct2D and DirectWrite.

use gesto_core::{PixelRect, Rgb};
use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteTextLayout,
};
use windows::core::{Result, w};

use crate::hud_layout::{HudSizes, Size, content_width, layout, name_width};
use crate::hud_text::HudText;
use crate::surface::{Surface, software_target, solid_brush};

// All lengths are in pixels at 100 %.
const CORNER_RADIUS: f32 = 12.0;
const BORDER_WIDTH: f32 = 1.0;
const TITLE_SIZE: f32 = 28.0;
const NAME_SIZE: f32 = 22.0;
const HINT_SIZE: f32 = 15.0;
/// Higher than any line, because the height is only measured.
const UNLIMITED_HEIGHT: f32 = 10_000.0;

/// The colors of the box.
#[derive(Clone, Copy, Debug)]
struct Palette {
    fill: Rgb,
    border: Rgb,
    text: Rgb,
    hint: Rgb,
}

const DARK: Palette = Palette {
    fill: gray(40),
    border: gray(80),
    text: gray(236),
    hint: gray(158),
};
const LIGHT: Palette = Palette {
    fill: gray(255),
    border: gray(200),
    text: gray(28),
    hint: gray(98),
};

const fn gray(value: u8) -> Rgb {
    Rgb {
        red: value,
        green: value,
        blue: value,
    }
}

/// What all pictures share. It belongs to the thread that creates it.
#[derive(Debug)]
pub struct HudRenderer {
    drawing: ID2D1Factory,
    writing: IDWriteFactory,
}

/// A text that is ready to be drawn.
struct Label {
    layout: IDWriteTextLayout,
    size: Size,
}

impl HudRenderer {
    /// Loads Direct2D and DirectWrite.
    pub fn new() -> Result<Self> {
        // SAFETY: Takes a constant and no options.
        let drawing = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        // SAFETY: Takes a constant.
        let writing = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }?;
        Ok(Self { drawing, writing })
    }

    /// Draws the box for `text` at its place on a screen with this work area and scale.
    pub fn paint(
        &self,
        text: &HudText,
        work: PixelRect,
        scale: f64,
        dark: bool,
    ) -> Result<Surface> {
        let factor = scale as f32;
        let content = content_width(work, scale);
        let bold = DWRITE_FONT_WEIGHT_SEMI_BOLD;
        let title = self.label(&text.title, TITLE_SIZE * factor, bold, content)?;
        let name = match &text.name {
            Some(name) => {
                let width = name_width(content, title.size.width, scale);
                Some(self.label(name, NAME_SIZE * factor, bold, width)?)
            }
            None => None,
        };
        let hints = text
            .hints
            .iter()
            .map(|hint| self.label(hint, HINT_SIZE * factor, DWRITE_FONT_WEIGHT_NORMAL, content))
            .collect::<Result<Vec<_>>>()?;
        let places = layout(
            work,
            scale,
            &HudSizes {
                title: title.size,
                name: name.as_ref().map(|name| name.size),
                hints: hints.iter().map(|hint| hint.size).collect(),
            },
        );

        let palette = if dark { DARK } else { LIGHT };
        let surface = Surface::new(places.area)?;
        let target = software_target(&self.drawing)?;
        let fill = solid_brush(&target, palette.fill)?;
        let border = solid_brush(&target, palette.border)?;
        let ink = solid_brush(&target, palette.text)?;
        let faint = solid_brush(&target, palette.hint)?;
        let (width, height) = (surface.area.width(), surface.area.height());
        let bounds = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        let line = BORDER_WIDTH * factor;
        let outline = D2D1_ROUNDED_RECT {
            // Half the border lies on each side of the line.
            rect: D2D_RECT_F {
                left: line / 2.0,
                top: line / 2.0,
                right: width as f32 - line / 2.0,
                bottom: height as f32 - line / 2.0,
            },
            radiusX: CORNER_RADIUS * factor,
            radiusY: CORNER_RADIUS * factor,
        };

        // SAFETY: The DC holds a bitmap of exactly this size.
        unsafe { target.BindDC(surface.dc, &bounds) }?;
        // SAFETY: The target is bound.
        unsafe { target.BeginDraw() };
        // SAFETY: Without a color everything becomes transparent.
        unsafe { target.Clear(None) };
        // ClearType would leave colored edges on a picture with transparency.
        // SAFETY: Takes a constant.
        unsafe { target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        // SAFETY: The pointer refers to a live local variable, and the brush belongs to the target.
        unsafe { target.FillRoundedRectangle(&outline, &fill) };
        // SAFETY: The pointer refers to a live local variable, and the brush belongs to the target.
        unsafe { target.DrawRoundedRectangle(&outline, &border, line, None::<&ID2D1StrokeStyle>) };
        draw_label(&target, &ink, &title, places.title);
        if let (Some(name), Some(at)) = (&name, places.name) {
            draw_label(&target, &ink, name, at);
        }
        for (hint, at) in hints.iter().zip(places.hints) {
            draw_label(&target, &faint, hint, at);
        }
        // SAFETY: Follows `BeginDraw`. The tags are not wanted.
        unsafe { target.EndDraw(None, None) }?;
        Ok(surface)
    }

    /// Sets `text` in one line of at most `width` pixels. What does not fit ends in an ellipsis.
    fn label(
        &self,
        text: &str,
        font_size: f32,
        weight: DWRITE_FONT_WEIGHT,
        width: f32,
    ) -> Result<Label> {
        // SAFETY: Both names are static.
        let format = unsafe {
            self.writing.CreateTextFormat(
                w!("Segoe UI"),
                None::<&IDWriteFontCollection>,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_size,
                w!("en-us"),
            )
        }?;
        // SAFETY: Takes a constant.
        unsafe { format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP) }?;
        // SAFETY: The format is alive.
        let ellipsis = unsafe { self.writing.CreateEllipsisTrimmingSign(&format) }?;
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        // SAFETY: The pointer refers to a live local variable, and the sign is alive.
        unsafe { format.SetTrimming(&trimming, &ellipsis) }?;
        let characters: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: The text is passed with its length and copied by the layout.
        let layout = unsafe {
            self.writing
                .CreateTextLayout(&characters, &format, width, UNLIMITED_HEIGHT)
        }?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: The pointer refers to a live local variable.
        unsafe { layout.GetMetrics(&mut metrics) }?;
        let size = Size {
            // Whether Windows reports the cut or the full width of a cut text does not matter here.
            width: metrics.widthIncludingTrailingWhitespace.ceil().min(width),
            height: metrics.height.ceil(),
        };
        Ok(Label { layout, size })
    }
}

/// Draws a text with its upper left corner at `at`. The target must be between `BeginDraw` and
/// `EndDraw`.
fn draw_label(
    target: &ID2D1DCRenderTarget,
    brush: &ID2D1SolidColorBrush,
    label: &Label,
    at: (f32, f32),
) {
    let origin = Vector2 { x: at.0, y: at.1 };
    // SAFETY: The layout is alive, and the brush belongs to the target.
    unsafe { target.DrawTextLayout(origin, &label.layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::pixel;

    const WORK: PixelRect = PixelRect {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1040,
    };

    fn text(name: &str) -> HudText {
        HudText {
            title: "↑ ←".to_owned(),
            name: Some(name.to_owned()),
            hints: Vec::new(),
        }
    }

    fn painted(text: &HudText, scale: f64, dark: bool) -> Surface {
        HudRenderer::new()
            .expect("Direct2D and DirectWrite are available")
            .paint(text, WORK, scale, dark)
            .expect("the box is painted")
    }

    /// All pixels of the picture for which `matches` holds.
    fn count(surface: &Surface, matches: impl Fn([u8; 4]) -> bool) -> usize {
        let area = surface.area;
        (area.top..area.bottom)
            .flat_map(|y| (area.left..area.right).map(move |x| (x, y)))
            .filter(|&(x, y)| matches(pixel(surface.dc, area, x, y)))
            .count()
    }

    #[test]
    fn the_corners_are_transparent_and_the_middle_is_filled() {
        for (dark, fill) in [(true, 40), (false, 255)] {
            let surface = painted(&text("Undo"), 1.0, dark);
            let area = surface.area;

            for (x, y) in [(area.left, area.top), (area.right - 1, area.bottom - 1)] {
                assert_eq!(pixel(surface.dc, area, x, y), [0; 4]);
            }
            // Between the border and the first line of text.
            let x = area.left + area.width() / 2;
            let expected = [fill, fill, fill, 255];
            assert_eq!(pixel(surface.dc, area, x, area.top + 4), expected);
        }
    }

    #[test]
    fn the_text_stands_out_in_both_modes() {
        let dark = painted(&text("Undo"), 1.0, true);
        assert!(count(&dark, |[blue, .., alpha]| alpha == 255 && blue > 200) > 50);

        let light = painted(&text("Undo"), 1.0, false);
        assert!(count(&light, |[blue, .., alpha]| alpha == 255 && blue < 80) > 50);
    }

    #[test]
    fn the_box_grows_with_the_scale_and_with_hints() {
        let small = painted(&text("Undo"), 1.0, true).area;
        let large = painted(&text("Undo"), 2.0, true).area;
        assert!(large.width() > small.width() && large.height() > small.height());

        let with_hint = HudText {
            hints: vec!["↑ ← ↓  Close Tab".to_owned()],
            ..text("Undo")
        };
        assert!(painted(&with_hint, 1.0, true).area.height() > small.height());
    }

    #[test]
    fn a_very_long_name_is_cut() {
        let surface = painted(&text(&"long name ".repeat(30)), 1.0, true);
        let area = surface.area;

        assert!(area.width() <= 640, "{area:?}");
        assert!(WORK.contains(&area), "{area:?}");
        // The padding on the right stays free.
        for y in area.top + 14..area.bottom - 14 {
            let beside = pixel(surface.dc, area, area.right - 8, y);
            assert_eq!(beside, [40, 40, 40, 255], "row {y}");
        }
    }
}
