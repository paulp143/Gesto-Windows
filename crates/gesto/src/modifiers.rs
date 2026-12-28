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
}
