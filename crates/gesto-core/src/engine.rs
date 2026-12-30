use crate::hud::{MAXIMUM_CONTINUATIONS, hud_content};
use crate::{
    BoundAction, Gesture, GesturePoint, HudContent, HudUpdate, KeyCombination, PointerEvent,
    ProfileCatalog, RecognizerConfiguration, StrokeOutcome, StrokeProgress, StrokeTracker,
    TriggerButton, TriggerModifiers, WindowsEffect, windows_effect,
};

/// What the engine runs with: the bindings of every app, the recognizer and whether the HUD is on.
#[derive(Debug)]
pub struct EngineConfiguration {
    /// The bindings of every app.
    pub catalog: ProfileCatalog,
    /// How strokes become directions.
    pub recognizer: RecognizerConfiguration,
    /// Whether the HUD shows the gesture while it is drawn.
    pub hud_enabled: bool,
}

/// The platform could not carry out a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformError;

/// What the engine needs from the operating system.
pub trait Platform {
    /// The key of the frontmost app as returned by [`app_key`](crate::app_key), `None` if it
    /// cannot be determined.
    fn foreground_app(&mut self) -> Option<String>;

    /// Sends a shortcut to the frontmost app, while the modifier keys of the trigger are held.
    fn send_shortcut(
        &mut self,
        keys: &KeyCombination,
        trigger: TriggerModifiers,
    ) -> Result<(), PlatformError>;

    /// Closes the frontmost window, like its close button does.
    fn close_window(&mut self) -> Result<(), PlatformError>;

    /// Opens the settings of Gesto.
    fn open_gesto_settings(&mut self) -> Result<(), PlatformError>;

    /// Repeats the click of `button` that was held back until the stroke was over.
    fn replay_click(
        &mut self,
        button: TriggerButton,
        at: GesturePoint,
    ) -> Result<(), PlatformError>;

    /// Keeps the menu bar of the frontmost app closed after a stroke that held Alt. Only the
    /// platform knows how to do that.
    fn mask_menu(&mut self);

    /// Extends the trail to `to`, or begins it at `start`. Must not block.
    fn draw_trail(&mut self, start: GesturePoint, to: GesturePoint);

    /// Removes the visible trail, before any action of the same event.
    fn hide_trail(&mut self);

    /// Changes what the HUD shows. Must not block or wait for the drawing.
    fn update_hud(&mut self, update: HudUpdate);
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

/// What the engine remembers about the HUD of a stroke.
#[derive(Debug)]
struct StrokeHud {
    /// Where the stroke began.
    start: GesturePoint,
    /// The frontmost app when the HUD appeared.
    app: Option<String>,
    /// The number of directions it shows, `None` for too many.
    directions: Option<usize>,
}

/// Turns pointer events into actions: event, gesture, bindings of the frontmost app, shortcut.
#[derive(Debug)]
pub struct Engine<P> {
    tracker: StrokeTracker,
    catalog: ProfileCatalog,
    platform: P,
    /// Set by `configure`, taken at the next press, so that a stroke ends with the settings it
    /// began with.
    pending: Option<EngineConfiguration>,
    /// The modifier keys held with the press of the current stroke.
    stroke_modifiers: TriggerModifiers,
    hud_enabled: bool,
    /// The HUD of the current stroke, once it is visible.
    hud: Option<StrokeHud>,
}

impl<P: Platform> Engine<P> {
    /// Creates an engine that runs with `configuration`.
    pub fn new(configuration: EngineConfiguration, platform: P) -> Self {
        Self {
            tracker: StrokeTracker::new(configuration.recognizer),
            catalog: configuration.catalog,
            platform,
            pending: None,
            stroke_modifiers: TriggerModifiers::default(),
            hud_enabled: configuration.hud_enabled,
            hud: None,
        }
    }

    /// Replaces the configuration from the next press on. A stroke in progress ends with the
    /// configuration it began with. Several calls before the next press leave the last one.
    pub fn configure(&mut self, configuration: EngineConfiguration) {
        self.pending = Some(configuration);
    }

