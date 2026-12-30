//! The page for pausing, the trigger and starting at login.

use eframe::egui::{Align, ComboBox, ScrollArea, Ui};
use gesto_core::{SettingsChange, Trigger, TriggerModifiers};

use crate::app::Shared;
use crate::panes::update;
use crate::request::Request;
use crate::trigger_choice::{BUTTONS, with_button, with_modifiers};
use crate::widgets::{icon_button, note, row, section, separator, switch};
use crate::{glyph, texts};

/// General settings.
#[derive(Debug, Default)]
pub struct GeneralPane {
    /// The section about updates has to come into view.
    scroll_to_update: bool,
}

impl GeneralPane {
    /// Creates the page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the page.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                gestures(ui, shared);
                login(ui, shared);
                tutorial(ui, shared);
                if std::mem::take(&mut self.scroll_to_update) {
                    ui.scroll_to_cursor(Some(Align::TOP));
                }
                update::section(ui, shared);
                note(ui, shared.palette, &texts::version());
            });
    }

    /// Scrolls to the section about updates when the page is drawn next.
    pub fn show_update(&mut self) {
        self.scroll_to_update = true;
    }

    /// The user went to another page.
    pub fn leave(&mut self) {}
}

fn gestures(ui: &mut Ui, shared: &mut Shared<'_>) {
    let Shared {
        language,
        palette,
        view,
        ..
    } = *shared;
    let requests = &mut *shared.requests;
    let title = texts::tab_gestures(language);
    section(ui, palette, glyph::GESTURES, title, |ui| {
        let title = texts::recognize(language);
        let hint = texts::recognize_hint(language);
        let clicked = row(ui, palette, title, Some(hint), |ui| {
            switch(ui, palette, view.gestures_enabled, title)
        });
        if clicked {
            let change = SettingsChange::GesturesEnabled(!view.gestures_enabled);
            requests.push(Request::Change(change));
        }
        separator(ui, palette);

        let trigger = view.trigger;
        let mut chosen = trigger;
        let title = texts::trigger(language);
        let hint = texts::trigger_hint(language);
        row(ui, palette, title, Some(hint), |ui| {
            ComboBox::from_id_salt("trigger")
                .selected_text(texts::button(language, trigger.button()))
                .show_ui(ui, |ui| {
                    for button in BUTTONS {
                        let selected = button == trigger.button();
                        let name = texts::button(language, button);
                        if ui.selectable_label(selected, name).clicked() {
                            chosen = with_button(trigger, button);
                        }
                    }
                });
            if trigger != Trigger::default()
                && icon_button(ui, palette, glyph::RESET, texts::reset(language)).clicked()
            {
                chosen = Trigger::default();
            }
        });
        separator(ui, palette);

        let title = texts::trigger_keys(language);
        let hint = texts::trigger_keys_hint(language);
        row(ui, palette, title, Some(hint), |ui| {
            let held = trigger.modifiers();
            // From right to left.
            for (name, on, toggled) in [
                (
                    texts::key_alt(language),
                    held.alt,
                    TriggerModifiers {
                        alt: !held.alt,
                        ..held
                    },
                ),
                (
                    texts::key_shift(language),
                    held.shift,
                    TriggerModifiers {
                        shift: !held.shift,
                        ..held
                    },
                ),
                (
                    texts::key_control(language),
                    held.control,
                    TriggerModifiers {
                        control: !held.control,
                        ..held
                    },
                ),
            ] {
                let next = with_modifiers(trigger, toggled);
                ui.add_enabled_ui(next.is_some(), |ui| {
                    if ui.selectable_label(on, name).clicked()
                        && let Some(next) = next
                    {
                        chosen = next;
                    }
                });
            }
        });
        if trigger.modifiers().alt {
            note(ui, palette, texts::trigger_alt_hint(language));
        }
        if chosen != trigger {
            requests.push(Request::Change(SettingsChange::Trigger(chosen)));
        }
    });
}

fn tutorial(ui: &mut Ui, shared: &mut Shared<'_>) {
    let language = shared.language;
    let palette = shared.palette;
    let requests = &mut *shared.requests;
    let title = texts::tutorial(language);
    section(ui, palette, glyph::TUTORIAL, title, |ui| {
        let start = texts::tutorial_start(language);
        let hint = texts::tutorial_hint(language);
        if row(ui, palette, start, Some(hint), |ui| {
            ui.button(start).clicked()
        }) {
            requests.push(Request::StartTutorial);
        }
    });
}

fn login(ui: &mut Ui, shared: &mut Shared<'_>) {
    let language = shared.language;
    let palette = shared.palette;
    let on = shared.autostart;
    let requests = &mut *shared.requests;
    section(ui, palette, glyph::LOGIN, texts::login(language), |ui| {
        let title = texts::launch_at_login(language);
        if row(ui, palette, title, None, |ui| {
            switch(ui, palette, on, title)
        }) {
            requests.push(Request::Autostart(!on));
        }
    });
}
