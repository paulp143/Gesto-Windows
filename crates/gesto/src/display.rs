//! Reads where the screens are and how they are scaled.

use gesto_core::PixelRect;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

/// DPI of a display at 100 %.
const DEFAULT_DPI: f64 = 96.0;

/// Where one screen is and how it is scaled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The whole screen including the taskbar, in physical pixels of the virtual desktop.
    pub bounds: PixelRect,
    /// The screen without the taskbar, in the same pixels.
    pub work: PixelRect,
    /// 1.0 for 100 %.
    pub scale: f64,
}

/// The screen at a pixel, or the closest one. `None` if it cannot be determined.
pub fn display_at(x: i32, y: i32) -> Option<Display> {
    let monitor = monitor_at(x, y);
    let info = monitor_info(monitor)?;
    Some(Display {
        bounds: pixels(info.rcMonitor),
        work: pixels(info.rcWork),
        scale: monitor_scale(monitor),
    })
}

/// The scale of the display at a pixel, 1.0 for 100 % and if it cannot be determined.
pub fn scale_at(x: i32, y: i32) -> f64 {
    monitor_scale(monitor_at(x, y))
}

/// The pixel of `area` that is closest to a point. `right` and `bottom` are not part of the area.
pub fn clamp_into(x: i32, y: i32, area: RECT) -> (i32, i32) {
    (
        x.min(area.right.saturating_sub(1)).max(area.left),
        y.min(area.bottom.saturating_sub(1)).max(area.top),
    )
}

/// Where the pointer is for a position reported by the mouse hook. The hook also reports points
/// beyond the edge the pointer stops at, and a stroke must not contain that overshoot. Returns the
/// position unchanged if the screen cannot be determined.
pub fn on_screen(x: i32, y: i32) -> (i32, i32) {
    match monitor_info(monitor_at(x, y)) {
        Some(info) => clamp_into(x, y, info.rcMonitor),
        None => (x, y),
    }
}

fn monitor_at(x: i32, y: i32) -> HMONITOR {
    // SAFETY: Takes plain values and always returns a display with this flag.
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) }
}

fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFO> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: The pointer refers to a live local variable that states its own size.
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then_some(info)
}

fn pixels(area: RECT) -> PixelRect {
    PixelRect {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

fn monitor_scale(monitor: HMONITOR) -> f64 {
    let (mut dpi_x, mut dpi_y) = (0, 0);
    // SAFETY: Both pointers refer to live local variables.
    let result = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    if result.is_err() || dpi_x == 0 {
        return 1.0;
    }
    f64::from(dpi_x) / DEFAULT_DPI
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the pixel belongs to the screen.
    fn holds(display: Display, (x, y): (i32, i32)) -> bool {
        let pixel = PixelRect {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
        };
        display.bounds.contains(&pixel)
    }

    #[test]
    fn the_screen_of_a_point_holds_where_the_pointer_is() {
        for (x, y) in [(0, 0), (100, 100), (-5, -5)] {
            let display = display_at(x, y).expect("there is a screen");

            assert!(holds(display, on_screen(x, y)), "{x} {y}: {display:?}");
        }
    }

    #[test]
    fn both_queries_report_the_same_scale() {
        let display = display_at(100, 100).expect("there is a screen");

        assert_eq!(display.scale, scale_at(100, 100));
        assert!(display.scale >= 1.0);
    }

    #[test]
    fn a_point_far_away_belongs_to_the_closest_screen() {
        let display = display_at(1_000_000, -1_000_000).expect("there is a screen");

        assert!(!display.bounds.is_empty());
        assert!(holds(display, on_screen(1_000_000, -1_000_000)));
    }

    #[test]
    fn points_beyond_an_edge_are_moved_to_the_last_pixel_of_the_screen() {
        // A screen left of the primary one, so the origin is negative.
        let screen = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };

        assert_eq!(clamp_into(-100, 500, screen), (-100, 500));
        assert_eq!(clamp_into(-1920, 0, screen), (-1920, 0));
        assert_eq!(clamp_into(-1, 1079, screen), (-1, 1079));
        assert_eq!(clamp_into(-1955, -3, screen), (-1920, 0));
        assert_eq!(clamp_into(0, 1080, screen), (-1, 1079));
    }

    #[test]
    fn screen_without_extent_yields_its_origin() {
        assert_eq!(clamp_into(7, -7, RECT::default()), (0, 0));
    }

    #[test]
    fn the_work_area_lies_on_the_screen() {
        let display = display_at(100, 100).expect("there is a screen");

        assert!(!display.work.is_empty());
        assert!(display.bounds.contains(&display.work), "{display:?}");
    }
}
