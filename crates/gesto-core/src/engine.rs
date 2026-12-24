use crate::{
    BoundAction, Gesture, GesturePoint, KeyCombination, PointerEvent, ProfileCatalog,
    RecognizerConfiguration, StrokeOutcome, StrokeTracker, windows_shortcut,
};

/// The platform could not carry out a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformError;

/// What the engine needs from the operating system.
pub trait Platform {
    /// The key of the frontmost app as returned by [`app_key`](crate::app_key), `None` if it
    /// cannot be determined.
    fn foreground_app(&mut self) -> Option<String>;

    /// Sends a shortcut to the frontmost app.
    fn send_shortcut(&mut self, keys: &KeyCombination) -> Result<(), PlatformError>;

    /// Repeats the click that was held back until the stroke was over.
    fn replay_click(&mut self, at: GesturePoint) -> Result<(), PlatformError>;
}

/// What an event led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The stroke goes on, or there is none.
    Pending,
    /// The stroke was cancelled or had too many directions.
    Discarded,
    /// The stroke was a click and has been replayed.
    ClickReplayed,
    /// The gesture triggers nothing in the frontmost app.
    Unbound,
    /// The action was carried out.
    Performed,
    /// The platform reported an error. Nothing is retried.
    Failed,
}

/// Turns pointer events into actions: event, gesture, bindings of the frontmost app, shortcut.
#[derive(Debug)]
pub struct Engine<P> {
    tracker: StrokeTracker,
    catalog: ProfileCatalog,
    platform: P,
}

impl<P: Platform> Engine<P> {
    /// Creates an engine with the default recognizer configuration.
    pub fn new(catalog: ProfileCatalog, platform: P) -> Self {
        Self {
            tracker: StrokeTracker::new(RecognizerConfiguration::default()),
            catalog,
            platform,
        }
    }

    /// Feeds the next event and carries out what it completes.
    pub fn handle(&mut self, event: PointerEvent) -> Outcome {
        match self.tracker.handle(event) {
            StrokeOutcome::Pending => Outcome::Pending,
            StrokeOutcome::Discarded => Outcome::Discarded,
            StrokeOutcome::Click { at } => {
                outcome(self.platform.replay_click(at), Outcome::ClickReplayed)
            }
            StrokeOutcome::Recognized(gesture) => self.perform(&gesture),
        }
    }

    fn perform(&mut self, gesture: &Gesture) -> Outcome {
        let app = self.platform.foreground_app();
        let built_in;
        let keys = match self.catalog.bindings_for(app.as_deref()).get(gesture) {
            Some(BoundAction::Custom(action)) => Some(&action.keys),
            Some(BoundAction::BuiltIn(action)) => {
                built_in = windows_shortcut(*action);
                built_in.as_ref()
            }
            Some(BoundAction::System(_) | BoundAction::ActivateApp(_)) | None => None,
        };
        match keys {
            Some(keys) => outcome(self.platform.send_shortcut(keys), Outcome::Performed),
            None => Outcome::Unbound,
        }
    }
}