    /// Feeds the next event and carries out what it completes.
    pub fn handle(&mut self, event: PointerEvent) -> Outcome {
        if let PointerEvent::Down { .. } = event
            && let Some(configuration) = self.pending.take()
        {
            self.catalog = configuration.catalog;
            self.hud_enabled = configuration.hud_enabled;
            self.tracker.configure(configuration.recognizer);
        }
        let moved_to = match event {
            PointerEvent::Move { at } => Some(at),
            _ => None,
        };
        if let PointerEvent::Down { modifiers, .. } = event {
            self.stroke_modifiers = modifiers;
            if modifiers.alt {
                self.platform.mask_menu();
            }
        }
        // Every other event ends a visible trail, which must be gone before anything else happens.
        if moved_to.is_none() && self.tracker.trail_start().is_some() {
            self.platform.hide_trail();
        }
        let stroke = self.tracker.handle(event);
        // Before the trail is drawn, because the app is read here.
        if moved_to.is_some() {
            self.follow_stroke();
        }
        if let Some(to) = moved_to
            && let Some(start) = self.tracker.trail_start()
        {
            self.platform.draw_trail(start, to);
        }
        let result = match stroke {
            StrokeOutcome::Pending => Outcome::Pending,
            StrokeOutcome::Discarded => Outcome::Discarded,
            StrokeOutcome::Click { at, button } => outcome(
                self.platform.replay_click(button, at),
                Outcome::ClickReplayed,
            ),
            StrokeOutcome::Recognized(gesture) => {
                let app = self.platform.foreground_app();
                let result = self.perform(&gesture, app.as_deref());
                // Only now, so that the HUD never holds an action up.
                if let Some(hud) = self.hud.take() {
                    // The stroke is over, so nothing can follow.
                    let content =
                        hud_content(self.catalog.bindings_for(app.as_deref()), gesture, 0);
                    self.platform.update_hud(HudUpdate::Linger {
                        start: hud.start,
                        content,
                    });
                }
                result
            }
        };
        // A stroke that ended in any other way leaves nothing to read.
        if moved_to.is_none() && self.hud.take().is_some() {
            self.platform.update_hud(HudUpdate::Hide);
        }
        // A stroke without a shortcut must not open the menu bar when Alt is released.
        if self.stroke_modifiers.alt
            && matches!(
                result,
                Outcome::ClickReplayed | Outcome::Discarded | Outcome::Unbound | Outcome::Failed
            )
        {
            self.platform.mask_menu();
        }
        result
    }

    /// Updates the HUD if the stroke has gained a direction or has too many by now.
    fn follow_stroke(&mut self) {
        if !self.hud_enabled {
            return;
        }
        let (Some(progress), Some(start)) = (self.tracker.progress(), self.tracker.trail_start())
        else {
            return;
        };
        let directions = match progress {
            StrokeProgress::Directions(directions) => Some(directions.len()),
            StrokeProgress::TooManyDirections => None,
        };
        if self
            .hud
            .as_ref()
            .is_some_and(|hud| hud.directions == directions)
        {
            return;
        }
        let gesture = match progress {
            StrokeProgress::Directions(directions) => {
                Some(Gesture::from_merged(directions.to_vec()))
            }
            StrokeProgress::TooManyDirections => None,
        };
        // The app is asked for once per stroke, because that takes several system calls.
        let app = match self.hud.take() {
            Some(hud) => hud.app,
            None => self.platform.foreground_app(),
        };
        let content = match gesture {
            Some(gesture) => hud_content(
                self.catalog.bindings_for(app.as_deref()),
                gesture,
                MAXIMUM_CONTINUATIONS,
            ),
            None => HudContent::TooManyDirections,
        };
        self.hud = Some(StrokeHud {
            start,
            app,
            directions,
        });
        self.platform.update_hud(HudUpdate::Show { start, content });
    }

