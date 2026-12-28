//! Replays clicks of the mouse buttons.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_XDOWN,
    MOUSEEVENTF_XUP, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SYSTEM_METRICS_INDEX,
};
use windows::core::{Error, Result};

use gesto_core::TriggerButton;

use crate::send_input::{MARKER, send_input};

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

/// Extra data of the side buttons, which tells the first and the second one apart.
const XBUTTON1: u32 = 0x0001;
const XBUTTON2: u32 = 0x0002;

/// The flags of the press and the release of `button`, and the extra data that goes with them.
/// With swapped left and right buttons `SendInput` takes the physical buttons, so the left button
/// is the physical right one and the other way round.
fn button_flags(
    button: TriggerButton,
    swapped: bool,
) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS, u32) {
    let left = (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0);
    let right = (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0);
    match button {
        TriggerButton::Left if swapped => right,
        TriggerButton::Left => left,
        TriggerButton::Right if swapped => left,
        TriggerButton::Right => right,
        TriggerButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        TriggerButton::X1 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1),
        TriggerButton::X2 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2),
    }
}

/// Clicks `button` at a pixel of the virtual desktop.
pub fn replay_click(button: TriggerButton, x: i32, y: i32) -> Result<()> {
    let (down, up, data) = button_flags(button, metric(SM_SWAPBUTTON) != 0);
    let to_point = mouse_input(
        normalize(x, metric(SM_XVIRTUALSCREEN), metric(SM_CXVIRTUALSCREEN)),
        normalize(y, metric(SM_YVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN)),
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        0,
    );
    let press = mouse_input(0, 0, down, data);
    let release = mouse_input(0, 0, up, data);
    let inputs = [to_point, press, release];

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

fn metric(index: SYSTEM_METRICS_INDEX) -> i32 {
    // SAFETY: Takes a plain value and has no preconditions.
    unsafe { GetSystemMetrics(index) }
}

fn mouse_input(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS, data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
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

    #[test]
    fn buttons_map_to_their_flags_with_and_without_swapped_buttons() {
        use TriggerButton::*;
        assert_eq!(
            button_flags(Left, false),
            (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0)
        );
        assert_eq!(
            button_flags(Right, false),
            (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0)
        );
        // Swapped: the logical left button is the physical right one.
        assert_eq!(
            button_flags(Left, true),
            (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0)
        );
        assert_eq!(
            button_flags(Right, true),
            (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0)
        );
        // The middle button is never swapped.
        assert_eq!(
            button_flags(Middle, true),
            (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0)
        );
    }

    #[test]
    fn side_buttons_tell_their_number_in_the_extra_data() {
        use TriggerButton::*;
        assert_eq!(
            button_flags(X1, false),
            (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1)
        );
        assert_eq!(
            button_flags(X2, true),
            (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2)
        );
    }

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
    fn desktop_without_extent_yields_zero() {
        assert_eq!(normalize(100, 0, 0), 0);
        assert_eq!(normalize(100, 0, -1920), 0);
    }
}
