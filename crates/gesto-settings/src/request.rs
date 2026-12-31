//! What a page asks the window to do. Pages only draw and ask; the window carries it out.

use gesto_core::SettingsChange;

/// One wish of the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Change the settings.
    Change(SettingsChange),
    /// Start Gesto at login, or no longer.
    Autostart(bool),
    /// Choose an executable with the file dialog of Windows; the answer reaches the open picker.
    ChooseExecutable,
    /// Ask GitHub for a new version.
    CheckForUpdate,
}