    fn perform(&mut self, gesture: &Gesture, app: Option<&str>) -> Outcome {
        let trigger = self.stroke_modifiers;
        let effect = match self.catalog.bindings_for(app).get(gesture) {
            Some(BoundAction::Custom(action)) => {
                let sent = self.platform.send_shortcut(&action.keys, trigger);
                return outcome(sent, Outcome::Performed);
            }
            Some(BoundAction::BuiltIn(action)) => windows_effect(*action),
            Some(BoundAction::System(_) | BoundAction::ActivateApp(_)) | None => None,
        };
        let result = match effect {
            Some(WindowsEffect::Shortcut(keys)) => {
                return outcome(
                    self.platform.send_shortcut(&keys, trigger),
                    Outcome::Performed,
                );
            }
            Some(WindowsEffect::CloseWindow) => self.platform.close_window(),
            Some(WindowsEffect::OpenGestoSettings) => self.platform.open_gesto_settings(),
            None => return Outcome::Unbound,
        };
        // No key is sent, so releasing Alt alone would open the menu bar.
        if trigger.alt {
            self.platform.mask_menu();
        }
        outcome(result, Outcome::Performed)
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
        ActionBindings, CustomAction, GestureAction, HudContent, LauncherApp, ShortcutKey,
        ShortcutModifiers, SpecialKey, SystemFunction, bundled_catalog,
    };

    fn bundled_configuration() -> EngineConfiguration {
        EngineConfiguration {
            catalog: bundled_catalog(),
            recognizer: RecognizerConfiguration::default(),
            hud_enabled: false,
        }
    }

    #[test]
    fn tolerance_decides_which_short_movement_counts() {
        let short_stroke = |minimum_segment_length| {
            let mut platform = FakePlatform::default();
            let recognizer = RecognizerConfiguration::new(minimum_segment_length, 10.0, 8);
            let mut engine = Engine::new(
                EngineConfiguration {
                    catalog: bundled_catalog(),
                    recognizer,
                    hud_enabled: false,
                },
                &mut platform,
            );
            let end = GesturePoint {
                x: START.x + 10.0,
                y: START.y,
            };
            engine.handle(PointerEvent::Down {
                at: START,
                scale: 1.0,
                button: TriggerButton::Right,
                modifiers: TriggerModifiers::default(),
            });
            engine.handle(PointerEvent::Move { at: end });
            engine.handle(PointerEvent::Up { at: end })
        };

        assert_eq!(short_stroke(5.0), Outcome::Performed);
        assert_ne!(short_stroke(20.0), Outcome::Performed);
    }

    #[derive(Debug, PartialEq)]
    enum Call {
        ForegroundApp,
        Send(KeyCombination),
        Click(TriggerButton, GesturePoint),
        MaskMenu,
        CloseWindow,
        OpenGestoSettings,
    }

    #[derive(Default)]
    struct FakePlatform {
        app: Option<&'static str>,
        fails: bool,
        calls: Vec<Call>,
        /// The points of the visible trail, kept apart from `calls`.
        trail: Vec<GesturePoint>,
        hidden: usize,
        hud: Vec<HudUpdate>,
        /// How many calls had been made at each update of the HUD.
        calls_before_hud: Vec<usize>,
    }

    impl FakePlatform {
        fn record(&mut self, call: Call) -> Result<(), PlatformError> {
            assert_eq!(self.trail, [], "an action runs while the trail is visible");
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
            assert_eq!(self.trail, [], "the app is read while the trail is visible");
            self.calls.push(Call::ForegroundApp);
            self.app.map(str::to_owned)
        }

        fn send_shortcut(
            &mut self,
            keys: &KeyCombination,
            _trigger: TriggerModifiers,
        ) -> Result<(), PlatformError> {
            self.record(Call::Send(keys.clone()))
        }

        fn mask_menu(&mut self) {
            self.calls.push(Call::MaskMenu);
        }

        fn close_window(&mut self) -> Result<(), PlatformError> {
            self.record(Call::CloseWindow)
        }

        fn open_gesto_settings(&mut self) -> Result<(), PlatformError> {
            self.record(Call::OpenGestoSettings)
        }

        fn replay_click(
            &mut self,
            button: TriggerButton,
            at: GesturePoint,
        ) -> Result<(), PlatformError> {
            self.record(Call::Click(button, at))
        }

        fn draw_trail(&mut self, start: GesturePoint, to: GesturePoint) {
            if self.trail.is_empty() {
                self.trail.push(start);
            }
            self.trail.push(to);
        }

        fn hide_trail(&mut self) {
            self.hidden += 1;
            self.trail.clear();
        }

