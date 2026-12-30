//! The page for the look of the trail, the HUD and the tolerance of recognition.

use eframe::egui::{ComboBox, ScrollArea, Ui};
use gesto_core::{
    DEFAULT_DIRECTION_TOLERANCE, DIRECTION_TOLERANCE_RANGE, Rgb, SettingsChange, TrailColor,
    TrailLook,
};

use crate::app::Shared;
use crate::request::Request;
use crate::settle::Settling;
use crate::widgets::{Scale, icon_button, row, section, separator, settled, slider, switch};
use crate::{glyph, texts};

/// Trail and recognition. Holds the values that the user is still changing.
#[derive(Debug, Default)]
pub struct AppearancePane {
    width: Settling<u32>,
    color: Settling<TrailColor>,
    arrow_size: Settling<u32>,
    tolerance: Settling<u32>,
}

impl AppearancePane {
    /// Creates the page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the page.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.line(ui, shared);
                hud(ui, shared);
                self.recognition(ui, shared);
            });
    }

    /// The user went to another page. Gives the values that have not been saved yet.
    pub fn leave(&mut self) -> Vec<SettingsChange> {
        let now = std::time::Instant::now();
        let mut changes = Vec::new();
        changes.extend(
            self.width
                .take_due(now, true)
                .map(SettingsChange::TrailWidth),
        );
        changes.extend(
            self.color
                .take_due(now, true)
                .map(SettingsChange::TrailColor),
        );
        changes.extend(
            self.arrow_size
                .take_due(now, true)
                .map(SettingsChange::TrailArrowSize),
        );
        changes.extend(
            self.tolerance
                .take_due(now, true)
                .map(SettingsChange::DirectionTolerance),
        );
        changes
    }

    fn line(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let look = shared.view.trail;
        let default = TrailLook::default();
        let mut change = None;
        section(ui, palette, glyph::LINE, texts::line(language), |ui| {
            row(ui, palette, texts::line_width(language), None, |ui| {
                let scale = Scale {
                    range: TrailLook::WIDTH,
                    step: 1,
                    logarithmic: false,
                };
                if let Some(width) = slider(ui, &mut self.width, look.width, &scale, texts::pixels)
                {
                    change = Some(SettingsChange::TrailWidth(width));
                }
                if look.width != default.width
                    && icon_button(ui, palette, glyph::RESET, texts::reset(language)).clicked()
                {
                    self.width.cancel();
                    change = Some(SettingsChange::TrailWidth(default.width));
                }
            });
            separator(ui, palette);

            row(ui, palette, texts::line_color(language), None, |ui| {
                if let Some(color) = self.color(ui, shared, look.color) {
                    change = Some(SettingsChange::TrailColor(color));
                }
            });
            separator(ui, palette);

            let title = texts::arrow(language);
            let hint = texts::arrow_hint(language);
            let clicked = row(ui, palette, title, Some(hint), |ui| {
                switch(ui, palette, look.arrow, title)
            });
            if clicked {
                change = Some(SettingsChange::TrailArrow(!look.arrow));
            }
            if look.arrow {
                separator(ui, palette);
                row(ui, palette, texts::arrow_size(language), None, |ui| {
                    let scale = Scale {
                        range: TrailLook::ARROW_PERCENT,
                        step: TrailLook::ARROW_STEP,
                        logarithmic: false,
                    };
                    let shown = |value| texts::percent(language, value);
                    let size = slider(ui, &mut self.arrow_size, look.arrow_percent, &scale, shown);
                    if let Some(percent) = size {
                        change = Some(SettingsChange::TrailArrowSize(percent));
                    }
                    if look.arrow_percent != default.arrow_percent
                        && icon_button(ui, palette, glyph::RESET, texts::reset(language)).clicked()
                    {
                        self.arrow_size.cancel();
                        change = Some(SettingsChange::TrailArrowSize(default.arrow_percent));
                    }
                });
            }
        });
        shared.requests.extend(change.map(Request::Change));
    }

    /// The choice between the accent color and an own one, and the button that picks it.
    fn color(&mut self, ui: &mut Ui, shared: &Shared<'_>, saved: TrailColor) -> Option<TrailColor> {
        let language = shared.language;
        let shown = self.color.shown(saved);
        let mut change = None;
        let name = |color| match color {
            TrailColor::Accent => texts::color_accent(language),
            TrailColor::Custom(_) => texts::color_custom(language),
        };
        // An own color starts with the accent color, so that choosing it changes nothing yet.
        let [red, green, blue, _] = shared.palette.accent.to_array();
        let own = match shown {
            TrailColor::Custom(color) => color,
            TrailColor::Accent => Rgb { red, green, blue },
        };
        ComboBox::from_id_salt("color")
            .selected_text(name(shown))
            .show_ui(ui, |ui| {
                for color in [TrailColor::Accent, TrailColor::Custom(own)] {
                    if ui.selectable_label(color == shown, name(color)).clicked() {
                        change = Some(color);
                    }
                }
            });
        if let TrailColor::Custom(color) = shown {
            let mut channels = [color.red, color.green, color.blue];
            if ui.color_edit_button_srgb(&mut channels).changed() {
                let [red, green, blue] = channels;
                let picked = TrailColor::Custom(Rgb { red, green, blue });
                self.color.propose(picked, std::time::Instant::now());
            }
        }
        if change.is_some() {
            self.color.cancel();
        } else {
            change = settled(ui.ctx(), &mut self.color, false);
        }
        change.filter(|color| *color != saved)
    }

    fn recognition(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        /// The named steps, as in Gesto.
        const STEPS: [u32; 3] = [10, 20, 40];
        let language = shared.language;
        let palette = shared.palette;
        let saved = shared.view.direction_tolerance;
        let mut chosen = None;
        let title = texts::recognition(language);
        section(ui, palette, glyph::RECOGNITION, title, |ui| {
            let title = texts::tolerance(language);
            let hint = texts::tolerance_hint(language);
            row(ui, palette, title, Some(hint), |ui| {
                let scale = Scale {
                    range: DIRECTION_TOLERANCE_RANGE,
                    step: 1,
                    logarithmic: true,
                };
                chosen = slider(ui, &mut self.tolerance, saved, &scale, texts::pixels);
                if saved != DEFAULT_DIRECTION_TOLERANCE
                    && icon_button(ui, palette, glyph::RESET, texts::reset(language)).clicked()
                {
                    self.tolerance.cancel();
                    chosen = Some(DEFAULT_DIRECTION_TOLERANCE);
                }
            });
            separator(ui, palette);
            row(ui, palette, texts::tolerance_steps(language), None, |ui| {
                let names = [
                    texts::low(language),
                    texts::medium(language),
                    texts::high(language),
                ];
                // From right to left.
                for (points, name) in STEPS.into_iter().zip(names).rev() {
                    if ui.selectable_label(saved == points, name).clicked() && saved != points {
                        self.tolerance.cancel();
                        chosen = Some(points);
                    }
                }
            });
        });
        let change = chosen.map(SettingsChange::DirectionTolerance);
        shared.requests.extend(change.map(Request::Change));
    }
}

/// The switch for the HUD.
fn hud(ui: &mut Ui, shared: &mut Shared<'_>) {
    let language = shared.language;
    let palette = shared.palette;
    let is_on = shared.view.hud_enabled;
    let mut change = None;
    section(ui, palette, glyph::HUD, texts::hud(language), |ui| {
        let title = texts::hud_enabled(language);
        let hint = texts::hud_hint(language);
        let clicked = row(ui, palette, title, Some(hint), |ui| {
            switch(ui, palette, is_on, title)
        });
        if clicked {
            change = Some(SettingsChange::HudEnabled(!is_on));
        }
    });
    shared.requests.extend(change.map(Request::Change));
}
