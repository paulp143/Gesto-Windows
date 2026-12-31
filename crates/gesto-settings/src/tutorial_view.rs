//! The tutorial. It takes the place of the pages while it is open.

use eframe::egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontId, Image, Layout, Painter, Pos2, Rect,
    RichText, ScrollArea, Sense, Shape, Stroke, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2,
};
use gesto::practice::Practice;
use gesto::tray_menu::Language;
use gesto_core::{
    Attempt, Direction, Exercise, SettingsChange, SettingsView, Tutorial, TutorialStep,
};

use crate::app::Shared;
use crate::glyph;
use crate::glyph_path;
use crate::motion::{DEMO_END, appear, demo_progress};
use crate::panes::update;
use crate::practice_field::PracticeField;
use crate::request::Request;
use crate::style::{Palette, icon_font, program_icon, semibold, semibold_font};
use crate::texts;
use crate::widgets::{card, main_button, note, separator};

const STEPS: [TutorialStep; 2] = [TutorialStep::Gestures, TutorialStep::Settings];
/// Least height of the practice field. A smaller window scrolls.
const FIELD_HEIGHT: f32 = 300.0;
/// Size of one entry of the list of exercises, which has three columns.
const ENTRY: Vec2 = Vec2::new(190.0, 28.0);

/// An open tutorial.
pub struct TutorialView {
    tutorial: Tutorial,
    field: PracticeField,
    /// Lives only during the exercises, so that gestures work again afterwards.
    practice: Option<Practice>,
    /// What the last stroke meant.
    last: Option<Attempt>,
    /// The step and the number of solved exercises that are shown, and since when. The
    /// animations start anew with each of them.
    shown: Option<(TutorialStep, usize, f64)>,
    /// The icon of Gesto, loaded with the first frame.
    logo: Option<TextureHandle>,
}

impl TutorialView {
    /// Starts at the first exercise.
    pub fn new(view: &SettingsView) -> Self {
        Self {
            tutorial: Tutorial::new(view),
            field: PracticeField::new(view.direction_tolerance),
            practice: None,
            last: None,
            shown: None,
            logo: None,
        }
    }

    /// Draws the current step. `false` once the tutorial is over.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) -> bool {
        let Some(step) = self.tutorial.step() else {
            return false;
        };
        let age = self.age(ui, step);
        // Above the content, so that a small window never hides them. They share their line with
        // the icon, so they take no room of their own.
        let line = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 28.0));
        let mut corner = ui.new_child(
            UiBuilder::new()
                .max_rect(line)
                .layout(Layout::right_to_left(Align::Center)),
        );
        self.buttons(&mut corner, shared, step);
        // Skipped or done: nothing of the last step is drawn again, not even its last message.
        if self.tutorial.step().is_none() {
            self.practice = None;
            return false;
        }
        self.header(ui, shared, step);
        ui.add_space(14.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match step {
                TutorialStep::Gestures => self.gestures(ui, shared, age),
                TutorialStep::Settings => settings(ui, shared, age),
            });
        if self.tutorial.step() != Some(TutorialStep::Gestures) {
            self.practice = None;
        }
        self.tutorial.step().is_some()
    }

    /// Seconds since this step or exercise came up.
    fn age(&mut self, ui: &Ui, step: TutorialStep) -> f64 {
        let now = ui.input(|input| input.time);
        let solved = self.tutorial.solved();
        let since = match self.shown {
            Some((shown, count, since)) if shown == step && count == solved => since,
            _ => now,
        };
        self.shown = Some((step, solved, since));
        now - since
    }

    fn buttons(&mut self, ui: &mut Ui, shared: &Shared<'_>, step: TutorialStep) {
        let language = shared.language;
        let label = match step {
            TutorialStep::Gestures => texts::tutorial_next(language),
            TutorialStep::Settings => texts::tutorial_done(language),
        };
        let can_go_on = self.tutorial.exercise().is_none();
        if main_button(ui, shared.palette, can_go_on, label).clicked() {
            self.tutorial.advance();
            ui.ctx().request_repaint();
        }
        if ui.button(texts::tutorial_skip(language)).clicked() {
            self.tutorial.skip();
        }
        ui.add_space(10.0);
        // From right to left, so the last step comes first.
        for dot in STEPS.into_iter().rev() {
            let (area, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
            let color = if dot == step {
                shared.palette.accent
            } else {
                shared.palette.secondary.gamma_multiply(0.4)
            };
            ui.painter().circle_filled(area.center(), 3.5, color);
        }
    }

    /// The icon, the title and one sentence, in the middle.
    fn header(&mut self, ui: &mut Ui, shared: &Shared<'_>, step: TutorialStep) {
        let language = shared.language;
        let (title, hint) = match step {
            TutorialStep::Gestures => (
                texts::tutorial_welcome(language),
                texts::tutorial_gestures_hint(language),
            ),
            TutorialStep::Settings => (
                texts::tutorial_settings(language),
                texts::tutorial_settings_hint(language),
            ),
        };
        if self.logo.is_none()
            && let Some(data) = program_icon()
        {
            let size = [data.width as usize, data.height as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, &data.rgba);
            let texture = ui
                .ctx()
                .load_texture("gesto", image, TextureOptions::LINEAR);
            self.logo = Some(texture);
        }
        ui.vertical_centered(|ui| {
            // The tour needs the room, so that the switch for updates is in sight without
            // scrolling.
            if step == TutorialStep::Gestures
                && let Some(logo) = &self.logo
            {
                ui.add(Image::new(logo).fit_to_exact_size(Vec2::splat(56.0)));
            }
            ui.label(semibold(title, 26.0).color(shared.palette.text));
            ui.label(
                RichText::new(hint)
                    .size(14.0)
                    .color(shared.palette.secondary),
            );
        });
    }

    fn gestures(&mut self, ui: &mut Ui, shared: &mut Shared<'_>, age: f64) {
        // Tried again with the next frame if the window was not found.
        if self.practice.is_none() {
            self.practice = Practice::begin(texts::window_title(shared.language));
        }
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
        let content = Content {
            language: shared.language,
            palette: shared.palette,
            tutorial: &self.tutorial,
            last: self.last,
            hint: &hint,
            age,
        };
        let height = ui.available_height().max(FIELD_HEIGHT);
        let stroke = self.field.show(
            ui,
            height,
            trigger,
            &shared.view.trail,
            shared.palette,
            |painter, area| content.paint(painter, area),
        );
        let animating = match self.tutorial.exercise() {
            Some(_) => age < DEMO_END,
            None => appear(age, 0.0, 0.35) < 1.0,
        };
        if animating {
            ui.ctx().request_repaint();
        }
        if let Some(stroke) = stroke {
            self.last = Some(self.tutorial.record(&stroke));
            // The field is already drawn.
            ui.ctx().request_repaint();
        }
    }
}

