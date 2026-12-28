//! Whether the settings file asks for paused gestures, and when that answer changes the running
//! state.

/// The value of `gesturesEnabled` that the settings file had when it was last loaded.
#[derive(Debug)]
pub struct PauseState {
    file_enabled: bool,
}

impl PauseState {
    /// Starts with the value that the first load found.
    pub fn new(file_enabled: bool) -> Self {
        Self { file_enabled }
    }

    /// The file was loaded with `enabled`. Gives the new running state if the value changed since
    /// the last load, and `None` otherwise. A pause from the tray that could not be saved stays in
    /// effect, because an unchanged value does not change anything.
    pub fn loaded(&mut self, enabled: bool) -> Option<bool> {
        if enabled == self.file_enabled {
            None
        } else {
            self.file_enabled = enabled;
            Some(enabled)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_value_changes_nothing() {
        let mut state = PauseState::new(true);

        assert_eq!(state.loaded(true), None);
        assert_eq!(state.loaded(true), None);
    }

    #[test]
    fn changed_value_takes_effect_in_both_directions() {
        let mut state = PauseState::new(true);

        assert_eq!(state.loaded(false), Some(false));
        assert_eq!(state.loaded(true), Some(true));
    }

    #[test]
    fn a_reload_with_the_unchanged_file_keeps_an_unsaved_pause() {
        let mut state = PauseState::new(true);

        // The tray paused, but the file could not be saved, so the file still says true.
        assert_eq!(state.loaded(true), None);
    }
}
