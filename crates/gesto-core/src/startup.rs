//! What Gesto opens by itself when it starts.

use crate::{ReleaseVersion, SettingsView};

/// The last version that did not store which notes were seen.
const WITHOUT_NOTE: ReleaseVersion = ReleaseVersion::new(0, 1, 0);

/// What opens. Never more than one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Welcome {
    /// Nothing.
    Nothing,
    /// The tutorial, for a new user.
    Tutorial,
    /// What is new, after an update.
    News,
}

/// What to do at a start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Startup {
    /// What opens.
    pub welcome: Welcome,
    /// The version whose notes count as seen from now on. If it cannot be saved, nothing may open,
    /// because it would open again at every start.
    pub remember: Option<ReleaseVersion>,
}

/// Decides for a start of version `running`. `is_first_start` says that Gesto has never run here.
/// With a settings file that cannot be used nothing happens, because saving would replace it.
pub fn startup(is_first_start: bool, view: &SettingsView, running: ReleaseVersion) -> Startup {
    let nothing = Startup {
        welcome: Welcome::Nothing,
        remember: None,
    };
    if !view.file_is_usable {
        return nothing;
    }
    if is_first_start && view.release_notes_seen.is_none() {
        return Startup {
            welcome: if view.tutorial_finished {
                Welcome::Nothing
            } else {
                Welcome::Tutorial
            },
            remember: Some(running),
        };
    }
    if seen_version(view) < running {
        // The window remembers the version once it shows the notes.
        return Startup {
            welcome: Welcome::News,
            remember: None,
        };
    }
    nothing
}

/// The last version whose notes the user has seen.
pub fn seen_version(view: &SettingsView) -> ReleaseVersion {
    view.release_notes_seen.unwrap_or(WITHOUT_NOTE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileState, Files, Loader};

    const RUNNING: ReleaseVersion = ReleaseVersion::new(0, 3, 0);

    fn view(settings: FileState) -> SettingsView {
        let (loader, _) = Loader::start(Files {
            settings,
            profiles: Vec::new(),
        });
        loader.view()
    }

    fn text(settings: &str) -> SettingsView {
        view(FileState::Text(settings.to_owned()))
    }

    fn result(welcome: Welcome, remember: Option<ReleaseVersion>) -> Startup {
        Startup { welcome, remember }
    }

    #[test]
    fn the_first_start_shows_the_tutorial_and_no_news() {
        assert_eq!(
            startup(true, &view(FileState::Missing), RUNNING),
            result(Welcome::Tutorial, Some(RUNNING))
        );
    }

    #[test]
    fn a_finished_tutorial_does_not_come_back() {
        let view = text(r#"{"tutorialFinished": true}"#);

        assert_eq!(
            startup(true, &view, RUNNING),
            result(Welcome::Nothing, Some(RUNNING))
        );
    }

    #[test]
    fn settings_with_a_seen_version_are_not_a_first_start() {
        // Somebody deleted the load report.
        let view = text(r#"{"releaseNotesSeen": "0.2.0"}"#);

        assert_eq!(startup(true, &view, RUNNING), result(Welcome::News, None));
    }

    #[test]
    fn whoever_comes_from_0_1_0_sees_the_news_and_no_tutorial() {
        for view in [view(FileState::Missing), text("{}")] {
            assert_eq!(startup(false, &view, RUNNING), result(Welcome::News, None));
            assert_eq!(seen_version(&view), ReleaseVersion::new(0, 1, 0));
        }
    }

    #[test]
    fn the_news_of_a_version_come_once() {
        for seen in ["0.3.0", "0.4.0"] {
            let view = text(&format!(r#"{{"releaseNotesSeen": "{seen}"}}"#));

            assert_eq!(
                startup(false, &view, RUNNING),
                result(Welcome::Nothing, None),
                "{seen}"
            );
        }
    }

    #[test]
    fn a_file_that_cannot_be_used_is_left_alone() {
        for is_first_start in [true, false] {
            for settings in [
                FileState::Unreadable,
                FileState::NotUtf8,
                FileState::Text("{".to_owned()),
            ] {
                assert_eq!(
                    startup(is_first_start, &view(settings), RUNNING),
                    result(Welcome::Nothing, None)
                );
            }
        }
    }
}
