//! The window that shows the trail or the HUD: above everything, and invisible to the mouse and
//! the keyboard.

use std::sync::OnceLock;

use gesto_core::PixelRect;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ULW_ALPHA, UPDATELAYEREDWINDOWINFO,
    UpdateLayeredWindowIndirect, WINDOW_EX_STYLE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{Error, HRESULT, PCWSTR, Result, w};

/// Name of the window class.
pub const CLASS_NAME: PCWSTR = w!("GestoTrail");
/// Transparent to the mouse, never active, not in the taskbar and above all other windows.
const STYLES: WINDOW_EX_STYLE = WINDOW_EX_STYLE(
    WS_EX_LAYERED.0
        | WS_EX_TRANSPARENT.0
        | WS_EX_NOACTIVATE.0
        | WS_EX_TOOLWINDOW.0
        | WS_EX_TOPMOST.0,
);

/// A layered window that stays hidden until it gets its first picture. It belongs to the thread
/// that creates it.
#[derive(Debug)]
pub struct LayeredWindow {
    window: HWND,
    shown: bool,
    /// Applies to the whole window: 255 is opaque.
    opacity: u8,
}

impl LayeredWindow {
    /// Creates a hidden window without a size. The opacity applies to the whole window once, to the
    /// finished picture, so places where two parts of it overlap are not darker. 255 is opaque.
    pub fn new(opacity: u8) -> Result<Self> {
        register_class()?;
        // SAFETY: Without a name it returns the handle of the running program.
        let module = unsafe { GetModuleHandleW(None) }?;
        // SAFETY: The class is registered, and it takes no creation data.
        let window = unsafe {
            CreateWindowExW(
                STYLES,
                CLASS_NAME,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module.into()),
                None,
            )
        }?;
        Ok(Self {
            window,
            shown: false,
            opacity,
        })
    }

    /// Shows the picture of `area`, which `source` holds, and places the window there. Only the
    /// pixels of `dirty` have changed since the last call. Both are in screen pixels.
    pub fn present(&mut self, source: HDC, area: PixelRect, dirty: PixelRect) -> Result<()> {
        let position = POINT {
            x: area.left,
            y: area.top,
        };
        let size = SIZE {
            cx: area.width(),
            cy: area.height(),
        };
        let source_origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: self.opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let changed = RECT {
            left: dirty.left.saturating_sub(area.left),
            top: dirty.top.saturating_sub(area.top),
            right: dirty.right.saturating_sub(area.left),
            bottom: dirty.bottom.saturating_sub(area.top),
        };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: HDC::default(),
            pptDst: &position,
            psize: &size,
            hdcSrc: source,
            pptSrc: &source_origin,
            crKey: COLORREF(0),
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: if dirty == area {
                std::ptr::null()
            } else {
                &changed
            },
        };
        // SAFETY: The window is alive, and every pointer refers to a local that outlives the call.
        unsafe { UpdateLayeredWindowIndirect(self.window, &info) }.ok()?;
        if !self.shown {
            // SAFETY: The window is alive. Position, size and order stay as they are.
            unsafe {
                SetWindowPos(
                    self.window,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                )
            }?;
            self.shown = true;
        }
        Ok(())
    }
}

impl Drop for LayeredWindow {
    fn drop(&mut self) {
        // SAFETY: The window was created on this thread and is destroyed only here. A failure
        // leaves nothing to do.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Registers the window class once for the whole process.
fn register_class() -> Result<()> {
    static REGISTERED: OnceLock<std::result::Result<(), HRESULT>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            // SAFETY: Without a name it returns the handle of the running program.
            let module = unsafe { GetModuleHandleW(None) }.map_err(|error| error.code())?;
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_procedure),
                hInstance: module.into(),
                lpszClassName: CLASS_NAME,
                ..WNDCLASSEXW::default()
            };
            // SAFETY: The structure states its size; its texts and procedure are static.
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(Error::from_thread().code());
            }
            Ok(())
        })
        .map_err(Error::from_hresult)
}

