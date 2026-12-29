//! The page for the global gestures and the shortcuts of the user.

use eframe::egui::{Button, RichText, ScrollArea, TextEdit, Ui, Vec2};
use gesto_core::{BoundAction, Gesture, KeyCombination, Scope, SettingsChange, UserShortcut};

use crate::app::Shared;
use crate::gesture_cards::{self, CardAction, Cards};
use crate::gesture_editor::GestureEditor;
use crate::recorder::{Recorded, Recorder};
use crate::request::Request;
use crate::search::GestureQuery;
use crate::style::{icon, semibold};
use crate::widgets::{confirm, icon_button, note, section, separator};
use crate::{glyph, texts};

/// Global gestures and shortcuts.
#[derive(Default)]
pub struct GesturesPane {
    search: String,
    editor: Option<GestureEditor>,
    /// The gesture that the user is asked about.
    deleting: Option<Gesture>,
    shortcuts: ShortcutList,
}

impl GesturesPane {
    /// Creates the page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the page.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !shared.view.gestures_enabled {
                    note(ui, shared.palette, texts::paused_hint(shared.language));
                    ui.add_space(8.0);
                }
                self.search_field(ui, shared);
                ui.add_space(12.0);
                self.cards(ui, shared);
                ui.add_space(20.0);
                self.shortcuts.show(ui, shared);
            });
        let ctx = ui.ctx().clone();
        if let Some(editor) = &mut self.editor
            && !editor.show(&ctx, shared)
        {
            self.editor = None;
        }
        self.question(ui, shared);
    }

    /// The user went to another page. Returns the change that was still being typed.
    pub fn leave(&mut self) -> Option<SettingsChange> {
        self.editor = None;
        self.deleting = None;
        self.shortcuts.leave()
    }

    fn search_field(&mut self, ui: &mut Ui, shared: &Shared<'_>) {
        ui.horizontal(|ui| {
            ui.label(icon(glyph::SEARCH, 14.0).color(shared.palette.secondary));
            let width = ui.available_width() - 40.0;
            let field = ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text(texts::search_hint(shared.language))
                    .desired_width(width),
            );
            if field.has_focus() {
                // Otherwise the recording would take what the user types here.
                self.shortcuts.stop_recording();
            }
            if !self.search.is_empty()
                && icon_button(
                    ui,
                    shared.palette,
                    glyph::CLOSE,
                    texts::close(shared.language),
                )
                .clicked()
            {
                self.search.clear();
            }
        });
    }

    fn cards(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let view = shared.view;
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(icon(glyph::GESTURES, 15.0).color(palette.highlight));
            ui.label(semibold(texts::global_gestures(language), 14.5).color(palette.text));
        });
        note(ui, palette, texts::global_hint(language));
        ui.add_space(4.0);

        let query = GestureQuery::new(&self.search);
        let visible: Vec<usize> = view
            .gestures
            .iter()
            .enumerate()
            .filter(|(_, row)| query.matches(&row.gesture, &texts::row_title(language, row)))
            .map(|(index, _)| index)
            .collect();
        if visible.is_empty() && !query.is_empty() {
            note(ui, palette, texts::no_results(language));
        }
        let ready = shared.ready;
        let action = ui
            .add_enabled_ui(ready.gestures, |ui| {
                let cards = Cards {
                    rows: &view.gestures,
                    visible: &visible,
                    can_add: query.is_empty(),
                    has_switches: ready.shortcuts,
                };
                gesture_cards::show(ui, palette, language, &cards)
            })
            .inner;
        if action.is_some() {
            // The dialog records keys as well, and only one of them may take them.
            self.shortcuts.stop_recording();
        }
        match action {
            None => {}
            Some(CardAction::Add) => self.editor = Some(GestureEditor::add(Scope::Global, view)),
            Some(CardAction::Change(index)) => {
                self.editor = view
                    .gestures
                    .get(index)
                    .map(|row| GestureEditor::change(Scope::Global, row, view));
            }
            Some(CardAction::Delete(index)) => {
                self.deleting = view.gestures.get(index).map(|row| row.gesture.clone());
            }
            Some(CardAction::Switch(index, enabled)) => {
                if let Some(row) = view.gestures.get(index)
                    && let Some(BoundAction::BuiltIn(action)) = &row.action
                {
                    let action = *action;
                    let change = SettingsChange::ActionEnabled { action, enabled };
                    shared.requests.push(Request::Change(change));
                }
            }
        }
    }

    fn question(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let Some(gesture) = self.deleting.clone() else {
            return;
        };
        let row = shared
            .view
            .gestures
            .iter()
            .find(|row| row.gesture == gesture);
        let title = row.map_or_else(String::new, |row| texts::row_title(language, row));
        let answer = confirm(
            ui.ctx(),
            shared.palette,
            "delete gesture",
            texts::delete_gesture_question(language),
            &texts::delete_gesture_text(language, &gesture, &title),
            texts::delete(language),
            texts::cancel(language),
        );
        if answer.is_some() {
            self.deleting = None;
        }
        if answer == Some(true) {
            let scope = Scope::Global;
            let change = SettingsChange::Unbind { scope, gesture };
            shared.requests.push(Request::Change(change));
        }
    }
}

