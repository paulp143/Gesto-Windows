//! Colors, fonts and the painting of the owner-drawn controls. Everything is drawn with GDI, in
//! the colors of the Windows theme.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreatePen, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DRAW_TEXT_FORMAT, DT_CENTER, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, DeleteObject, DrawTextW, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, FillRect, FrameRect,
    HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, PS_SOLID, Polyline, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowTextLengthW, GetWindowTextW, LB_GETTEXT, LB_GETTEXTLEN, SendMessageW,
};
use windows::core::PCWSTR;

/// Builds a COLORREF from its channels.
fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    COLORREF(u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16)
}

/// The colors of one theme. The brushes are created with the theme and freed with it.
pub struct Theme {
    pub text: COLORREF,
    pub muted: COLORREF,
    pub error: COLORREF,
    pub accent: COLORREF,
    pub background: HBRUSH,
    pub control: HBRUSH,
    pub pressed: HBRUSH,
    pub field: HBRUSH,
    pub accent_brush: HBRUSH,
    pub border: HBRUSH,
}

impl Theme {
    /// The dark or the light theme of Windows.
    pub fn new(dark: bool) -> Self {
        let (background, control, pressed, field, border, accent) = if dark {
            (
                rgb(0x20, 0x20, 0x20),
                rgb(0x2C, 0x2C, 0x2C),
                rgb(0x3A, 0x3A, 0x3A),
                rgb(0x18, 0x18, 0x18),
                rgb(0x48, 0x48, 0x48),
                rgb(0x2F, 0x7C, 0xD6),
            )
        } else {
            (
                rgb(0xF3, 0xF3, 0xF3),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xDA, 0xDA, 0xDA),
                rgb(0xFF, 0xFF, 0xFF),
                rgb(0xC8, 0xC8, 0xC8),
                rgb(0x00, 0x67, 0xC0),
            )
        };
        let (text, muted, error) = if dark {
            (
                rgb(0xF5, 0xF5, 0xF5),
                rgb(0xA8, 0xA8, 0xA8),
                rgb(0xFF, 0x8A, 0x80),
            )
        } else {
            (
                rgb(0x1A, 0x1A, 0x1A),
                rgb(0x60, 0x60, 0x60),
                rgb(0xC4, 0x2B, 0x1C),
            )
        };
        Self {
            text,
            muted,
            error,
            accent,
            background: solid(background),
            control: solid(control),
            pressed: solid(pressed),
            field: solid(field),
            accent_brush: solid(accent),
            border: solid(border),
        }
    }
}

/// A solid brush. The theme owns it and frees it in `Drop`.
fn solid(color: COLORREF) -> HBRUSH {
    // SAFETY: CreateSolidBrush only allocates a brush for the color.
    unsafe { CreateSolidBrush(color) }
}

impl Drop for Theme {
    fn drop(&mut self) {
        for brush in [
            self.background,
            self.control,
            self.pressed,
            self.field,
            self.accent_brush,
            self.border,
        ] {
            // SAFETY: each brush was created by `solid` and is deleted only here, once.
            let _ = unsafe { DeleteObject(brush.into()) };
        }
    }
}

/// The two fonts of the windows, in Segoe UI.
pub struct Fonts {
    pub body: HFONT,
    pub title: HFONT,
}

impl Fonts {
    /// Creates the fonts for a DPI. The sizes are in points, scaled by the DPI.
    pub fn new(dpi: u32) -> Self {
        Self {
            body: font(10, FW_NORMAL.0 as i32, dpi),
            title: font(16, FW_SEMIBOLD.0 as i32, dpi),
        }
    }
}

/// A Segoe UI font of `points` at `dpi`.
fn font(points: i32, weight: i32, dpi: u32) -> HFONT {
    // A negative height selects the character height rather than the cell height.
    let height = -(points * dpi as i32 + 36) / 72;
    let face: Vec<u16> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
    // SAFETY: the face name is a NUL-terminated buffer that lives for the call.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in [self.body, self.title] {
            // SAFETY: each font was created by `Fonts::new` and is deleted only here, once.
            let _ = unsafe { DeleteObject(font.into()) };
        }
    }
}

/// The text of a window or control, without the terminating NUL.
pub fn text_of(window: HWND) -> Vec<u16> {
    // SAFETY: the length is read first; the buffer holds it plus the terminating NUL.
    let length = unsafe { GetWindowTextLengthW(window) } as usize;
    let mut buffer = vec![0u16; length + 1];
    // SAFETY: the buffer has room for `length` characters and the NUL.
    let copied = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
    buffer.truncate(copied);
    buffer
}

/// Draws one line of `text` into `rect`. `format` is a combination of the DT_ flags.
fn line(hdc: HDC, text: &mut [u16], rect: &mut RECT, format: u32, color: COLORREF) {
    // SAFETY: the device context is the one that the paint message gave us.
    unsafe { SetTextColor(hdc, color) };
    // SAFETY: as above; a transparent background only changes how the text is drawn.
    unsafe { SetBkMode(hdc, TRANSPARENT) };
    // SAFETY: as above; the text and the rectangle are valid for the call.
    unsafe { DrawTextW(hdc, text, rect, DRAW_TEXT_FORMAT(format)) };
}