/// What the practice field shows besides the stroke.
struct Content<'a> {
    language: Language,
    palette: &'a Palette,
    tutorial: &'a Tutorial,
    last: Option<Attempt>,
    /// How to draw, or that the window must be clicked first.
    hint: &'a str,
    age: f64,
}

impl Content<'_> {
    /// The example and what to do at the top, the list of all exercises at the bottom.
    fn paint(&self, painter: &Painter, area: Rect) {
        let palette = self.palette;
        let side = (area.height() * 0.28).clamp(80.0, 120.0);
        let picture = Rect::from_center_size(
            // Far enough down for the arrow of a gesture that ends at the top of its square.
            Pos2::new(area.center().x, area.top() + 36.0 + side / 2.0),
            Vec2::splat(side),
        );
        let title = match self.tutorial.exercise() {
            Some(exercise) => {
                let gesture = exercise.gesture();
                let progress = demo_progress(self.age);
                paint_gesture(
                    painter,
                    picture,
                    gesture.directions(),
                    progress,
                    Stroke::new(6.0, palette.highlight),
                );
                texts::exercise(self.language, exercise)
            }
            None => {
                let radius = 32.0 * (0.4 + 0.6 * appear(self.age, 0.0, 0.35));
                paint_check(painter, picture.center(), radius, palette);
                texts::tutorial_solved(self.language).to_owned()
            }
        };
        let line = |below: f32, text: &str, font: FontId, color: Color32| {
            let at = Pos2::new(area.center().x, picture.bottom() + below);
            painter.text(at, Align2::CENTER_TOP, text, font, color);
        };
        line(12.0, &title, semibold_font(17.0), palette.text);
        // Once all is solved there is nothing left to draw or to judge.
        if self.tutorial.exercise().is_some() {
            line(
                38.0,
                self.hint,
                FontId::proportional(13.0),
                palette.secondary,
            );
            if let Some(last) = self.last
                && let Some(text) = texts::attempt(self.language, last)
            {
                let color = if last == Attempt::Solved {
                    palette.success
                } else {
                    palette.error
                };
                line(62.0, text, semibold_font(14.0), color);
            }
        }
        self.paint_list(painter, area);
    }

    fn paint_list(&self, painter: &Painter, area: Rect) {
        let exercises = self.tutorial.exercises();
        let rows = exercises.len().div_ceil(3);
        let top = area.bottom() - 14.0 - rows as f32 * ENTRY.y;
        // The names fill less than their column, so the columns start a little further right.
        let left = area.center().x - 1.5 * ENTRY.x + 30.0;
        for (place, exercise) in exercises.iter().enumerate() {
            let corner = Pos2::new(
                left + (place % 3) as f32 * ENTRY.x,
                top + (place / 3) as f32 * ENTRY.y,
            );
            self.paint_entry(painter, corner, place, exercise);
        }
    }

    /// A mark, the name and the picture of one exercise.
    fn paint_entry(&self, painter: &Painter, corner: Pos2, place: usize, exercise: &Exercise) {
        let palette = self.palette;
        let solved = self.tutorial.solved();
        let mark = corner + Vec2::new(18.0, ENTRY.y / 2.0);
        let color = if place < solved {
            paint_check(painter, mark, 8.0, palette);
            palette.text
        } else if place == solved {
            painter.circle_stroke(mark, 7.0, Stroke::new(2.0, palette.accent));
            palette.text
        } else {
            painter.circle_stroke(mark, 7.0, Stroke::new(1.5, palette.secondary));
            palette.secondary
        };
        let name = painter.text(
            mark + Vec2::new(16.0, 0.0),
            Align2::LEFT_CENTER,
            texts::exercise_name(self.language, exercise),
            FontId::proportional(14.0),
            color,
        );
        let picture =
            Rect::from_center_size(Pos2::new(name.right() + 18.0, mark.y), Vec2::splat(16.0));
        let gesture = exercise.gesture();
        paint_gesture(
            painter,
            picture,
            gesture.directions(),
            1.0,
            Stroke::new(1.8, color),
        );
    }
}