/// # Safety
///
/// Only Windows may call this, as the procedure of the window class.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Passes on exactly what Windows handed over.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The visible window of this class that belongs to a thread. Tests run in parallel, so those of
/// other threads do not count.
#[cfg(test)]
pub(crate) fn visible_window_of(thread: u32) -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, IsWindowVisible,
    };

    let mut previous: Option<HWND> = None;
    loop {
        // SAFETY: The class name is static.
        let window = unsafe { FindWindowExW(None, previous, CLASS_NAME, None) }.ok()?;
        // SAFETY: Takes a plain handle.
        let owner = unsafe { GetWindowThreadProcessId(window, None) };
        // SAFETY: Takes a plain handle.
        if owner == thread && unsafe { IsWindowVisible(window) }.as_bool() {
            return Some(window);
        }
        previous = Some(window);
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::c_void;

    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, HBITMAP, SelectObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
        IsWindow, IsWindowVisible, SetWindowLongPtrW, WS_VISIBLE, WindowFromPoint,
    };

    use super::*;

    /// A memory picture in which every pixel is opaque white.
    struct OpaquePicture {
        dc: HDC,
        bitmap: HBITMAP,
    }

    impl OpaquePicture {
        fn new(width: i32, height: i32) -> Self {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..BITMAPINFOHEADER::default()
                },
                ..BITMAPINFO::default()
            };
            // SAFETY: Creates a memory DC without any precondition.
            let dc = unsafe { CreateCompatibleDC(None) };
            let mut bits: *mut c_void = std::ptr::null_mut();
            // SAFETY: The description is complete, and `bits` is a live local variable.
            let bitmap =
                unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }
                    .expect("the bitmap is created");
            // SAFETY: The DIB holds four bytes per pixel.
            unsafe {
                bits.cast::<u8>()
                    .write_bytes(0xFF, (width * height * 4) as usize)
            };
            // SAFETY: Both handles are alive and the bitmap is selected nowhere else.
            unsafe { SelectObject(dc, bitmap.into()) };
            Self { dc, bitmap }
        }
    }

    impl Drop for OpaquePicture {
        fn drop(&mut self) {
            // SAFETY: The DC was created above and is deleted only here.
            let _ = unsafe { DeleteDC(self.dc) };
            // SAFETY: The bitmap is no longer selected and is deleted only here.
            let _ = unsafe { DeleteObject(self.bitmap.into()) };
        }
    }

    /// Tests run in parallel, so every one uses its own part of the screen.
    fn square(left: i32, top: i32) -> PixelRect {
        PixelRect {
            left,
            top,
            right: left + 100,
            bottom: top + 100,
        }
    }

    fn presented(area: PixelRect) -> (LayeredWindow, OpaquePicture) {
        let picture = OpaquePicture::new(area.width(), area.height());
        let mut window = LayeredWindow::new(255).expect("the window is created");
        window
            .present(picture.dc, area, area)
            .expect("the picture is shown");
        (window, picture)
    }

    fn extended_style(window: HWND) -> u32 {
        // SAFETY: The window is alive.
        unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 }
    }

    /// Class, extended style and position of a window, for failure messages.
    fn describe(window: HWND) -> String {
        let mut name = [0; 256];
        // SAFETY: The buffer is passed with its length.
        let length = unsafe { GetClassNameW(window, &mut name) };
        let mut area = RECT::default();
        // SAFETY: The pointer refers to a live local variable.
        let found = unsafe { GetWindowRect(window, &mut area) };
        format!(
            "class {}, style {:#x}, at {area:?} ({found:?})",
            String::from_utf16_lossy(&name[..length.max(0) as usize]),
            extended_style(window)
        )
    }

    fn is_visible(window: HWND) -> bool {
        // SAFETY: Takes a plain handle.
        unsafe { IsWindowVisible(window) }.as_bool()
    }

    #[test]
    fn the_window_has_all_styles_that_keep_it_out_of_the_way() {
        let window = LayeredWindow::new(255).expect("the window is created");

        let styles = extended_style(window.window);

        assert_eq!(styles & STYLES.0, STYLES.0, "{styles:#x}");
    }

    #[test]
    fn the_window_is_visible_only_with_a_picture_and_gone_after_the_drop() {
        let area = square(400, 100);
        let picture = OpaquePicture::new(area.width(), area.height());
        let mut window = LayeredWindow::new(255).expect("the window is created");
        let handle = window.window;
        assert!(!is_visible(handle));

        window
            .present(picture.dc, area, area)
            .expect("the picture is shown");
        assert!(is_visible(handle));
        // Once more, with only a part of it changed.
        window
            .present(picture.dc, area, square(410, 110).intersection(&area))
            .expect("a part is repainted");

        drop(window);
        // SAFETY: Takes a plain handle.
        assert!(!unsafe { IsWindow(Some(handle)) }.as_bool());
    }

    #[test]
    fn the_window_never_becomes_the_foreground_window() {
        let (window, _picture) = presented(square(550, 100));

        // SAFETY: Has no preconditions.
        let foreground = unsafe { GetForegroundWindow() };

        assert_ne!(foreground, window.window);
    }

    #[test]
    fn clicks_pass_through_the_window() {
        let area = square(100, 100);
        register_class().expect("the class is registered");
        // SAFETY: Without a name it returns the handle of the running program.
        let module = unsafe { GetModuleHandleW(None) }.expect("the program has a handle");
        // An ordinary window below, which takes the mouse.
        // SAFETY: The class is registered, and it takes no creation data.
        let below = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                CLASS_NAME,
                PCWSTR::null(),
                WS_POPUP | WS_VISIBLE,
                area.left,
                area.top,
                area.width(),
                area.height(),
                None,
                None,
                Some(module.into()),
                None,
            )
        }
        .expect("the window below is created");
        let (window, _picture) = presented(area);
        let centre = POINT {
            x: area.left + 50,
            y: area.top + 50,
        };

        // SAFETY: Takes a plain value.
        let hit = unsafe { WindowFromPoint(centre) };
        assert_eq!(hit, below, "{}", describe(hit));

        // Without the style the same point belongs to the overlay, so it really lies on top.
        let without = extended_style(window.window) & !WS_EX_TRANSPARENT.0;
        // SAFETY: The window is alive, and only its own styles change.
        unsafe { SetWindowLongPtrW(window.window, GWL_EXSTYLE, without as isize) };
        // SAFETY: Takes a plain value.
        assert_eq!(unsafe { WindowFromPoint(centre) }, window.window);

        // SAFETY: The window was created above on this thread.
        unsafe { DestroyWindow(below) }.expect("the window below is destroyed");
    }
}