/// Paints an owner-drawn button. A checked button takes the accent color.
pub fn draw_button(item: &DRAWITEMSTRUCT, theme: &Theme, fonts: &Fonts, checked: bool) {
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
    let (fill, color) = if checked {
        (theme.accent_brush, rgb(0xFF, 0xFF, 0xFF))
    } else if pressed {
        (theme.pressed, theme.text)
    } else {
        (theme.control, theme.text)
    };
    let color = if disabled { theme.muted } else { color };
    let mut rect = item.rcItem;
    // SAFETY: the device context and the brushes are valid while the paint message is handled.
    let _ = unsafe { FillRect(item.hDC, &rect, fill) };
    // SAFETY: as above.
    let _ = unsafe { FrameRect(item.hDC, &rect, theme.border) };
    // SAFETY: as above; the font is selected only into this device context.
    unsafe { SelectObject(item.hDC, fonts.body.into()) };
    let mut caption = text_of(item.hwndItem);
    line(
        item.hDC,
        &mut caption,
        &mut rect,
        DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
        color,
    );
}

/// Paints one row of an owner-drawn list box that was created with `LBS_HASSTRINGS`.
pub fn draw_row(item: &DRAWITEMSTRUCT, theme: &Theme, fonts: &Fonts) {
    let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
    let (fill, color) = if selected {
        (theme.accent_brush, rgb(0xFF, 0xFF, 0xFF))
    } else {
        (theme.control, theme.text)
    };
    let mut rect = item.rcItem;
    let mut text = row_text(item.hwndItem, item.itemID);
    // SAFETY: the device context and the brush are valid while the paint message is handled.
    let _ = unsafe { FillRect(item.hDC, &rect, fill) };
    // SAFETY: as above; the font is selected only into this device context.
    unsafe { SelectObject(item.hDC, fonts.body.into()) };
    rect.left += 8;
    line(
        item.hDC,
        &mut text,
        &mut rect,
        DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
        color,
    );
}

/// The text of one row of a list box. An invalid index gives an empty text.
fn row_text(list: HWND, index: u32) -> Vec<u16> {
    // SAFETY: the list box answers with the length of the row, or -1 for an invalid index.
    let length = unsafe {
        SendMessageW(
            list,
            LB_GETTEXTLEN,
            Some(WPARAM(index as usize)),
            Some(LPARAM(0)),
        )
    }
    .0
    .max(0) as usize;
    let mut buffer = vec![0u16; length + 1];
    // SAFETY: the buffer has room for the row and its terminating NUL, as LB_GETTEXT writes them.
    unsafe {
        SendMessageW(
            list,
            LB_GETTEXT,
            Some(WPARAM(index as usize)),
            Some(LPARAM(buffer.as_mut_ptr() as isize)),
        )
    };
    buffer.truncate(length);
    buffer
}

/// Paints the drawing field: its background, the stroke, and the caption.
pub fn draw_field(
    hdc: HDC,
    rect: &RECT,
    theme: &Theme,
    fonts: &Fonts,
    stroke: &[(f64, f64)],
    caption: &str,
    dpi: u32,
) {
    // SAFETY: the device context is the one of the paint message and the brushes are the theme's.
    let _ = unsafe { FillRect(hdc, rect, theme.field) };
    // SAFETY: as above.
    let _ = unsafe { FrameRect(hdc, rect, theme.border) };
    if stroke.len() >= 2 {
        let points: Vec<POINT> = stroke
            .iter()
            .map(|&(x, y)| POINT {
                x: x as i32,
                y: y as i32,
            })
            .collect();
        let width = (3 * dpi / 96) as i32;
        // SAFETY: the pen is created here and deleted below, after it is out of the device context.
        let pen = unsafe { CreatePen(PS_SOLID, width, theme.accent) };
        // SAFETY: the pen is valid, and the previous object is put back below.
        let previous = unsafe { SelectObject(hdc, pen.into()) };
        // SAFETY: the device context and the points are valid for the call.
        let _ = unsafe { Polyline(hdc, &points) };
        // SAFETY: restores the object that SelectObject replaced.
        unsafe { SelectObject(hdc, previous) };
        // SAFETY: the pen is no longer selected, so it may be deleted.
        let _ = unsafe { DeleteObject(pen.into()) };
    }
    let mut text: Vec<u16> = caption.encode_utf16().collect();
    let mut area = RECT {
        left: rect.left + (10 * dpi / 96) as i32,
        top: rect.top + (8 * dpi / 96) as i32,
        right: rect.right,
        bottom: rect.top + (30 * dpi / 96) as i32,
    };
    // SAFETY: the font is one of the window's and is selected only into this device context.
    unsafe { SelectObject(hdc, fonts.body.into()) };
    line(
        hdc,
        &mut text,
        &mut area,
        DT_LEFT.0 | DT_SINGLELINE.0,
        theme.muted,
    );
}
