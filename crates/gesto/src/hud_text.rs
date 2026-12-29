//! What the HUD says, as text. Free of Windows calls, so that it is tested on every platform.

/// The texts of the HUD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudText {
    /// The first line: the arrows, or a message.
    pub title: String,
    /// The name of the action, right of the arrows.
    pub name: Option<String>,
    /// One line for each possible next gesture.
    pub hints: Vec<String>,
}
