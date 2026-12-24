//! The color of the trail: the accent color of Windows.

use windows::Win32::Graphics::Dwm::DwmGetColorizationColor;
use windows::core::{BOOL, Result};

/// Used if Windows cannot say which color the user chose.
const FALLBACK: Rgb = Rgb {
    red: 0x35,
    green: 0x84,
    blue: 0xE4,
};

/// A color without opacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    /// Red share.
    pub red: u8,
    /// Green share.
    pub green: u8,
    /// Blue share.
    pub blue: u8,
}

/// The color of the window composition, which follows the accent color. `#3584E4` if it cannot be
/// determined.
pub fn accent_color() -> Rgb {
    let mut color = 0;
    let mut opaque = BOOL::default();
    // SAFETY: Both pointers refer to live local variables.
    let result = unsafe { DwmGetColorizationColor(&mut color, &mut opaque) };
    color_or_fallback(result.map(|()| color))
}

/// Reads `0xAARRGGBB` and ignores the opacity.
fn color_or_fallback(argb: Result<u32>) -> Rgb {
    match argb {
        Ok(argb) => {
            let [_, red, green, blue] = argb.to_be_bytes();
            Rgb { red, green, blue }
        }
        Err(_) => FALLBACK,
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::E_FAIL;
    use windows::core::Error;

    use super::*;

    #[test]
    fn the_opacity_of_the_windows_color_is_ignored() {
        let color = color_or_fallback(Ok(0xC400_78D4));

        assert_eq!(
            color,
            Rgb {
                red: 0x00,
                green: 0x78,
                blue: 0xD4
            }
        );
    }

    #[test]
    fn without_an_answer_the_fallback_color_is_used() {
        let color = color_or_fallback(Err(Error::from_hresult(E_FAIL)));

        assert_eq!(
            color,
            Rgb {
                red: 0x35,
                green: 0x84,
                blue: 0xE4
            }
        );
    }
}
