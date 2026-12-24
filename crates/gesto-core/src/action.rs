use crate::KeyCombination;

/// Defines a fieldless enum together with its JSON names, so the list exists only once.
macro_rules! named_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$variant_meta:meta])* $variant:ident => $json:literal,)+ }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        impl $name {
            /// Every value, in Gesto's declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The name in Gesto's JSON files.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $json,)+
                }
            }

            /// The value with this JSON name. Names are case-sensitive.
            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|value| value.name() == name)
            }
        }
    };
}

named_enum! {
    /// Platform-independent action triggered by a gesture. The platform layer decides how each
    /// one is carried out.
    GestureAction {
        /// Go back.
        Back => "back",
        /// Go forward.
        Forward => "forward",
        /// Undo.
        Undo => "undo",
        /// Redo.
        Redo => "redo",
        /// Close the active tab; apps without tabs close the window.
        CloseTab => "closeTab",
        /// Reopen the last closed tab.
        ReopenTab => "reopenTab",
        /// Close the window.
        CloseWindow => "closeWindow",
        /// Hide the frontmost app.
        HideApp => "hideApp",
        /// Open the settings of the frontmost app.
        OpenSettings => "openSettings",
        /// Open the app menu at the pointer.
        OpenAppMenu => "openAppMenu",
        /// Quit the frontmost app.
        QuitApp => "quitApp",
        /// Open a new window.
        NewWindow => "newWindow",
        /// Save.
        Save => "save",
        /// Save as.
        SaveAs => "saveAs",
        /// Create a folder.
        NewFolder => "newFolder",
        /// Rename.
        Rename => "rename",
        /// Select all.
        SelectAll => "selectAll",
        /// Copy.
        Copy => "copy",
        /// Paste.
        Paste => "paste",
        /// Cut.
        Cut => "cut",
        /// Toggle italic text.
        Italic => "italic",
        /// Show or hide the sidebar.
        ToggleSidebar => "toggleSidebar",
        /// Open the help.
        OpenHelp => "openHelp",
        /// Open the system search.
        Spotlight => "spotlight",
        /// Find.
        Find => "find",
        /// Switch to another app.
        SwitchApp => "switchApp",
        /// Take a screenshot.
        Screenshot => "screenshot",
        /// Open the settings of Gesto.
        OpenGestoSettings => "openGestoSettings",
        /// Open the search menu for selected text.
        SearchMenu => "searchMenu",
        /// Open the function menu of the frontmost app.
        AppFunctionMenu => "appFunctionMenu",
    }
}

named_enum! {
    /// Global system function that a gesture can trigger.
    SystemFunction {
        /// Raise the volume.
        VolumeUp => "volumeUp",
        /// Lower the volume.
        VolumeDown => "volumeDown",
        /// Mute or unmute.
        ToggleMute => "toggleMute",
        /// Raise the display brightness.
        BrightnessUp => "brightnessUp",
        /// Lower the display brightness.
        BrightnessDown => "brightnessDown",
        /// Show all windows.
        MissionControl => "missionControl",
        /// Play or pause media.
        PlayPause => "playPause",
    }
}

/// An app that a gesture brings to the front. Plain data: nothing here validates the strings.
#[derive(Clone, Debug, PartialEq)]
pub struct LauncherApp {
    /// Identifier the platform layer resolves when it activates the app.
    pub bundle_identifier: String,
    /// Display name.
    pub name: String,
}

/// A freely defined shortcut with its title.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomAction {
    /// Display title.
    pub title: String,
    /// The shortcut to send.
    pub keys: KeyCombination,
}

/// What a gesture triggers.
#[derive(Clone, Debug, PartialEq)]
pub enum BoundAction {
    /// One of the built-in actions.
    BuiltIn(GestureAction),
    /// A shortcut defined by a profile or the user.
    Custom(CustomAction),
    /// A system function.
    System(SystemFunction),
    /// Bring an app to the front.
    ActivateApp(LauncherApp),
}

#[cfg(test)]
mod tests {
    use super::{GestureAction, SystemFunction};

    // The lists are written out here so that a rename or an added value fails.

    #[test]
    fn gesture_action_names_are_stable() {
        let names = [
            "back",
            "forward",
            "undo",
            "redo",
            "closeTab",
            "reopenTab",
            "closeWindow",
            "hideApp",
            "openSettings",
            "openAppMenu",
            "quitApp",
            "newWindow",
            "save",
            "saveAs",
            "newFolder",
            "rename",
            "selectAll",
            "copy",
            "paste",
            "cut",
            "italic",
            "toggleSidebar",
            "openHelp",
            "spotlight",
            "find",
            "switchApp",
            "screenshot",
            "openGestoSettings",
            "searchMenu",
            "appFunctionMenu",
        ];
        let actual: Vec<_> = GestureAction::ALL.iter().map(|a| a.name()).collect();

        assert_eq!(actual, names);
        for (&action, name) in GestureAction::ALL.iter().zip(names) {
            assert_eq!(GestureAction::from_name(name), Some(action));
        }
    }

    #[test]
    fn system_function_names_are_stable() {
        let names = [
            "volumeUp",
            "volumeDown",
            "toggleMute",
            "brightnessUp",
            "brightnessDown",
            "missionControl",
            "playPause",
        ];
        let actual: Vec<_> = SystemFunction::ALL.iter().map(|f| f.name()).collect();

        assert_eq!(actual, names);
        for (&function, name) in SystemFunction::ALL.iter().zip(names) {
            assert_eq!(SystemFunction::from_name(name), Some(function));
        }
    }

    #[test]
    fn unknown_and_differently_cased_names_are_rejected() {
        assert_eq!(GestureAction::from_name("Back"), None);
        assert_eq!(GestureAction::from_name(""), None);
        assert_eq!(SystemFunction::from_name("mediaNext"), None);
        assert_eq!(SystemFunction::from_name("volumeup"), None);
    }
}
