//! The page for gestures of single apps: the apps at the left, the gestures of one at the right.

use eframe::egui::{
    Align, Button, CornerRadius, Label, Layout, RichText, ScrollArea, Sense, Ui, UiBuilder, Vec2,
};
use gesto_core::{AppView, BoundAction, Gesture, Scope, SettingsChange};

use crate::app::Shared;
use crate::gesture_cards::{self, CardAction, Cards};
use crate::gesture_editor::GestureEditor;
use crate::program_picker::{Picked, ProgramPicker};
use crate::request::Request;
use crate::style::semibold;
use crate::texts;
use crate::texts::AppQuestion;
use crate::widgets::{card, confirm, note, row, switch};

const LIST_WIDTH: f32 = 190.0;

/// Gestures of single apps.
#[derive(Default)]
pub struct AppsPane {
    /// The key of the app whose gestures are shown. Without one, or if it is gone, the first app.
    selected: Option<String>,
    picker: Option<ProgramPicker>,
    editor: Option<GestureEditor>,
    /// The gesture of the selected app that the user is asked about.
    deleting: Option<Gesture>,
    /// The app whose profile the user is asked about.
    resetting: Option<String>,
}

impl AppsPane {
    /// Creates the page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the page.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        ui.add_enabled_ui(shared.ready.apps, |ui| {
            ui.horizontal_top(|ui| {
                let height = ui.available_height();
                let top_down = Layout::top_down(Align::Min);
                ui.allocate_ui_with_layout(Vec2::new(LIST_WIDTH, height), top_down, |ui| {
                    ui.set_width(LIST_WIDTH);
                    self.list(ui, shared);
                });
                ui.add_space(12.0);
                let rest = Vec2::new(ui.available_width(), height);
                ui.allocate_ui_with_layout(rest, top_down, |ui| {
                    ui.set_width(rest.x);
                    self.detail(ui, shared);
                });
            });
        });
        self.dialogs(ui, shared);
    }

    /// The user went to another page.
    pub fn leave(&mut self) {
        let selected = self.selected.take();
        *self = Self {
            selected,
            ..Self::default()
        };
    }

    /// The app to show.
    fn current<'v>(&self, apps: &'v [AppView]) -> Option<&'v AppView> {
        apps.iter()
            .find(|profile| Some(&profile.app) == self.selected.as_ref())
            .or(apps.first())
    }

    fn list(&mut self, ui: &mut Ui, shared: &Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let apps = &shared.view.apps;
        let current = self.current(apps).map(|profile| profile.app.clone());
        ScrollArea::vertical()
            .id_salt("apps")
            .max_height(ui.available_height() - 44.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if apps.is_empty() {
                    note(ui, palette, texts::no_apps(language));
                }
                for profile in apps {
                    let size = Vec2::new(ui.available_width(), 44.0);
                    let (area, response) = ui.allocate_exact_size(size, Sense::click());
                    let selected = current.as_ref() == Some(&profile.app);
                    let hovered = response.hovered() || response.has_focus();
                    let (title, detail) = if selected {
                        ui.painter()
                            .rect_filled(area, CornerRadius::same(7), palette.accent);
                        (palette.on_accent, palette.on_accent)
                    } else {
                        if hovered {
                            ui.painter()
                                .rect_filled(area, CornerRadius::same(7), palette.control);
                        }
                        (palette.text, palette.secondary)
                    };
                    let inside = area.shrink2(Vec2::new(10.0, 4.0));
                    let mut child = ui.new_child(
                        UiBuilder::new()
                            .id_salt(&profile.app)
                            .max_rect(inside)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    child.spacing_mut().item_spacing.y = 0.0;
                    let name = texts::app_name(language, &profile.app, profile.name.as_deref());
                    child.add(Label::new(RichText::new(name).color(title)).truncate());
                    let kind = RichText::new(kind(profile, shared)).size(12.0);
                    child.add(Label::new(kind.color(detail)).truncate());
                    if response.clicked() {
                        self.selected = Some(profile.app.clone());
                    }
                }
            });
        ui.add_space(6.0);
        if ui.add(Button::new(texts::add_app(language))).clicked() {
            self.picker = Some(ProgramPicker::new());
        }
    }

    fn detail(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let view = shared.view;
        let ready = shared.ready;
        let requests = &mut *shared.requests;
        let Some(profile) = self.current(&view.apps) else {
            note(ui, palette, texts::apps_hint(language));
            return;
        };
        let name = texts::app_name(language, &profile.app, profile.name.as_deref());
        ScrollArea::vertical()
            .id_salt("gestures")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(semibold(name, 18.0).color(palette.text));
                note(ui, palette, &profile.app);
                ui.add_space(6.0);
                if profile.has_file_profile {
                    card(ui, palette, |ui| {
                        let title = texts::profile_enabled(language);
                        let hint = (!profile.is_enabled).then(|| texts::profile_off(language));
                        let clicked = row(ui, palette, title, hint, |ui| {
                            switch(ui, palette, profile.is_enabled, title)
                        });
                        if clicked {
                            requests.push(Request::Change(SettingsChange::AppEnabled {
                                app: profile.app.clone(),
                                enabled: !profile.is_enabled,
                            }));
                        }
                    });
                    ui.add_space(10.0);
                }
                let visible: Vec<usize> = (0..profile.gestures.len()).collect();
                let cards = Cards {
                    rows: &profile.gestures,
                    visible: &visible,
                    can_add: true,
                    has_switches: ready.shortcuts,
                };
                let action = ui
                    .add_enabled_ui(profile.is_enabled, |ui| {
                        gesture_cards::show(ui, palette, language, &cards)
                    })
                    .inner;
                let scope = Scope::App(profile.app.clone());
                match action {
                    None => {}
                    Some(CardAction::Add) => self.editor = Some(GestureEditor::add(scope, view)),
                    Some(CardAction::Change(index)) => {
                        self.editor = profile
                            .gestures
                            .get(index)
                            .map(|row| GestureEditor::change(scope, row, view));
                    }
                    Some(CardAction::Delete(index)) => {
                        self.deleting = profile.gestures.get(index).map(|row| row.gesture.clone());
                    }
                    Some(CardAction::Switch(index, enabled)) => {
                        if let Some(row) = profile.gestures.get(index)
                            && let Some(BoundAction::BuiltIn(action)) = &row.action
                        {
                            requests.push(Request::Change(SettingsChange::ActionEnabled {
                                action: *action,
                                enabled,
                            }));
                        }
                    }
                }
                ui.add_space(10.0);
                note(ui, palette, texts::apps_hint(language));
                ui.add_space(6.0);
                let label = if profile.has_file_profile {
                    texts::reset_profile(language)
                } else {
                    texts::delete_profile(language)
                };
                // An own profile can always be deleted, one from a file only be reset.
                let can_reset = profile.is_changed || !profile.has_file_profile;
                if ui.add_enabled(can_reset, Button::new(label)).clicked() {
                    self.resetting = Some(profile.app.clone());
                }
            });
    }

    fn dialogs(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        let ctx = ui.ctx();
        if let Some(editor) = &mut self.editor
            && !editor.show(ctx, shared)
        {
            self.editor = None;
        }
        if let Some(picker) = &mut self.picker {
            match picker.show(ctx, shared) {
                Picked::Open => {}
                Picked::Closed => self.picker = None,
                Picked::Chosen(program) => {
                    self.picker = None;
                    self.selected = Some(program.app.clone());
                    shared
                        .requests
                        .push(Request::Change(SettingsChange::AddApp {
                            app: program.app,
                            name: Some(program.name),
                        }));
                }
            }
        }
        self.gesture_question(ui, shared);
        self.profile_question(ui, shared);
    }

    fn gesture_question(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let Some(gesture) = self.deleting.clone() else {
            return;
        };
        let Some(profile) = self.current(&shared.view.apps) else {
            self.deleting = None;
            return;
        };
        let title = profile
            .gestures
            .iter()
            .find(|row| row.gesture == gesture)
            .map_or_else(String::new, |row| texts::row_title(language, row));
        let answer = confirm(
            ui.ctx(),
            shared.palette,
            "delete app gesture",
            texts::delete_gesture_question(language),
            &texts::delete_gesture_text(language, &gesture, &title),
            texts::delete(language),
            texts::cancel(language),
        );
        if answer == Some(true) {
            let scope = Scope::App(profile.app.clone());
            let change = SettingsChange::Unbind { scope, gesture };
            shared.requests.push(Request::Change(change));
        }
        if answer.is_some() {
            self.deleting = None;
        }
    }

    fn profile_question(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let Some(app) = self.resetting.clone() else {
            return;
        };
        let Some(profile) = shared.view.apps.iter().find(|profile| profile.app == app) else {
            self.resetting = None;
            return;
        };
        let name = texts::app_name(language, &app, profile.name.as_deref());
        let (question, text, action) = if profile.has_file_profile {
            (
                AppQuestion::Reset,
                texts::reset_profile_text(language),
                texts::reset_action(language),
            )
        } else {
            (
                AppQuestion::Delete,
                texts::delete_profile_text(language),
                texts::delete(language),
            )
        };
        let answer = confirm(
            ui.ctx(),
            shared.palette,
            "reset profile",
            &texts::app_question(language, question, &name),
            text,
            action,
            texts::cancel(language),
        );
        if answer.is_some() {
            self.resetting = None;
        }
        if answer == Some(true) {
            let change = SettingsChange::ResetApp { app };
            shared.requests.push(Request::Change(change));
        }
    }
}

/// The line below the name of an app in the list.
fn kind(profile: &AppView, shared: &Shared<'_>) -> &'static str {
    let language = shared.language;
    match (
        profile.has_file_profile,
        profile.is_enabled,
        profile.is_changed,
    ) {
        (false, _, _) => texts::own_profile(language),
        (true, false, _) => texts::bundled_off(language),
        (true, true, true) => texts::bundled_changed(language),
        (true, true, false) => texts::bundled(language),
    }
}
