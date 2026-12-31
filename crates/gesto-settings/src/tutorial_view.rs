//! The tutorial. It takes the place of the pages while it is open.

use eframe::egui::{RichText, ScrollArea, Ui};
use gesto::practice::Practice;
use gesto_core::{Attempt, SettingsChange, SettingsView, Tutorial, TutorialStep};

use crate::app::Shared;
use crate::glyph;
use crate::panes::update;
use crate::practice_field::PracticeField;
use crate::request::Request;
use crate::style::{icon, semibold};
use crate::texts;
use crate::widgets::{card, main_button, note, row, separator, trailing};

const STEPS: usize = 2;

/// An open tutorial.
pub struct TutorialView {
    tutorial: Tutorial,
    field: PracticeField,
    /// Lives only during the exercises, so that gestures work again afterwards.
    practice: Option<Practice>,
    /// What the last stroke meant.
    last: Option<Attempt>,
}

impl TutorialView {
    /// Starts at the first exercise.
    pub fn new(view: &SettingsView) -> Self {
        Self {
            tutorial: Tutorial::new(view),
            field: PracticeField::new(view.direction_tolerance),
            practice: None,
            last: None,
        }
    }

    /// Draws the current step. `false` once the tutorial is over.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) -> bool {
        let Some(step) = self.tutorial.step() else {
            return false;
        };
        let (number, title, hint) = match step {
            TutorialStep::Gestures => (
                1,
                texts::tutorial_gestures(shared.language),
                texts::tutorial_gestures_hint(shared.language),
            ),
            TutorialStep::Settings => (
                2,
                texts::tutorial_settings(shared.language),
                texts::tutorial_settings_hint(shared.language),
            ),
        };
        note(
            ui,
            shared.palette,
            &texts::step(shared.language, number, STEPS),
        );
        ui.label(semibold(title, 20.0).color(shared.palette.text));
        note(ui, shared.palette, hint);
        ui.add_space(12.0);
        // Above the content, so that a small window never hides them.
        self.buttons(ui, shared, step);
        // Skipped or done: nothing of the last step is drawn again, not even its last message.
        if self.tutorial.step().is_none() {
            self.practice = None;
            return false;
        }
        ui.add_space(12.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match step {
                TutorialStep::Gestures => self.gestures(ui, shared),
                TutorialStep::Settings => settings(ui, shared),
            });
        if self.tutorial.step() != Some(TutorialStep::Gestures) {
            self.practice = None;
        }
        self.tutorial.step().is_some()
    }

    fn buttons(&mut self, ui: &mut Ui, shared: &Shared<'_>, step: TutorialStep) {
        let language = shared.language;
        let label = match step {
            TutorialStep::Gestures => texts::tutorial_next(language),
            TutorialStep::Settings => texts::tutorial_done(language),
        };
        let can_go_on = self.tutorial.exercise().is_none();
        trailing(ui, |ui| {
            if main_button(ui, shared.palette, can_go_on, label).clicked() {
                self.tutorial.advance();
                ui.ctx().request_repaint();
            }
            if ui.button(texts::tutorial_skip(language)).clicked() {
                self.tutorial.skip();
            }
        });
    }

    fn gestures(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        // Tried again with the next frame if the window was not found.
        if self.practice.is_none() {
            self.practice = Practice::begin(texts::window_title(shared.language));
        }
        self.progress(ui, shared);
        ui.add_space(8.0);
        if !shared.gesto_runs {
            self.field.reset();
            obstacle(
                ui,
                shared,
                texts::practice_not_running(shared.language),
                texts::practice_start(shared.language),
                Request::StartGesto,
            );
            return;
        }
        if !shared.view.gestures_enabled {
            self.field.reset();
            obstacle(
                ui,
                shared,
                texts::practice_paused(shared.language),
                texts::practice_resume(shared.language),
                Request::Change(SettingsChange::GesturesEnabled(true)),
            );
            return;
        }
        let trigger = shared.view.trigger;
        let focused = ui.ctx().input(|input| input.focused);
        let hint = if focused {
            texts::draw_with(shared.language, trigger)
        } else {
            // Strokes now would reach the app behind, so the field waits for a click into it.
            self.field.reset();
            texts::tutorial_click_first(shared.language).to_owned()
        };
        let stroke = self
            .field
            .show(ui, trigger, &shared.view.trail, shared.palette, &hint);
        if let Some(stroke) = stroke {
            self.last = Some(self.tutorial.record(&stroke));
            // The progress above the field is already drawn.
            ui.ctx().request_repaint();
        }
        ui.add_space(8.0);
        let failed = !matches!(self.last, None | Some(Attempt::Solved | Attempt::Ignored));
        let color = if failed {
            shared.palette.error
        } else {
            shared.palette.text
        };
        let text = if self.tutorial.exercise().is_none() {
            Some(texts::tutorial_solved(shared.language))
        } else {
            self.last
                .and_then(|attempt| texts::attempt(shared.language, attempt))
        };
        if let Some(text) = text {
            ui.label(RichText::new(text).size(14.0).color(color));
        }
    }

    /// All exercises as arrows, and what to draw now.
    fn progress(&self, ui: &mut Ui, shared: &Shared<'_>) {
        let palette = shared.palette;
        ui.horizontal(|ui| {
            for (place, exercise) in self.tutorial.exercises().iter().enumerate() {
                let color = if place < self.tutorial.solved() {
                    palette.highlight
                } else if place == self.tutorial.solved() {
                    palette.text
                } else {
                    palette.secondary
                };
                let arrows = texts::arrows(&exercise.gesture());
                ui.label(RichText::new(arrows).size(20.0).color(color));
                ui.add_space(10.0);
            }
        });
        if let Some(exercise) = self.tutorial.exercise() {
            let text = texts::exercise(shared.language, exercise);
            ui.label(semibold(text, 16.0).color(palette.text));
        }
    }
}

/// Says why practicing is not possible, with a button that changes it.
fn obstacle(ui: &mut Ui, shared: &mut Shared<'_>, text: &str, label: &str, request: Request) {
    let palette = shared.palette;
    let mut wanted = false;
    card(ui, palette, |ui| {
        ui.label(RichText::new(text).size(14.0).color(palette.text));
        ui.add_space(6.0);
        wanted = main_button(ui, palette, true, label).clicked();
    });
    if wanted {
        shared.requests.push(request);
    }
}

/// What each page is for, and the switch for updates, which is off and hard to find otherwise.
fn settings(ui: &mut Ui, shared: &mut Shared<'_>) {
    let language = shared.language;
    let palette = shared.palette;
    let pages = [
        (
            glyph::GENERAL,
            texts::tab_general(language),
            texts::tour_general(language),
        ),
        (
            glyph::APPEARANCE,
            texts::tab_appearance(language),
            texts::tour_appearance(language),
        ),
        (
            glyph::GESTURES,
            texts::tab_gestures(language),
            texts::tour_gestures(language),
        ),
        (
            glyph::APPS,
            texts::tab_apps(language),
            texts::tour_apps(language),
        ),
        (
            glyph::BLOCKED,
            texts::tab_blocked(language),
            texts::tour_blocked(language),
        ),
    ];
    card(ui, palette, |ui| {
        for (place, (symbol, title, text)) in pages.into_iter().enumerate() {
            if place > 0 {
                separator(ui, palette);
            }
            row(ui, palette, title, Some(text), |ui| {
                ui.label(icon(symbol, 18.0).color(palette.highlight));
            });
        }
    });
    ui.add_space(18.0);
    update::section(ui, shared);
}