/// What a recording in the list of shortcuts is for.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    New,
    Keys(String),
}

/// The shortcuts of the user, with name, keys and a button to delete each.
#[derive(Default)]
struct ShortcutList {
    /// The id whose name is being typed, and the text so far.
    renaming: Option<(String, String)>,
    target: Option<Target>,
    recorder: Recorder,
    message: Option<&'static str>,
    /// The id that the user is asked about.
    deleting: Option<String>,
}

impl ShortcutList {
    fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let view = shared.view;
        self.take_keys(ui, shared);
        let mut changes = Vec::new();
        section(
            ui,
            palette,
            glyph::KEYBOARD,
            texts::user_shortcuts(language),
            |ui| {
                ui.add_enabled_ui(shared.ready.shortcuts, |ui| {
                    if view.user_shortcuts.is_empty() {
                        note(ui, palette, texts::no_shortcuts(language));
                    }
                    for shortcut in &view.user_shortcuts {
                        changes.extend(self.shortcut(ui, shared, shortcut));
                        separator(ui, palette);
                    }
                    let is_new = self.target == Some(Target::New) && self.recorder.is_recording();
                    let label = if is_new {
                        texts::recording(language)
                    } else {
                        texts::add_shortcut(language)
                    };
                    if ui.add(Button::new(label).selected(is_new)).clicked() {
                        self.record(ui, Target::New);
                    }
                    if self.recorder.is_recording() {
                        note(ui, palette, texts::recording_hint(language));
                    }
                    if let Some(message) = self.message {
                        ui.label(RichText::new(message).size(13.0).color(palette.error));
                    }
                    note(ui, palette, texts::user_shortcuts_hint(language));
                });
            },
        );
        shared
            .requests
            .extend(changes.into_iter().map(Request::Change));
        self.question(ui, shared);
    }

    /// Forgets everything. A name that was typed but not yet confirmed is still a change.
    fn leave(&mut self) -> Option<SettingsChange> {
        let renaming = std::mem::take(self).renaming;
        renaming.map(|(id, title)| SettingsChange::RenameShortcut { id, title })
    }

    /// Ends a recording that the user left by doing something else.
    fn stop_recording(&mut self) {
        self.recorder.stop();
        self.target = None;
        self.message = None;
    }

    /// Starts a recording, or ends the one for the same target.
    fn record(&mut self, ui: &Ui, target: Target) {
        let again = self.recorder.is_recording() && self.target.as_ref() == Some(&target);
        self.message = None;
        if again {
            self.recorder.stop();
            self.target = None;
        } else {
            // A name field that still has the focus would end the recording again.
            ui.memory_mut(|memory| {
                if let Some(focused) = memory.focused() {
                    memory.surrender_focus(focused);
                }
            });
            self.recorder.start(ui.ctx());
            self.target = Some(target);
        }
    }

    fn take_keys(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        match self.recorder.poll(ui.ctx()) {
            None => {}
            Some(Recorded::Cancelled) => {
                self.target = None;
                self.message = None;
            }
            Some(Recorded::Refused(problem)) => {
                self.message = Some(texts::shortcut_problem(shared.language, problem));
            }
            Some(Recorded::Keys(keys)) => {
                self.message = None;
                let change = self
                    .target
                    .take()
                    .map(|target| recorded(shared, target, keys));
                shared.requests.extend(change.map(Request::Change));
            }
        }
    }

    fn shortcut(
        &mut self,
        ui: &mut Ui,
        shared: &Shared<'_>,
        shortcut: &UserShortcut,
    ) -> Option<SettingsChange> {
        let language = shared.language;
        let mut change = None;
        ui.horizontal(|ui| {
            let mut name = match &self.renaming {
                Some((id, text)) if *id == shortcut.id => text.clone(),
                _ => shortcut.title.clone(),
            };
            let field = ui.add(
                TextEdit::singleline(&mut name)
                    .id_salt(("shortcut", &shortcut.id))
                    .char_limit(40)
                    .desired_width(260.0),
            );
            if field.has_focus() {
                // Otherwise the recording would take what the user types here.
                self.stop_recording();
            }
            if field.changed() {
                self.renaming = Some((shortcut.id.clone(), name));
            }
            if field.lost_focus()
                && let Some((id, title)) = self.renaming.take_if(|(id, _)| *id == shortcut.id)
                && title.trim() != shortcut.title
            {
                change = Some(SettingsChange::RenameShortcut { id, title });
            }
            crate::widgets::trailing(ui, |ui| {
                let hint = texts::delete_shortcut(language);
                if icon_button(ui, shared.palette, glyph::DELETE, hint).clicked() {
                    self.stop_recording();
                    self.deleting = Some(shortcut.id.clone());
                }
                let target = Target::Keys(shortcut.id.clone());
                let recording =
                    self.recorder.is_recording() && self.target.as_ref() == Some(&target);
                let label = if recording {
                    texts::recording(language).to_owned()
                } else {
                    texts::shortcut(language, &shortcut.keys)
                };
                let button = Button::new(label)
                    .selected(recording)
                    .min_size(Vec2::new(150.0, 28.0));
                if ui.add(button).clicked() {
                    self.record(ui, target);
                }
            });
        });
        change
    }

    fn question(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let Some(id) = self.deleting.clone() else {
            return;
        };
        let title = shared
            .view
            .user_shortcuts
            .iter()
            .find(|shortcut| shortcut.id == id)
            .map_or("", |shortcut| shortcut.title.as_str());
        let answer = confirm(
            ui.ctx(),
            shared.palette,
            "delete shortcut",
            &texts::delete_shortcut_question(language, title),
            texts::user_shortcuts_hint(language),
            texts::delete(language),
            texts::cancel(language),
        );
        if answer.is_some() {
            self.deleting = None;
        }
        if answer == Some(true) {
            let change = SettingsChange::DeleteShortcut { id };
            shared.requests.push(Request::Change(change));
        }
    }
}

/// The change that a finished recording asks for. A new shortcut is named after its keys.
fn recorded(shared: &Shared<'_>, target: Target, keys: KeyCombination) -> SettingsChange {
    match target {
        Target::New => SettingsChange::AddShortcut {
            title: texts::shortcut(shared.language, &keys),
            keys,
        },
        Target::Keys(id) => SettingsChange::ShortcutKeys { id, keys },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_still_being_typed_is_saved_on_leaving() {
        let mut pane = GesturesPane::new();
        pane.shortcuts.renaming = Some(("id".to_owned(), "Reload".to_owned()));

        let change = pane.leave();

        let expected = SettingsChange::RenameShortcut {
            id: "id".to_owned(),
            title: "Reload".to_owned(),
        };
        assert_eq!(change, Some(expected));
        assert_eq!(pane.leave(), None);
    }
}
