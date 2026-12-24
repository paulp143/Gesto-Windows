use crate::Direction::{self, Down, Left, Right, Up};
use crate::{ActionBindings, BoundAction, Gesture, GestureAction, LauncherApp, SystemFunction};

const ACTIONS: [(&[Direction], GestureAction); 28] = {
    use GestureAction::*;
    [
        (&[Left], Back),
        (&[Right], Forward),
        (&[Up, Left], Undo),
        (&[Up, Right], Redo),
        (&[Down, Right], SearchMenu),
        (&[Down, Right, Down], AppFunctionMenu),
        (&[Left, Right], CloseTab),
        (&[Right, Left], ReopenTab),
        (&[Up, Down], OpenSettings),
        (&[Down], OpenAppMenu),
        (&[Up, Down, Up, Left], QuitApp),
        // Files
        (&[Up, Down, Right], NewWindow),
        (&[Down, Left, Up], Save),
        (&[Up, Right, Down], SaveAs),
        (&[Down, Left], NewFolder),
        (&[Left, Up], Rename),
        // Editing
        (&[Down, Left, Right], SelectAll),
        (&[Left, Up, Down], Copy),
        (&[Up, Right, Up], Paste),
        (&[Right, Up, Left], Cut),
        (&[Left, Up, Right], Italic),
        // View and windows
        (&[Left, Right, Down], ToggleSidebar),
        (&[Right, Left, Up], OpenHelp),
        // Search and apps
        (&[Right, Left, Down], Spotlight),
        (&[Down, Up, Down], Find),
        (&[Up, Right, Left], SwitchApp),
        // Media and system
        (&[Down, Up], Screenshot),
        // Gesto
        (&[Right, Down, Left, Up], OpenGestoSettings),
    ]
};

const SYSTEM_FUNCTIONS: [(&[Direction], SystemFunction); 6] = {
    use SystemFunction::*;
    [
        (&[Left, Down, Up], PlayPause),
        (&[Up, Right, Down, Left], VolumeUp),
        (&[Down, Left, Up, Right], VolumeDown),
        (&[Right, Left, Up, Down], ToggleMute),
        (&[Left, Up, Right, Down], BrightnessUp),
        (&[Down, Right, Left, Up], BrightnessDown),
    ]
};

/// The global bindings of the Gesto reference (macOS and Linux), used to check that this core
/// conforms to it.
///
/// They are not the bindings Gesto for Windows ships with: several refer to macOS concepts, such
/// as the Finder.
pub fn gesto_reference_bindings() -> ActionBindings {
    let actions = ACTIONS
        .iter()
        .map(|&(directions, action)| (directions, BoundAction::BuiltIn(action)));
    let system_functions = SYSTEM_FUNCTIONS
        .iter()
        .map(|&(directions, function)| (directions, BoundAction::System(function)));
    let finder = LauncherApp {
        bundle_identifier: "com.apple.finder".to_owned(),
        name: "Finder".to_owned(),
    };
    let apps: [(&[Direction], _); 1] = [(&[Left, Right, Up], BoundAction::ActivateApp(finder))];

    ActionBindings::new(
        actions
            .chain(system_functions)
            .chain(apps)
            .map(|(directions, action)| (Gesture::new(directions.iter().copied()), action)),
    )
}

/// The gesture that confirms "quit app" in the Gesto reference, used to check conformance like
/// [`gesto_reference_bindings`].
pub fn gesto_reference_quit_confirmation() -> Gesture {
    Gesture::new([Up, Down, Up, Right])
}

#[cfg(test)]
mod tests;