fn outcome(result: Result<(), PlatformError>, success: Outcome) -> Outcome {
    match result {
        Ok(()) => success,
        Err(PlatformError) => Outcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{self, Down, Left, Right, Up};
    use crate::{
        ActionBindings, GestureAction, LauncherApp, ShortcutKey, ShortcutModifiers, SpecialKey,
        SystemFunction, bundled_catalog,
    };

    #[derive(Debug, PartialEq)]
    enum Call {
        ForegroundApp,
        Send(KeyCombination),
        Click(GesturePoint),
    }

    #[derive(Default)]
    struct FakePlatform {
        app: Option<&'static str>,
        fails: bool,
        calls: Vec<Call>,
    }

    impl FakePlatform {
        fn record(&mut self, call: Call) -> Result<(), PlatformError> {
            self.calls.push(call);
            if self.fails {
                Err(PlatformError)
            } else {
                Ok(())
            }
        }
    }

    impl Platform for &mut FakePlatform {
        fn foreground_app(&mut self) -> Option<String> {
            self.calls.push(Call::ForegroundApp);
            self.app.map(str::to_owned)
        }

        fn send_shortcut(&mut self, keys: &KeyCombination) -> Result<(), PlatformError> {
            self.record(Call::Send(keys.clone()))
        }

        fn replay_click(&mut self, at: GesturePoint) -> Result<(), PlatformError> {
            self.record(Call::Click(at))
        }
    }

    const START: GesturePoint = GesturePoint { x: 500.0, y: 500.0 };

    fn in_app(app: &'static str) -> FakePlatform {
        FakePlatform {
            app: Some(app),
            ..FakePlatform::default()
        }
    }

    /// Draws a stroke of 100 pixels per direction and returns the outcome of the release.
    fn draw<P: Platform>(engine: &mut Engine<P>, directions: &[Direction]) -> Outcome {
        let mut at = START;
        assert_eq!(
            engine.handle(PointerEvent::Down { at, scale: 1.0 }),
            Outcome::Pending
        );
        for direction in directions {
            match direction {
                Up => at.y -= 100.0,
                Down => at.y += 100.0,
                Left => at.x -= 100.0,
                Right => at.x += 100.0,
            }
            assert_eq!(engine.handle(PointerEvent::Move { at }), Outcome::Pending);
        }
        engine.handle(PointerEvent::Up { at })
    }

    fn control(key: ShortcutKey) -> Call {
        let modifiers = ShortcutModifiers {
            control: true,
            ..ShortcutModifiers::default()
        };
        Call::Send(KeyCombination::new(key, modifiers).expect("the shortcut is valid"))
    }

    #[test]
    fn click_is_replayed_without_looking_at_the_app() {
        let mut platform = in_app("chrome.exe");

        let outcome = draw(&mut Engine::new(bundled_catalog(), &mut platform), &[]);

        assert_eq!(outcome, Outcome::ClickReplayed);
        assert_eq!(platform.calls, [Call::Click(START)]);
    }

    #[test]
    fn profile_of_the_frontmost_app_decides() {
        let mut platform = in_app("chrome.exe");

        let outcome = draw(
            &mut Engine::new(bundled_catalog(), &mut platform),
            &[Up, Left],
        );

        assert_eq!(outcome, Outcome::Performed);
        assert_eq!(
            platform.calls,
            [
                Call::ForegroundApp,
                control(ShortcutKey::Special(SpecialKey::PageUp))
            ]
        );
    }

    #[test]
    fn global_gestures_apply_in_other_and_unknown_apps() {
        for app in [Some("notepad.exe"), None] {
            let mut platform = FakePlatform {
                app,
                ..FakePlatform::default()
            };

            let outcome = draw(
                &mut Engine::new(bundled_catalog(), &mut platform),
                &[Up, Left],
            );

            assert_eq!(outcome, Outcome::Performed);
            assert_eq!(
                platform.calls,
                [Call::ForegroundApp, control(ShortcutKey::Character('z'))]
            );
        }
    }

    #[test]
    fn unbound_gesture_sends_nothing() {
        let mut platform = in_app("notepad.exe");

        let outcome = draw(&mut Engine::new(bundled_catalog(), &mut platform), &[Down]);

        assert_eq!(outcome, Outcome::Unbound);
        assert_eq!(platform.calls, [Call::ForegroundApp]);
    }

    #[test]
    fn actions_this_version_cannot_carry_out_are_unbound() {
        let app = LauncherApp {
            bundle_identifier: "notepad.exe".to_owned(),
            name: "Editor".to_owned(),
        };
        for action in [
            BoundAction::BuiltIn(GestureAction::QuitApp),
            BoundAction::System(SystemFunction::VolumeUp),
            BoundAction::ActivateApp(app),
        ] {
            let global = ActionBindings::new([(Gesture::new([Down]), action)]);
            let mut platform = in_app("notepad.exe");

            let outcome = draw(
                &mut Engine::new(ProfileCatalog::new(global, []), &mut platform),
                &[Down],
            );

            assert_eq!(outcome, Outcome::Unbound);
            assert_eq!(platform.calls, [Call::ForegroundApp]);
        }
    }

    #[test]
    fn cancelled_stroke_does_nothing() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(bundled_catalog(), &mut platform);
        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
        });

        assert_eq!(engine.handle(PointerEvent::Cancel), Outcome::Discarded);
        assert_eq!(platform.calls, []);
    }

    #[test]
    fn failure_is_reported_without_a_retry_and_the_next_stroke_works() {
        let mut platform = in_app("notepad.exe");
        platform.fails = true;
        let undo = || control(ShortcutKey::Character('z'));

        let mut engine = Engine::new(bundled_catalog(), &mut platform);
        assert_eq!(draw(&mut engine, &[Up, Left]), Outcome::Failed);
        assert_eq!(draw(&mut engine, &[]), Outcome::Failed);
        engine.platform.fails = false;
        assert_eq!(draw(&mut engine, &[Up, Left]), Outcome::Performed);

        assert_eq!(
            platform.calls,
            [
                Call::ForegroundApp,
                undo(),
                Call::Click(START),
                Call::ForegroundApp,
                undo()
            ]
        );
    }
}
