use crate::{ActionProfile, ProfileCatalog, decode_profile, start_set};

/// The profile files compiled into the program.
const PROFILES: [&str; 6] = [
    include_str!("../profiles/chrome.exe.json"),
    include_str!("../profiles/msedge.exe.json"),
    include_str!("../profiles/brave.exe.json"),
    include_str!("../profiles/firefox.exe.json"),
    include_str!("../profiles/code.exe.json"),
    include_str!("../profiles/explorer.exe.json"),
];

/// The catalog Gesto for Windows ships with: the [`start_set`] and the bundled app profiles.
pub fn bundled_catalog() -> ProfileCatalog {
    ProfileCatalog::new(start_set(), bundled_profiles())
}

/// The bundled app profiles, decoded.
pub(crate) fn bundled_profiles() -> impl Iterator<Item = ActionProfile> {
    // The tests require every file to decode without errors, so nothing is skipped in practice.
    PROFILES
        .into_iter()
        .filter_map(|json| decode_profile(json).profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{self, Down, Left, Right, Up};
    use crate::{
        ActionBindings, ActionProfile, BoundAction, CustomAction, Gesture, KeyCombination,
        ShortcutKey, ShortcutModifiers, SpecialKey,
    };

    const APPS: [&str; 6] = [
        "chrome.exe",
        "msedge.exe",
        "brave.exe",
        "firefox.exe",
        "code.exe",
        "explorer.exe",
    ];
    const BROWSERS: [&str; 4] = ["chrome.exe", "msedge.exe", "brave.exe", "firefox.exe"];
    const NONE: ShortcutModifiers = ShortcutModifiers {
        command: false,
        shift: false,
        option: false,
        control: false,
    };
    const CONTROL: ShortcutModifiers = ShortcutModifiers {
        control: true,
        ..NONE
    };

    type Row = (
        &'static [Direction],
        &'static str,
        ShortcutKey,
        ShortcutModifiers,
    );

    fn table<const N: usize>(rows: [Row; N]) -> ActionBindings {
        ActionBindings::new(rows.map(|(directions, title, key, modifiers)| {
            (
                Gesture::new(directions.iter().copied()),
                BoundAction::Custom(CustomAction {
                    title: title.to_owned(),
                    keys: KeyCombination::new(key, modifiers).expect("the shortcut is valid"),
                }),
            )
        }))
    }

    /// The bundled profile of `app`, decoded without any error.
    fn profile(app: &str) -> ActionProfile {
        PROFILES
            .iter()
            .filter_map(|json| {
                let decoded = decode_profile(json);
                assert_eq!(decoded.errors, []);
                decoded.profile
            })
            .find(|profile| profile.bundle_identifier == app)
            .unwrap_or_else(|| panic!("{app} has no profile"))
    }

    #[test]
    fn every_app_has_a_profile_without_errors() {
        for app in APPS {
            assert_eq!(profile(app).menu, None, "{app}");
        }
    }

    #[test]
    fn browsers_switch_reload_and_open_tabs() {
        let page_up = ShortcutKey::Special(SpecialKey::PageUp);
        let page_down = ShortcutKey::Special(SpecialKey::PageDown);
        let expected = table([
            (&[Up, Left], "Previous Tab", page_up, CONTROL),
            (&[Up, Right], "Next Tab", page_down, CONTROL),
            (&[Left, Up], "Reload", ShortcutKey::Character('r'), CONTROL),
            (
                &[Right, Up],
                "New Tab",
                ShortcutKey::Character('t'),
                CONTROL,
            ),
        ]);
        let escape = ShortcutKey::Special(SpecialKey::Escape);
        let templates = table([(&[Down, Left], "Stop Loading", escape, NONE)]);

        for app in BROWSERS {
            assert_eq!(profile(app).bindings, expected, "{app}");
            assert_eq!(profile(app).templates, templates, "{app}");
        }
    }

    #[test]
    fn editor_creates_files_and_opens_the_command_palette() {
        let control_shift = ShortcutModifiers {
            shift: true,
            ..CONTROL
        };
        let expected = table([
            (
                &[Left, Down],
                "New File",
                ShortcutKey::Character('n'),
                CONTROL,
            ),
            (
                &[Down, Up],
                "Command Palette",
                ShortcutKey::Character('p'),
                control_shift,
            ),
        ]);

        assert_eq!(profile("code.exe").bindings, expected);
        assert_eq!(profile("code.exe").templates, table([]));
    }

    #[test]
    fn explorer_copies_and_pastes() {
        let expected = table([
            (&[Left, Down], "Copy", ShortcutKey::Character('c'), CONTROL),
            (
                &[Right, Down],
                "Paste",
                ShortcutKey::Character('v'),
                CONTROL,
            ),
        ]);

        assert_eq!(profile("explorer.exe").bindings, expected);
        assert_eq!(profile("explorer.exe").templates, table([]));
    }

    #[test]
    fn catalog_lays_every_profile_over_the_start_set() {
        let catalog = bundled_catalog();

        assert_eq!(*catalog.bindings_for(None), start_set());
        for app in APPS {
            assert_eq!(
                *catalog.bindings_for(Some(app)),
                start_set().overlaid(&profile(app).bindings),
                "{app}"
            );
        }
    }

    #[test]
    fn stop_loading_is_off() {
        let catalog = bundled_catalog();

        for app in BROWSERS {
            let bindings = catalog.bindings_for(Some(app));
            assert_eq!(bindings.get(&Gesture::new([Down, Left])), None, "{app}");
        }
    }
}
