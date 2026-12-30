//! The settings file as the window sees it. Every change reads the file anew, so that a change
//! made elsewhere in the meantime survives.

use std::path::Path;

use gesto::retry::Retry;
use gesto::settings_folder::{SettingsFolder, error_code};
use gesto_core::{FileState, Loader, Refusal, SettingsChange, SettingsView};

/// Why a change was not saved.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    /// The change itself is not possible.
    Refused(Refusal),
    /// Windows could not write the file. The code is the one to show.
    Failed(i32),
}

/// The settings folder and what was last read from it.
pub struct Store {
    folder: SettingsFolder,
    loader: Loader,
    view: SettingsView,
    /// How often in a row a file could not be read.
    attempts: u32,
}

impl Store {
    /// Reads the settings in `folder`.
    pub fn open(folder: SettingsFolder) -> Self {
        let (loader, _) = Loader::start(folder.read());
        let view = loader.view();
        Self {
            folder,
            loader,
            view,
            attempts: 0,
        }
    }

    /// What the window shows.
    pub fn view(&self) -> &SettingsView {
        &self.view
    }

    /// The folder with the files.
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    /// Reads the files again. `true` if one of them could not be read, for example because a
    /// program is just writing it, and it is worth to try again soon.
    pub fn reload(&mut self) -> bool {
        let files = self.folder.read();
        let is_unreadable = files.has_unreadable();
        self.loader.load(files);
        self.view = self.loader.view();
        self.attempts = if is_unreadable && self.attempts < Retry::LIMIT {
            self.attempts + 1
        } else {
            0
        };
        self.attempts > 0
    }

    /// Makes `change` and saves it. Whatever happens, the view then shows what the file holds.
    pub fn change(&mut self, change: &SettingsChange) -> Result<(), SaveError> {
        let result = self.write(change);
        self.reload();
        result
    }

    /// Saves something that Gesto notes by itself. Unlike a change of the user it never replaces a
    /// file that cannot be used, and a failure is not reported: the note is made another time.
    pub fn note(&mut self, change: &SettingsChange) {
        let files = self.folder.read();
        let on_disk = files.settings.clone();
        self.loader.load(files);
        if let Ok(rewrite) = self.loader.edit(&on_disk, change)
            && !rewrite.keep_invalid
            && !matches!(&on_disk, FileState::Text(text) if *text == rewrite.text)
        {
            let _ = self.folder.save(&rewrite);
        }
        self.reload();
    }

    fn write(&mut self, change: &SettingsChange) -> Result<(), SaveError> {
        let failed = |error: std::io::Error| SaveError::Failed(error_code(&error));
        self.folder.create().map_err(failed)?;
        let files = self.folder.read();
        let on_disk = files.settings.clone();
        // The change may refer to the profile files, so they have to be up to date as well.
        self.loader.load(files);
        let rewrite = self
            .loader
            .edit(&on_disk, change)
            .map_err(SaveError::Refused)?;
        if matches!(&on_disk, FileState::Text(text) if *text == rewrite.text) {
            return Ok(());
        }
        self.folder.save(&rewrite).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;

    use super::*;
    use gesto_core::{
        ActionChoice, Direction, Gesture, GestureAction, KeyCombination, NewAction, RowState,
        Scope, ShortcutKey, ShortcutModifiers,
    };

    /// A settings folder for one test, removed again when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str, settings: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "gesto-settings-store-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("the temporary folder can be created");
            let scratch = Self(path);
            scratch.write(settings);
            scratch
        }

        fn file(&self) -> PathBuf {
            self.0.join("settings.json")
        }

        fn write(&self, settings: &str) {
            fs::write(self.file(), settings).expect("the file is written");
        }

        fn text(&self) -> String {
            fs::read_to_string(self.file()).expect("the file is readable")
        }

        fn store(&self) -> Store {
            Store::open(SettingsFolder::at(self.0.clone()))
        }

