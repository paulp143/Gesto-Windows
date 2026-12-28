//! The modifier keys that the user holds. The keyboard reads them, and the input queue needs them
//! to tell which trigger keys are down, so the type lives outside the Windows-only keyboard module.

/// Modifier keys that are physically held.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeldModifiers {
    /// Control.
    pub control: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
    /// The Windows key.
    pub windows: bool,
    /// The left control key. `control` is true for either side.
    pub left_control: bool,
    /// The right control key.
    pub right_control: bool,
    /// The left shift key. `shift` is true for either side.
    pub left_shift: bool,
    /// The right shift key.
    pub right_shift: bool,
    /// The left alt key. `alt` is true for either side.
    pub left_alt: bool,
    /// The right alt key, which is AltGr on many layouts.
    pub right_alt: bool,
}
