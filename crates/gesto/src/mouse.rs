//! Replays right clicks and reads where the screens are and how they are scaled.

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SYSTEM_METRICS_INDEX,
};
use windows::core::{Error, Result};

use crate::send_input::{MARKER, send_input};

/// DPI of a display at 100 %.
const DEFAULT_DPI: f64 = 96.0;

/// Converts a pixel to the absolute coordinates of `SendInput`, which divide the virtual desktop
/// into 65536 steps. Rounds up, because Windows rounds down when it converts back. An extent that
/// is not positive yields 0.
pub fn normalize(value: i32, origin: i32, extent: i32) -> i32 {
    if extent <= 0 {
        return 0;
    }
    let extent = i64::from(extent);
    let steps = (i64::from(value) - i64::from(origin)) * 65536;
    // `div_euclid` rounds down, so the addition makes it round up.
    let normalized = (steps + extent - 1).div_euclid(extent);
    normalized.clamp(0, 65535) as i32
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
    // SAFETY: Takes plain values and always returns a display with this flag.
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: The pointer refers to a live local variable that states its own size.
    if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        clamp_into(x, y, info.rcMonitor)
    } else {
        (x, y)
    }
}

/// Clicks the right button at a pixel of the virtual desktop.
pub fn replay_right_click(x: i32, y: i32) -> Result<()> {
    // `SendInput` takes physical buttons, so with swapped buttons the left one is the right click.
    let (down, up) = if metric(SM_SWAPBUTTON) != 0 {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    } else {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    };
    let to_point = mouse_input(
        normalize(x, metric(SM_XVIRTUALSCREEN), metric(SM_CXVIRTUALSCREEN)),
        normalize(y, metric(SM_YVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN)),
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
    );
    let release = mouse_input(0, 0, up);
    let inputs = [to_point, mouse_input(0, 0, down), release];

    let sent = send_input(&inputs);
    if sent == inputs.len() {
        return Ok(());
    }
    let error = Error::from_thread();
    if sent == inputs.len() - 1 {
        // The button is down and must not stay so.
        send_input(&[release]);
    }
    Err(error)
}

/// The scale of the display at a pixel, 1.0 for 100 % and if it cannot be determined.
pub fn scale_at(x: i32, y: i32) -> f64 {
    // SAFETY: Takes plain values and always returns a display with this flag.
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0, 0);
    // SAFETY: Both pointers refer to live local variables.
    let result = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    if result.is_err() || dpi_x == 0 {
        return 1.0;
    }
    f64::from(dpi_x) / DEFAULT_DPI
}

fn metric(index: SYSTEM_METRICS_INDEX) -> i32 {
    // SAFETY: Takes a plain value and has no preconditions.
    unsafe { GetSystemMetrics(index) }
}

fn mouse_input(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MARKER,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How Windows converts absolute coordinates back to pixels.
    fn to_pixel(normalized: i32, origin: i32, extent: i32) -> i32 {
        origin + ((i64::from(normalized) * i64::from(extent)) >> 16) as i32
    }

    #[test]
    fn every_pixel_survives_the_round_trip() {
        for (origin, extent) in [(0, 1920), (0, 5760), (-1920, 5760), (-3840, 1920)] {
            for pixel in origin..origin + extent {
                let normalized = normalize(pixel, origin, extent);

                assert!((0..=65535).contains(&normalized));
                assert_eq!(to_pixel(normalized, origin, extent), pixel);
            }
        }
    }

    #[test]
    fn pixels_outside_the_desktop_are_moved_to_its_edge() {
        assert_eq!(normalize(-1, 0, 1920), 0);
        assert_eq!(normalize(i32::MIN, i32::MAX, 1920), 0);
        assert_eq!(normalize(1920, 0, 1920), 65535);
        assert_eq!(normalize(i32::MAX, i32::MIN, 1), 65535);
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
    fn desktop_without_extent_yields_zero() {
        assert_eq!(normalize(100, 0, 0), 0);
        assert_eq!(normalize(100, 0, -1920), 0);
    }
}