/// A gesture as one line with a dot at its start and, once it is complete, an arrow at its end.
fn paint_gesture(
    painter: &Painter,
    area: Rect,
    directions: &[Direction],
    progress: f32,
    stroke: Stroke,
) {
    let line = glyph_path::path(directions);
    let points: Vec<Pos2> = glyph_path::partial(&line, progress)
        .into_iter()
        .map(|[x, y]| area.min + Vec2::new(x * area.width(), y * area.height()))
        .collect();
    let Some(&start) = points.first() else {
        return;
    };
    painter.circle_filled(start, stroke.width * 0.9, stroke.color);
    if progress >= 1.0
        && let [.., before, tip] = points[..]
    {
        let back = (before - tip).angle();
        let side = |turn: f32| tip + Vec2::angled(back + turn) * (area.width() * 0.22);
        painter.add(Shape::line(vec![side(0.7), tip, side(-0.7)], stroke));
    }
    painter.add(Shape::line(points, stroke));
}

/// A filled circle with a check mark.
fn paint_check(painter: &Painter, center: Pos2, radius: f32, palette: &Palette) {
    painter.circle_filled(center, radius, palette.success);
    let at = |x: f32, y: f32| center + Vec2::new(x, y) * radius;
    painter.add(Shape::line(
        vec![at(-0.45, 0.02), at(-0.12, 0.35), at(0.48, -0.3)],
        // Dark on the bright green of the dark theme, white on the darker one of the light theme.
        Stroke::new((radius * 0.18).max(1.5), palette.card),
    ));
}

/// The symbol of a page on a tile in the accent color.
fn symbol_tile(ui: &mut Ui, palette: &Palette, symbol: char) {
    let (area, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
    let painter = ui.painter();
    let fill = palette.accent.gamma_multiply(0.2);
    painter.rect_filled(area, CornerRadius::same(8), fill);
    painter.text(
        area.center(),
        Align2::CENTER_CENTER,
        symbol,
        icon_font(16.0),
        palette.highlight,
    );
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
fn settings(ui: &mut Ui, shared: &mut Shared<'_>, age: f64) {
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
    let mut visible = 1.0;
    card(ui, palette, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (place, (symbol, title, text)) in pages.into_iter().enumerate() {
            if place > 0 {
                separator(ui, palette);
            }
            visible = appear(age, place as f64 * 0.08, 0.35);
            ui.scope(|ui| {
                ui.multiply_opacity(visible);
                ui.horizontal(|ui| {
                    symbol_tile(ui, palette, symbol);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(semibold(title, 15.0).color(palette.text));
                        note(ui, palette, text);
                    });
                });
            });
        }
    });
    // The last row is the last one to appear.
    if visible < 1.0 {
        ui.ctx().request_repaint();
    }
    ui.add_space(10.0);
    update::section(ui, shared);
}
