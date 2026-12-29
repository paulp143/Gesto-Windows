//! A picture in memory that Direct2D draws into, rendered in software.

use std::ffi::c_void;

use gesto_core::PixelRect;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::core::{Error, Result};

use crate::accent_color::Rgb;

/// A target that draws into memory DCs. It has to be bound to one before it can draw.
pub fn software_target(factory: &ID2D1Factory) -> Result<ID2D1DCRenderTarget> {
    let properties = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        // At 96 DPI one unit is one pixel.
        dpiX: 96.0,
        dpiY: 96.0,
        usage: D2D1_RENDER_TARGET_USAGE_NONE,
        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
    };
    // SAFETY: The pointer refers to a live local variable.
    unsafe { factory.CreateDCRenderTarget(&properties) }
}

/// An opaque brush that belongs to `target`.
pub fn solid_brush(target: &ID2D1DCRenderTarget, color: Rgb) -> Result<ID2D1SolidColorBrush> {
    let color = D2D1_COLOR_F {
        r: f32::from(color.red) / 255.0,
        g: f32::from(color.green) / 255.0,
        b: f32::from(color.blue) / 255.0,
        a: 1.0,
    };
    // SAFETY: The pointer refers to a live local variable.
    unsafe { target.CreateSolidColorBrush(&color, None) }
}

/// A memory DC with a 32-bit bitmap, top row first, which starts fully transparent.
#[derive(Debug)]
pub struct Surface {
    /// The DC that holds the picture. It is valid as long as the surface lives.
    pub dc: HDC,
    /// Where the picture belongs, in screen pixels.
    pub area: PixelRect,
    bitmap: HBITMAP,
    /// What the DC held before, to be selected again before the bitmap is deleted.
    previous: HGDIOBJ,
}

impl Surface {
    /// Creates a transparent picture for `area`. Fails for an area without a size.
    pub fn new(area: PixelRect) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: area.width(),
                biHeight: -area.height(),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        // SAFETY: Creates a memory DC without any precondition.
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return Err(Error::from_thread());
        }
        let mut bits: *mut c_void = std::ptr::null_mut();
        // SAFETY: The description is complete, and `bits` is a live local variable.
        let created = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) };
        let bitmap = match created {
            Ok(bitmap) => bitmap,
            Err(error) => {
                // SAFETY: The DC was created above and is not used again.
                let _ = unsafe { DeleteDC(dc) };
                return Err(error);
            }
        };
        // SAFETY: Both handles are alive and the bitmap is selected nowhere else.
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Self {
            dc,
            area,
            bitmap,
            previous,
        })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: Restores what the DC held, so the bitmap is free.
        unsafe { SelectObject(self.dc, self.previous) };
        // SAFETY: The bitmap is selected nowhere and is deleted only here.
        let _ = unsafe { DeleteObject(self.bitmap.into()) };
        // SAFETY: The DC was created by `new` and is deleted only here.
        let _ = unsafe { DeleteDC(self.dc) };
    }
}

/// The pixel at a screen position of the picture in `dc`, in the byte order of the bitmap (blue,
/// green, red, opacity). Transparent outside `area`.
#[cfg(test)]
pub(crate) fn pixel(dc: HDC, area: PixelRect, x: i32, y: i32) -> [u8; 4] {
    use windows::Win32::Graphics::Gdi::{
        BITMAP, GdiFlush, GetCurrentObject, GetObjectW, OBJ_BITMAP,
    };

    if x < area.left || x >= area.right || y < area.top || y >= area.bottom {
        return [0; 4];
    }
    // SAFETY: Takes the DC of a surface, which is alive.
    let handle = unsafe { GetCurrentObject(dc, OBJ_BITMAP) };
    let mut bitmap = BITMAP::default();
    // SAFETY: The buffer is as large as stated.
    let written = unsafe {
        GetObjectW(
            handle,
            size_of::<BITMAP>() as i32,
            Some((&raw mut bitmap).cast()),
        )
    };
    assert_ne!(written, 0);
    // SAFETY: Has no preconditions.
    let _ = unsafe { GdiFlush() };
    let offset =
        (y - area.top) as usize * bitmap.bmWidthBytes as usize + (x - area.left) as usize * 4;
    // SAFETY: The position lies within the bitmap, which is top-down with 4 bytes each.
    let start = unsafe { bitmap.bmBits.cast::<u8>().add(offset) };
    // SAFETY: Four bytes lie at this position, and any value of them is valid.
    unsafe { start.cast::<[u8; 4]>().read() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_without_a_size_is_an_error() {
        assert!(
            Surface::new(PixelRect {
                left: -2560,
                top: -300,
                right: -2560,
                bottom: 1140,
            })
            .is_err()
        );
    }
}
