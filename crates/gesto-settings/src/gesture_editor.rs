//! The dialog that adds a gesture or changes one, for the global list and for an app.

use eframe::egui::{
    Align2, ComboBox, Context, CornerRadius, Event, FontId, PointerButton, Pos2, RichText, Sense,
    Stroke, TextEdit, Ui, Vec2,
};
use gesto_core::{
    ActionChoice, Direction, Gesture, GestureAction, GestureRow, KeyCombination, NewAction, Scope,
    SettingsChange, SettingsView, windows_shortcut,
};

use crate::app::Shared;
use crate::draft::GestureDraft;
use crate::recorder::{Recorded, Recorder};
use crate::request::Request;
use crate::style::semibold;
use crate::texts;
use crate::widgets::{dialog, main_button, note, trailing};

const WIDTH: f32 = 420.0;
const FIELD_HEIGHT: f32 = 170.0;
/// Longest name of a shortcut, as in Gesto.
const LONGEST_NAME: usize = 40;

/// The open dialog.
pub struct GestureEditor {
    scope: Scope,
    replaces: Option<Gesture>,
    draft: GestureDraft,
    choice: Option<ActionChoice>,
    recorded: Option<KeyCombination>,
    name: String,
    recorder: Recorder,
    message: Option<String>,
    /// A change was asked for, and its outcome is still to come.
    waiting: bool,
}

/// Every position of the pointer since the last frame while `button` was down, so that a fast corner
/// is not lost when drawing is slow. `down` says whether it already was in the last frame.
fn stroke_positions(ui: &Ui, button: PointerButton, mut down: bool) -> Vec<Pos2> {
    ui.input(|input| {
        let mut positions = Vec::new();
        for event in &input.events {
            match event {
                Event::PointerButton {
                    pos,
                    button: changed,
                    pressed,
                    ..
                } if *changed == button => {
                    down = *pressed;
                    positions.push(*pos);
                }
                Event::PointerMoved(position) if down => positions.push(*position),
                _ => {}
            }
        }
        positions
    })
}

impl GestureEditor {
    /// A dialog for a new gesture.
    pub fn add(scope: Scope, view: &SettingsView) -> Self {
        Self::new(scope, None, None, view)
    }

    /// A dialog that changes `row`.
    pub fn change(scope: Scope, row: &GestureRow, view: &SettingsView) -> Self {
        Self::new(scope, Some(row.gesture.clone()), row.choice.clone(), view)
    }

    fn new(
        scope: Scope,
        replaces: Option<Gesture>,
        choice: Option<ActionChoice>,
        view: &SettingsView,
    ) -> Self {
        let gesture = replaces.clone().unwrap_or_else(|| Gesture::new([]));
        Self {
            scope,
            replaces,
            draft: GestureDraft::new(gesture, view.direction_tolerance),
            choice,
            recorded: None,
            name: String::new(),
            recorder: Recorder::default(),
            message: None,
            waiting: false,
        }
    }

    /// Draws the dialog. `false` once it is done.
    pub fn show(&mut self, ctx: &Context, shared: &mut Shared<'_>) -> bool {
        if self.waiting
            && let Some(outcome) = shared.outcome.take()
        {
            self.waiting = false;
            match outcome {
                Ok(()) => return false,
                Err(text) => self.message = Some(text),
            }
        }
        self.take_keys(ctx, shared);
        let palette = shared.palette;
        let shown = dialog(ctx, palette, "gesture editor", WIDTH, |ui| {
            self.heading(ui, shared);
            self.field(ui, shared);
            self.directions(ui, shared);
            ui.add_space(6.0);
            self.action(ui, shared);
            self.remarks(ui, shared);
            ui.add_space(8.0);
            self.buttons(ui, shared)
        });
        !(shown.inner || shown.dismissed)
    }

    fn take_keys(&mut self, ctx: &Context, shared: &Shared<'_>) {
        match self.recorder.poll(ctx) {
            None => {}
            Some(Recorded::Cancelled) => self.message = None,
            Some(Recorded::Refused(problem)) => {
                let text = texts::shortcut_problem(shared.language, problem);
                self.message = Some(text.to_owned());
            }
            Some(Recorded::Keys(keys)) => {
                self.name = texts::shortcut(shared.language, &keys);
                self.recorded = Some(keys);
                self.choice = None;
                self.message = None;
            }
        }
    }

