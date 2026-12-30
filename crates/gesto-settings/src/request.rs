//! What a page asks the window to do. Pages only draw and ask; the window carries it out.

use gesto_core::{ReleaseVersion, SettingsChange};

/// One wish of the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Change the settings.
    Change(SettingsChange),
    /// Start Gesto at login, or no longer.
    Autostart(bool),
    /// Choose an executable with the file dialog of Windows; the answer reaches the open picker.
    ChooseExecutable,
    /// Look for a new version.
    CheckForUpdate,
    /// Download this version and check it.
    InstallUpdate(ReleaseVersion),
    /// Close Gesto and start the setup.
    ConfirmUpdate,
    /// Stop the download, or decline the question.
    CancelUpdate,
    /// Open the page of this version, or of the latest one, in the browser.
    OpenReleasePage(Option<ReleaseVersion>),
    /// Start the tutorial from the beginning.
    StartTutorial,
    /// Start the background process.
    StartGesto,
}
