//! What starts a gesture: a mouse button, optionally with modifier keys.

/// A mouse button that can start a gesture. The numbers in the settings file are the same as in
/// Gesto: 0 left, 1 right, 2 middle, 3 the first side button and 4 the second one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TriggerButton {
    /// The left button.
    Left,
    /// The right button.
    Right,
    /// The middle button, the wheel.
    Middle,
    /// The first side button, back.
    X1,
    /// The second side button, forward.
    X2,
}