        fn update_hud(&mut self, update: HudUpdate) {
            if !matches!(update, HudUpdate::Show { .. }) {
                assert_eq!(self.trail, [], "the HUD ends while the trail is visible");
            }
            self.calls_before_hud.push(self.calls.len());
            self.hud.push(update);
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
            engine.handle(PointerEvent::Down {
                at,
                scale: 1.0,
                button: TriggerButton::Right,
                modifiers: TriggerModifiers::default()
            }),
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

    fn moved(x: f64, y: f64) -> PointerEvent {
        PointerEvent::Move {
            at: GesturePoint { x, y },
        }
    }

    const DOWN: PointerEvent = PointerEvent::Down {
        at: START,
        scale: 1.0,
        button: TriggerButton::Right,
        modifiers: TriggerModifiers {
            control: false,
            shift: false,
            alt: false,
        },
    };

    #[test]
    fn a_command_is_carried_out_without_a_shortcut() {
        for (directions, call) in [
            (&[Down, Right][..], Call::CloseWindow),
            (&[Right, Down, Left, Up], Call::OpenGestoSettings),
        ] {
            let mut platform = in_app("notepad.exe");

            let outcome = draw(
                &mut Engine::new(bundled_configuration(), &mut platform),
                directions,
            );

            assert_eq!(outcome, Outcome::Performed);
            assert_eq!(platform.calls, [Call::ForegroundApp, call]);
        }
    }

    #[test]
    fn a_command_with_alt_masks_the_menu_again() {
        for (directions, call) in [
            (&[Down, Right][..], Call::CloseWindow),
            (&[Right, Down, Left, Up], Call::OpenGestoSettings),
        ] {
            let mut platform = in_app("notepad.exe");

            alt_stroke(
                &mut Engine::new(bundled_configuration(), &mut platform),
                directions,
            );

            assert_eq!(
                platform.calls,
                [Call::MaskMenu, Call::ForegroundApp, call, Call::MaskMenu]
            );
        }
    }

    #[test]
    fn a_failed_command_is_reported_and_not_retried() {
        for (directions, call) in [
            (&[Down, Right][..], Call::CloseWindow),
            (&[Right, Down, Left, Up], Call::OpenGestoSettings),
        ] {
            let mut platform = in_app("notepad.exe");
            platform.fails = true;

            let outcome = draw(
                &mut Engine::new(bundled_configuration(), &mut platform),
                directions,
            );

            assert_eq!(outcome, Outcome::Failed);
            assert_eq!(platform.calls, [Call::ForegroundApp, call]);
        }
    }

    #[test]
    fn the_trail_starts_where_the_button_was_pressed() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(bundled_configuration(), &mut platform);

        engine.handle(DOWN);
        engine.handle(moved(510.0, 500.0));
        assert_eq!(engine.platform.trail, []);
        engine.handle(moved(530.0, 500.0));
        engine.handle(moved(560.0, 500.0));

        let at = |x| GesturePoint { x, y: 500.0 };
        assert_eq!(engine.platform.trail, [START, at(530.0), at(560.0)]);
    }

    #[test]
    fn a_click_shows_and_hides_no_trail() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(bundled_configuration(), &mut platform);

        engine.handle(DOWN);
        engine.handle(moved(505.0, 500.0));
        assert_eq!(engine.platform.trail, []);
        engine.handle(PointerEvent::Up { at: START });

        assert_eq!(platform.hidden, 0);
    }

    #[test]
    fn a_stroke_hides_its_trail_once_before_the_action() {
        let mut platform = in_app("chrome.exe");

        let outcome = draw(
            &mut Engine::new(bundled_configuration(), &mut platform),
            &[Up, Left],
        );

        assert_eq!(outcome, Outcome::Performed);
        assert_eq!(platform.hidden, 1);
    }

    #[test]
    fn a_release_outside_the_radius_without_movement_needs_no_trail() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(bundled_configuration(), &mut platform);

        engine.handle(DOWN);
        engine.handle(PointerEvent::Up {
            at: GesturePoint { x: 600.0, y: 500.0 },
        });

        assert_eq!(platform.hidden, 0);
    }