    fn heading(&self, ui: &mut Ui, shared: &Shared<'_>) {
        let palette = shared.palette;
        let title = if self.replaces.is_some() {
            texts::change_gesture(shared.language)
        } else {
            texts::new_gesture(shared.language)
        };
        ui.horizontal(|ui| {
            ui.label(semibold(title, 16.0).color(palette.text));
            trailing(ui, |ui| {
                let arrows = texts::arrows(self.draft.gesture());
                ui.label(RichText::new(arrows).size(20.0).color(palette.highlight));
            });
        });
    }

    fn field(&mut self, ui: &mut Ui, shared: &Shared<'_>) {
        let palette = shared.palette;
        let size = Vec2::new(ui.available_width(), FIELD_HEIGHT);
        let (area, response) = ui.allocate_exact_size(size, Sense::drag());
        let button = PointerButton::Primary;
        let started = response.drag_started_by(button);
        if started {
            self.draft.begin();
        }
        if started || response.dragged_by(button) || response.drag_stopped_by(button) {
            for position in stroke_positions(ui, button, !started) {
                let at = position - area.min;
                self.draft.point(at.x, at.y);
            }
        }
        // The message changes only now: the dialog is centered, so a change of its height during a
        // stroke would move the field under the pointer.
        if response.drag_stopped_by(button) {
            self.message = if self.draft.finish() {
                None
            } else {
                Some(texts::not_recognized(shared.language).to_owned())
            };
        }

        let painter = ui.painter_at(area);
        painter.rect_filled(area, CornerRadius::same(8), palette.control);
        let stroke = self.draft.stroke();
        if stroke.is_empty() {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                texts::draw_here(shared.language),
                FontId::proportional(13.5),
                palette.secondary,
            );
        } else {
            let points: Vec<Pos2> = stroke
                .iter()
                .map(|(x, y)| area.min + Vec2::new(*x, *y))
                .collect();
            let width = shared.view.trail.width as f32;
            painter.line(points, Stroke::new(width, palette.highlight));
        }
    }

    fn directions(&mut self, ui: &mut Ui, shared: &Shared<'_>) {
        ui.horizontal(|ui| {
            for direction in [
                Direction::Left,
                Direction::Up,
                Direction::Down,
                Direction::Right,
            ] {
                let arrow = RichText::new(texts::arrow_of(direction)).size(16.0);
                if ui.button(arrow).clicked() {
                    self.draft.push(direction);
                    self.message = None;
                }
            }
            trailing(ui, |ui| {
                let any = !self.draft.gesture().is_empty();
                let label = texts::remove_last(shared.language);
                if ui
                    .add_enabled(any, eframe::egui::Button::new(label))
                    .clicked()
                {
                    self.draft.remove_last();
                    self.message = None;
                }
            });
        });
    }

    fn action(&mut self, ui: &mut Ui, shared: &Shared<'_>) {
        let language = shared.language;
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 8.0) / 2.0;
            let selected = self.choice.as_ref().map_or_else(
                || texts::choose_action(language).to_owned(),
                |choice| self.choice_title(shared, choice),
            );
            ComboBox::from_id_salt("action")
                .width(width)
                .truncate()
                .selected_text(selected)
                .show_ui(ui, |ui| self.choices(ui, shared));

            let label = if self.recorder.is_recording() {
                texts::recording(language).to_owned()
            } else if let Some(keys) = &self.recorded {
                texts::shortcut(language, keys)
            } else {
                texts::record(language).to_owned()
            };
            let button = eframe::egui::Button::new(label)
                .selected(self.recorder.is_recording())
                .min_size(Vec2::new(width, 28.0));
            if ui.add_enabled(shared.ready.shortcuts, button).clicked() {
                self.message = None;
                if self.recorder.is_recording() {
                    self.recorder.stop();
                } else {
                    self.recorder.start(ui.ctx());
                }
            }
        });
        if self.recorder.is_recording() {
            note(ui, shared.palette, texts::recording_hint(language));
        } else if self.recorded.is_some() {
            ui.horizontal(|ui| {
                ui.label(texts::name(language));
                ui.add(
                    TextEdit::singleline(&mut self.name)
                        .char_limit(LONGEST_NAME)
                        .desired_width(f32::INFINITY),
                );
            });
        }
    }

    /// The list of actions, grouped.
    fn choices(&mut self, ui: &mut Ui, shared: &Shared<'_>) {
        let language = shared.language;
        let built_in = GestureAction::ALL
            .iter()
            .filter(|action| windows_shortcut(**action).is_some())
            .map(|action| ActionChoice::BuiltIn(*action))
            .collect();
        let user = shared
            .view
            .user_shortcuts
            .iter()
            .map(|shortcut| ActionChoice::UserShortcut(shortcut.id.clone()))
            .collect();
        let profile = self
            .offers(shared)
            .map(|title| ActionChoice::ProfileShortcut(title.to_owned()))
            .collect();
        let groups: [(&str, Vec<ActionChoice>); 3] = [
            (texts::group_profile_shortcuts(language), profile),
            (texts::group_actions(language), built_in),
            (texts::group_user_shortcuts(language), user),
        ];
        for (title, choices) in groups {
            if choices.is_empty() {
                continue;
            }
            note(ui, shared.palette, title);
            for choice in choices {
                let name = self.choice_title(shared, &choice);
                let selected = self.choice.as_ref() == Some(&choice);
                if ui.selectable_label(selected, name).clicked() {
                    self.choice = Some(choice);
                    self.recorded = None;
                    self.recorder.stop();
                    self.message = None;
                }
            }
        }
    }

    /// The titles of the shortcuts that the profile of the app offers.
    fn offers<'s>(&self, shared: &Shared<'s>) -> impl Iterator<Item = &'s str> + use<'s> {
        let view = shared.view;
        let app = match &self.scope {
            Scope::Global => None,
            Scope::App(app) => view.apps.iter().find(|profile| profile.app == *app),
        };
        app.into_iter()
            .flat_map(|profile| &profile.shortcuts)
            .map(|shortcut| shortcut.title.as_str())
    }

    fn choice_title(&self, shared: &Shared<'_>, choice: &ActionChoice) -> String {
        match choice {
            ActionChoice::BuiltIn(action) => texts::built_in(shared.language, *action).to_owned(),
            ActionChoice::ProfileShortcut(title) => title.clone(),
            ActionChoice::UserShortcut(id) => shared
                .view
                .user_shortcuts
                .iter()
                .find(|shortcut| shortcut.id == *id)
                .map_or_else(
                    || texts::missing_shortcut(shared.language).to_owned(),
                    |shortcut| shortcut.title.clone(),
                ),
        }
    }

    fn remarks(&self, ui: &mut Ui, shared: &Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let hidden = shared
            .view
            .gestures
            .iter()
            .find(|row| self.scope != Scope::Global && row.gesture == *self.draft.gesture());
        if let Some(row) = hidden {
            let title = texts::row_title(language, row);
            note(ui, palette, &texts::replaces_global(language, &title));
        }
        if let Some(ActionChoice::BuiltIn(action)) = &self.choice
            && shared.view.disabled_actions.contains(action)
        {
            note(ui, palette, texts::action_is_off(language));
        }
        if let Some(message) = &self.message {
            ui.label(RichText::new(message).size(13.0).color(palette.error));
        }
    }

    /// The buttons. `true` when the user cancelled.
    fn buttons(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) -> bool {
        let language = shared.language;
        let complete = !self.draft.gesture().is_empty()
            && (self.choice.is_some() || self.recorded.is_some())
            && !self.recorder.is_recording();
        trailing(ui, |ui| {
            let label = texts::save(language);
            if main_button(ui, shared.palette, complete, label).clicked()
                && let Some(action) = self.new_action()
            {
                self.waiting = true;
                shared.requests.push(Request::Change(SettingsChange::Bind {
                    scope: self.scope.clone(),
                    replaces: self.replaces.clone(),
                    gesture: self.draft.gesture().clone(),
                    action,
                }));
            }
            ui.button(texts::cancel(language)).clicked()
        })
    }

    fn new_action(&self) -> Option<NewAction> {
        if let Some(keys) = &self.recorded {
            return Some(NewAction::Recorded {
                title: self.name.clone(),
                keys: keys.clone(),
            });
        }
        self.choice.clone().map(NewAction::Existing)
    }
}