        /// Holds the file open and shares it only as `share` says.
        fn hold(&self, share: u32) -> fs::File {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(share)
                .open(self.file())
                .expect("the file is opened")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const PAUSE: SettingsChange = SettingsChange::GesturesEnabled(false);

    #[test]
    fn change_is_saved_and_shown() {
        let scratch = Scratch::new("saved", "{}");
        let mut store = scratch.store();
        assert!(store.view().gestures_enabled);

        assert_eq!(store.change(&PAUSE), Ok(()));

        assert_eq!(scratch.text(), "{\"gesturesEnabled\": false}");
        assert!(!store.view().gestures_enabled);
    }

    #[test]
    fn change_from_outside_survives_a_change_in_the_window() {
        let scratch = Scratch::new("outside", "{}");
        let mut store = scratch.store();
        scratch.write("{\"directionTolerance\": 40}");

        assert_eq!(store.change(&PAUSE), Ok(()));

        assert_eq!(store.view().direction_tolerance, 40);
        assert!(!store.view().gestures_enabled);
    }

    #[test]
    fn file_that_cannot_be_replaced_is_reported_and_its_value_stays() {
        let scratch = Scratch::new("held", "{}");
        let mut store = scratch.store();
        // Reading and writing are shared, replacing is not.
        let held = scratch.hold(0x1 | 0x2);

        let result = store.change(&PAUSE);
        drop(held);

        assert!(matches!(result, Err(SaveError::Failed(_))), "{result:?}");
        assert!(store.view().gestures_enabled);
        assert_eq!(scratch.text(), "{}");
    }

    #[test]
    fn file_that_cannot_be_read_is_not_written_and_tried_again() {
        let scratch = Scratch::new("locked", "{}");
        let mut store = scratch.store();
        let held = scratch.hold(0);

        let result = store.change(&PAUSE);
        assert!(!store.view().file_is_usable);
        assert!(store.reload());
        drop(held);

        assert_eq!(result, Err(SaveError::Refused(Refusal::Unreadable)));
        assert!(!store.reload());
        assert!(store.view().file_is_usable);
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let scratch = Scratch::new("broken", "{");
        let mut store = scratch.store();
        assert!(!store.view().file_is_usable);

        assert_eq!(store.change(&PAUSE), Ok(()));

        assert!(store.view().file_is_usable);
        let kept = fs::read_to_string(scratch.0.join("settings.json.invalid"));
        assert_eq!(kept.expect("the broken text is kept"), "{");
    }

    #[test]
    fn deleted_folder_is_created_again() {
        let scratch = Scratch::new("deleted", "{}");
        let mut store = scratch.store();
        fs::remove_dir_all(&scratch.0).expect("the folder is deleted");

        assert_eq!(store.change(&PAUSE), Ok(()));

        assert_eq!(scratch.text(), "{\n  \"gesturesEnabled\": false\n}\n");
    }

    /// Puts the action Redo on a gesture that is new or replaces another one.
    fn bind(replaces: Option<Gesture>, gesture: Gesture) -> SettingsChange {
        SettingsChange::Bind {
            scope: Scope::Global,
            replaces,
            gesture,
            action: NewAction::Existing(ActionChoice::BuiltIn(GestureAction::Redo)),
        }
    }

    fn is_listed(store: &Store, gesture: &Gesture) -> bool {
        store
            .view()
            .gestures
            .iter()
            .any(|row| row.gesture == *gesture)
    }

    #[test]
    fn gesture_is_added_moved_and_deleted() {
        let scratch = Scratch::new("gesture", "{}");
        let mut store = scratch.store();
        let down = Gesture::new([Direction::Down]);
        let up = Gesture::new([Direction::Up]);

        assert_eq!(store.change(&bind(None, down.clone())), Ok(()));
        assert!(is_listed(&store, &down));

        assert_eq!(store.change(&bind(Some(down.clone()), up.clone())), Ok(()));
        assert!(!is_listed(&store, &down));
        assert!(is_listed(&store, &up));

        let unbind = SettingsChange::Unbind {
            scope: Scope::Global,
            gesture: up.clone(),
        };
        assert_eq!(store.change(&unbind), Ok(()));
        assert!(!is_listed(&store, &up));
    }

    #[test]
    fn refused_gesture_leaves_the_file_alone() {
        let scratch = Scratch::new("taken", "{}");
        let mut store = scratch.store();

        let result = store.change(&bind(None, Gesture::new([Direction::Left])));

        assert!(
            matches!(
                result,
                Err(SaveError::Refused(Refusal::GestureTaken { .. }))
            ),
            "{result:?}"
        );
        assert_eq!(scratch.text(), "{}");
    }

    #[test]
    fn recorded_shortcut_appears_and_goes_with_its_gesture() {
        let scratch = Scratch::new("shortcut", "{}");
        let mut store = scratch.store();
        let down = Gesture::new([Direction::Down]);
        let modifiers = ShortcutModifiers {
            control: true,
            ..ShortcutModifiers::default()
        };
        let keys =
            KeyCombination::new(ShortcutKey::Character('c'), modifiers).expect("a valid shortcut");
        let bind = SettingsChange::Bind {
            scope: Scope::Global,
            replaces: None,
            gesture: down.clone(),
            action: NewAction::Recorded {
                title: "Copy".to_owned(),
                keys,
            },
        };

        assert_eq!(store.change(&bind), Ok(()));
        assert!(is_listed(&store, &down));
        let shortcuts = store.view().user_shortcuts.clone();
        assert_eq!(shortcuts.len(), 1);
        assert_eq!(shortcuts[0].title, "Copy");

        let delete = SettingsChange::DeleteShortcut {
            id: shortcuts[0].id.clone(),
        };
        assert_eq!(store.change(&delete), Ok(()));
        assert!(!is_listed(&store, &down));
        assert!(store.view().user_shortcuts.is_empty());
    }

    #[test]
    fn switched_off_action_stays_in_the_list() {
        let scratch = Scratch::new("switch", "{}");
        let mut store = scratch.store();
        let switch = |enabled| SettingsChange::ActionEnabled {
            action: GestureAction::Back,
            enabled,
        };
        let state = |store: &Store| {
            let left = Gesture::new([Direction::Left]);
            store
                .view()
                .gestures
                .iter()
                .find(|row| row.gesture == left)
                .map(|row| row.state)
        };

        assert_eq!(store.change(&switch(false)), Ok(()));
        assert_eq!(state(&store), Some(RowState::SwitchedOff));

        assert_eq!(store.change(&switch(true)), Ok(()));
        assert_eq!(state(&store), Some(RowState::Active));
    }

    #[test]
    fn a_note_is_saved_and_shown() {
        let scratch = Scratch::new("note", r#"{"future":1}"#);
        let mut store = scratch.store();

        store.note(&SettingsChange::TutorialFinished);

        assert!(store.view().tutorial_finished);
        assert!(scratch.text().contains(r#""future":1"#));
    }

    #[test]
    fn a_note_never_replaces_a_broken_file() {
        let scratch = Scratch::new("note-broken", "{ broken");
        let mut store = scratch.store();

        store.note(&SettingsChange::TutorialFinished);

        assert_eq!(scratch.text(), "{ broken");
        assert!(!scratch.0.join("settings.json.invalid").exists());
    }
}
