//! The dialog that chooses an app from the open programs.

use eframe::egui::{Context, RichText, ScrollArea};
use gesto::open_programs::Program;

use crate::app::Shared;
use crate::request::Request;
use crate::style::semibold;
use crate::texts;
use crate::widgets::{dialog, main_button, note, trailing};

/// How far the user is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// Still choosing.
    Open,
    /// Closed without a choice.
    Closed,
    /// This program was chosen.
    Chosen(Program),
}

/// The open dialog.
#[derive(Debug, Default)]
pub struct ProgramPicker {
    /// The key of the selected program.
    selected: Option<String>,
}

impl ProgramPicker {
    /// Creates the dialog without a selection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the dialog.
    pub fn show(&mut self, ctx: &Context, shared: &mut Shared<'_>) -> Picked {
        if let Some(program) = shared.chosen.take() {
            return Picked::Chosen(program);
        }
        let language = shared.language;
        let palette = shared.palette;
        let programs = shared.programs;
        let requests = &mut *shared.requests;
        let shown = dialog(ctx, palette, "program picker", 420.0, |ui| {
            ui.label(semibold(texts::choose_app(language), 16.0).color(palette.text));
            note(ui, palette, texts::choose_app_hint(language));
            ui.add_space(6.0);
            let mut picked = Picked::Open;
            ScrollArea::vertical()
                .max_height(260.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if programs.is_empty() {
                        note(ui, palette, texts::no_programs(language));
                    }
                    for program in programs {
                        let selected = self.selected.as_ref() == Some(&program.app);
                        let label = format!("{}   ({})", program.name, program.app);
                        let row = ui.selectable_label(selected, label);
                        if row.clicked() {
                            self.selected = Some(program.app.clone());
                        }
                        if row.double_clicked() {
                            picked = Picked::Chosen(program.clone());
                        }
                    }
                });
            ui.add_space(6.0);
            if ui
                .button(RichText::new(texts::other_program(language)))
                .clicked()
            {
                requests.push(Request::ChooseExecutable);
            }
            ui.add_space(6.0);
            trailing(ui, |ui| {
                let chosen = programs
                    .iter()
                    .find(|program| self.selected.as_ref() == Some(&program.app));
                let label = texts::add(language);
                if main_button(ui, palette, chosen.is_some(), label).clicked()
                    && let Some(program) = chosen
                {
                    picked = Picked::Chosen(program.clone());
                }
                if ui.button(texts::cancel(language)).clicked() {
                    picked = Picked::Closed;
                }
            });
            picked
        });
        if shown.dismissed && shown.inner == Picked::Open {
            return Picked::Closed;
        }
        shown.inner
    }
}