    #[test]
    fn cancelling_and_pressing_again_hide_the_trail_once() {
        for event in [PointerEvent::Cancel, DOWN] {
            let mut platform = in_app("notepad.exe");
            let mut engine = Engine::new(bundled_configuration(), &mut platform);
            engine.handle(DOWN);
            engine.handle(moved(600.0, 500.0));

            engine.handle(event);
            engine.handle(PointerEvent::Cancel);

            assert_eq!(platform.hidden, 1, "{event:?}");
            assert_eq!(platform.trail, [], "{event:?}");
        }
    }

    #[test]
    fn a_stroke_with_too_many_directions_keeps_its_trail_until_the_end() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        engine.handle(DOWN);
        for step in 0..10 {
            let x = if step % 2 == 0 { 540.0 } else { 500.0 };
            engine.handle(moved(x, 500.0));
        }
        assert_eq!(engine.platform.hidden, 0);
        assert_eq!(engine.platform.trail.len(), 11);

        let outcome = engine.handle(PointerEvent::Up { at: START });

        assert_eq!(outcome, Outcome::Discarded);
        assert_eq!(platform.hidden, 1);
    }

    #[test]
    fn click_is_replayed_without_looking_at_the_app() {
        let mut platform = in_app("chrome.exe");

        let outcome = draw(
            &mut Engine::new(bundled_configuration(), &mut platform),
            &[],
        );

        assert_eq!(outcome, Outcome::ClickReplayed);
        assert_eq!(platform.calls, [Call::Click(TriggerButton::Right, START)]);
    }

    #[test]
    fn profile_of_the_frontmost_app_decides() {
        let mut platform = in_app("chrome.exe");

        let outcome = draw(
            &mut Engine::new(bundled_configuration(), &mut platform),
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
                &mut Engine::new(bundled_configuration(), &mut platform),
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

        let outcome = draw(
            &mut Engine::new(bundled_configuration(), &mut platform),
            &[Down],
        );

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
                &mut Engine::new(
                    EngineConfiguration {
                        catalog: ProfileCatalog::new(global, []),
                        recognizer: RecognizerConfiguration::default(),
                        hud_enabled: false,
                    },
                    &mut platform,
                ),
                &[Down],
            );

            assert_eq!(outcome, Outcome::Unbound);
            assert_eq!(platform.calls, [Call::ForegroundApp]);
        }
    }

    #[test]
    fn cancelled_stroke_does_nothing() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
        });

        assert_eq!(engine.handle(PointerEvent::Cancel), Outcome::Discarded);
        assert_eq!(platform.calls, []);
    }

    #[test]
    fn failure_is_reported_without_a_retry_and_the_next_stroke_works() {
        let mut platform = in_app("notepad.exe");
        platform.fails = true;
        let undo = || control(ShortcutKey::Character('z'));

        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        assert_eq!(draw(&mut engine, &[Up, Left]), Outcome::Failed);
        assert_eq!(draw(&mut engine, &[]), Outcome::Failed);
        engine.platform.fails = false;
        assert_eq!(draw(&mut engine, &[Up, Left]), Outcome::Performed);

        assert_eq!(
            platform.calls,
            [
                Call::ForegroundApp,
                undo(),
                Call::Click(TriggerButton::Right, START),
                Call::ForegroundApp,
                undo()
            ]
        );
    }

    #[test]
    fn configuration_changed_mid_stroke_applies_from_the_next_stroke() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        let left = GesturePoint {
            x: START.x - 100.0,
            y: START.y,
        };
        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
        });
        engine.handle(PointerEvent::Move { at: left });
        engine.configure(EngineConfiguration {
            catalog: ProfileCatalog::new(ActionBindings::new([]), []),
            recognizer: RecognizerConfiguration::default(),
            hud_enabled: false,
        });

        let outcome = engine.handle(PointerEvent::Up { at: left });
        assert_eq!(outcome, Outcome::Performed);
        assert_eq!(draw(&mut engine, &[Left]), Outcome::Unbound);
    }

    #[test]
    fn tolerance_changed_mid_stroke_applies_from_the_next_stroke() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        let end = GesturePoint {
            x: START.x + 10.0,
            y: START.y,
        };
        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
        });
        engine.handle(PointerEvent::Move { at: end });
        engine.configure(EngineConfiguration {
            catalog: bundled_catalog(),
            recognizer: RecognizerConfiguration::new(5.0, 10.0, 8),
            hud_enabled: false,
        });

        // Ten points is inside the old click radius of twenty, so the press is replayed as a click.
        assert_eq!(
            engine.handle(PointerEvent::Up { at: end }),
            Outcome::ClickReplayed
        );
        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
        });
        engine.handle(PointerEvent::Move { at: end });
        assert_eq!(
            engine.handle(PointerEvent::Up { at: end }),
            Outcome::Performed
        );
    }

    #[test]
    fn several_configurations_before_a_stroke_leave_the_last_one() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        engine.configure(EngineConfiguration {
            catalog: ProfileCatalog::new(ActionBindings::new([]), []),
            recognizer: RecognizerConfiguration::default(),
            hud_enabled: false,
        });
        engine.configure(bundled_configuration());

        assert_eq!(draw(&mut engine, &[Left]), Outcome::Performed);
    }

    #[test]
    fn alt_trigger_masks_the_menu_on_the_press_and_after_a_stroke_without_shortcut() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        let alt = TriggerModifiers {
            control: false,
            shift: false,
            alt: true,
        };

        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: alt,
        });
        engine.handle(PointerEvent::Up { at: START });

        assert_eq!(
            platform.calls,
            [
                Call::MaskMenu,
                Call::Click(TriggerButton::Right, START),
                Call::MaskMenu,
            ]
        );
    }

    /// Draws a stroke with the right button while Alt is the trigger's modifier.
    fn alt_stroke<P: Platform>(engine: &mut Engine<P>, directions: &[Direction]) -> Outcome {
        let mut at = START;
        engine.handle(PointerEvent::Down {
            at,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers {
                control: false,
                shift: false,
                alt: true,
            },
        });
        for direction in directions {
            match direction {
                Up => at.y -= 100.0,
                Down => at.y += 100.0,
                Left => at.x -= 100.0,
                Right => at.x += 100.0,
            }
            engine.handle(PointerEvent::Move { at });
        }
        engine.handle(PointerEvent::Up { at })
    }

    fn masks(platform: &FakePlatform) -> usize {
        platform
            .calls
            .iter()
            .filter(|call| **call == Call::MaskMenu)
            .count()
    }

    #[test]
    fn alt_trigger_masks_again_after_a_gesture_without_action_and_a_failed_one() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        assert_eq!(alt_stroke(&mut engine, &[Down]), Outcome::Unbound);
        assert_eq!(masks(engine.platform), 2);

        engine.platform.fails = true;
        assert_eq!(alt_stroke(&mut engine, &[Left]), Outcome::Failed);
        assert_eq!(masks(engine.platform), 4);
    }

    #[test]
    fn alt_trigger_masks_only_on_the_press_when_a_shortcut_was_sent() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);

        assert_eq!(alt_stroke(&mut engine, &[Left]), Outcome::Performed);

        assert_eq!(masks(engine.platform), 1);
    }

    #[test]
    fn alt_trigger_masks_after_a_cancelled_stroke() {
        let mut platform = FakePlatform::default();
        let mut engine = Engine::new(bundled_configuration(), &mut platform);
        engine.handle(PointerEvent::Down {
            at: START,
            scale: 1.0,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers {
                control: false,
                shift: false,
                alt: true,
            },
        });

        assert_eq!(engine.handle(PointerEvent::Cancel), Outcome::Discarded);

        assert_eq!(masks(engine.platform), 2);
    }

    /// What an update of the HUD says. The continuations have tests of their own in `hud`.
    #[derive(Debug, PartialEq)]
    enum Said {
        Show(Gesture, Option<BoundAction>),
        Linger(Gesture, Option<BoundAction>),
        TooMany,
        Hide,
    }

    fn said(platform: &FakePlatform) -> Vec<Said> {
        platform
            .hud
            .iter()
            .cloned()
            .map(|update| match update {
                HudUpdate::Show {
                    content:
                        HudContent::Gesture {
                            gesture, action, ..
                        },
                    ..
                } => Said::Show(gesture, action),
                HudUpdate::Linger {
                    content:
                        HudContent::Gesture {
                            gesture, action, ..
                        },
                    ..
                } => Said::Linger(gesture, action),
                HudUpdate::Show { .. } | HudUpdate::Linger { .. } => Said::TooMany,
                HudUpdate::Hide => Said::Hide,
            })
            .collect()
    }

    fn with_hud() -> EngineConfiguration {
        EngineConfiguration {
            hud_enabled: true,
            ..bundled_configuration()
        }
    }

    fn does(action: GestureAction) -> Option<BoundAction> {
        Some(BoundAction::BuiltIn(action))
    }

    #[test]
    fn each_new_direction_updates_the_hud() {
        let mut platform = in_app("notepad.exe");

        draw(&mut Engine::new(with_hud(), &mut platform), &[Up, Left]);

        let gesture = Gesture::new([Up, Left]);
        assert_eq!(
            said(&platform),
            [
                Said::Show(Gesture::new([Up]), None),
                Said::Show(gesture.clone(), does(GestureAction::Undo)),
                Said::Linger(gesture, does(GestureAction::Undo)),
            ]
        );
        for update in &platform.hud {
            let (HudUpdate::Show { start, .. } | HudUpdate::Linger { start, .. }) = update else {
                panic!("{update:?}");
            };
            assert_eq!(*start, START);
        }
    }

    #[test]
    fn movement_without_a_new_direction_leaves_the_hud_alone() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(with_hud(), &mut platform);

        engine.handle(DOWN);
        for x in [510.0, 530.0, 560.0, 600.0] {
            engine.handle(moved(x, 500.0));
        }

        assert_eq!(platform.hud.len(), 1);
        assert_eq!(platform.calls, [Call::ForegroundApp]);
    }

    #[test]
    fn the_profile_of_the_app_names_the_action() {
        let mut platform = in_app("chrome.exe");
        let gesture = Gesture::new([Up, Left]);
        let expected = bundled_catalog()
            .bindings_for(Some("chrome.exe"))
            .get(&gesture)
            .cloned();
        assert!(matches!(expected, Some(BoundAction::Custom(_))));

        draw(&mut Engine::new(with_hud(), &mut platform), &[Up, Left]);

        assert_eq!(said(&platform)[1], Said::Show(gesture, expected));
    }

    #[test]
    fn the_gesture_lingers_only_after_the_action_ran() {
        let mut platform = in_app("notepad.exe");

        let outcome = draw(&mut Engine::new(with_hud(), &mut platform), &[Up, Left]);

        assert_eq!(outcome, Outcome::Performed);
        assert_eq!(
            platform.calls,
            [
                Call::ForegroundApp,
                Call::ForegroundApp,
                control(ShortcutKey::Character('z'))
            ]
        );
        assert_eq!(platform.calls_before_hud, [1, 1, 3]);
    }

    #[test]
    fn the_lingering_gesture_names_the_action_of_the_app_at_the_release() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(with_hud(), &mut platform);
        engine.handle(DOWN);
        engine.handle(moved(500.0, 400.0));
        engine.handle(moved(400.0, 400.0));
        engine.platform.app = Some("chrome.exe");

        engine.handle(PointerEvent::Up {
            at: GesturePoint { x: 400.0, y: 400.0 },
        });

        let Some(Said::Linger(_, Some(BoundAction::Custom(_)))) = said(&platform).pop() else {
            panic!("{:?}", platform.hud);
        };
    }

    #[test]
    fn a_failed_action_still_leaves_the_recognized_gesture() {
        let mut platform = in_app("notepad.exe");
        platform.fails = true;

        draw(&mut Engine::new(with_hud(), &mut platform), &[Left]);

        let gesture = Gesture::new([Left]);
        assert_eq!(
            said(&platform).pop(),
            Some(Said::Linger(gesture, does(GestureAction::Back)))
        );
    }

    #[test]
    fn a_click_shows_no_hud() {
        let mut platform = in_app("notepad.exe");

        let outcome = draw(&mut Engine::new(with_hud(), &mut platform), &[]);

        assert_eq!(outcome, Outcome::ClickReplayed);
        assert_eq!(platform.hud, []);
        assert_eq!(platform.calls, [Call::Click(TriggerButton::Right, START)]);
    }

    #[test]
    fn actions_windows_cannot_carry_out_have_no_name() {
        let refused = KeyCombination::new(
            ShortcutKey::Character('r'),
            ShortcutModifiers {
                control: true,
                option: true,
                ..ShortcutModifiers::default()
            },
        )
        .expect("the shortcut is valid");
        for action in [
            BoundAction::BuiltIn(GestureAction::QuitApp),
            BoundAction::System(SystemFunction::VolumeUp),
            BoundAction::ActivateApp(LauncherApp {
                bundle_identifier: "notepad.exe".to_owned(),
                name: "Editor".to_owned(),
            }),
            BoundAction::Custom(CustomAction {
                title: "Refused".to_owned(),
                keys: refused,
            }),
        ] {
            let global = ActionBindings::new([(Gesture::new([Down]), action)]);
            let configuration = EngineConfiguration {
                catalog: ProfileCatalog::new(global, []),
                ..with_hud()
            };
            let mut platform = in_app("notepad.exe");

            draw(&mut Engine::new(configuration, &mut platform), &[Down]);

            let gesture = Gesture::new([Down]);
            assert_eq!(
                said(&platform),
                [
                    Said::Show(gesture.clone(), None),
                    Said::Linger(gesture, None)
                ]
            );
        }
    }

    #[test]
    fn too_many_directions_are_said_once_and_hidden_at_the_end() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(with_hud(), &mut platform);
        engine.handle(DOWN);
        for step in 0..12 {
            let x = if step % 2 == 0 { 540.0 } else { 500.0 };
            engine.handle(moved(x, 500.0));
        }

        let outcome = engine.handle(PointerEvent::Up { at: START });

        assert_eq!(outcome, Outcome::Discarded);
        let said = said(&platform);
        // Eight directions, the message and the end.
        assert_eq!(said.len(), 10);
        assert_eq!(said[8..], [Said::TooMany, Said::Hide]);
    }

    #[test]
    fn a_cancelled_or_restarted_stroke_hides_the_hud_at_once() {
        for event in [PointerEvent::Cancel, DOWN] {
            let mut platform = in_app("notepad.exe");
            let mut engine = Engine::new(with_hud(), &mut platform);
            engine.handle(DOWN);
            engine.handle(moved(600.0, 500.0));

            engine.handle(event);
            engine.handle(PointerEvent::Cancel);

            let right = Gesture::new([Right]);
            assert_eq!(
                said(&platform),
                [Said::Show(right, does(GestureAction::Forward)), Said::Hide],
                "{event:?}"
            );
        }
    }

    #[test]
    fn without_the_hud_trail_and_action_stay() {
        let mut platform = in_app("notepad.exe");

        let outcome = draw(
            &mut Engine::new(bundled_configuration(), &mut platform),
            &[Up, Left],
        );

        assert_eq!(outcome, Outcome::Performed);
        assert_eq!(platform.hud, []);
        assert_eq!(platform.hidden, 1);
        assert_eq!(
            platform.calls,
            [Call::ForegroundApp, control(ShortcutKey::Character('z'))]
        );
    }

    #[test]
    fn switching_the_hud_off_applies_from_the_next_stroke() {
        let mut platform = in_app("notepad.exe");
        let mut engine = Engine::new(with_hud(), &mut platform);
        engine.handle(DOWN);
        engine.configure(bundled_configuration());
        engine.handle(moved(400.0, 500.0));
        engine.handle(PointerEvent::Up {
            at: GesturePoint { x: 400.0, y: 500.0 },
        });
        assert_eq!(engine.platform.hud.len(), 2);

        draw(&mut engine, &[Left]);

        assert_eq!(platform.hud.len(), 2);
    }

    #[test]
    fn next_gestures_are_suggested_only_while_drawing() {
        let mut platform = in_app("notepad.exe");

        draw(&mut Engine::new(with_hud(), &mut platform), &[Up]);

        let suggestions: Vec<usize> = platform
            .hud
            .iter()
            .map(|update| match update {
                HudUpdate::Show {
                    content: HudContent::Gesture { continuations, .. },
                    ..
                }
                | HudUpdate::Linger {
                    content: HudContent::Gesture { continuations, .. },
                    ..
                } => continuations.len(),
                _ => panic!("{update:?}"),
            })
            .collect();
        assert_eq!(suggestions, [3, 0]);
    }
}
