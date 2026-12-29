//! The building blocks of the pages: cards, rows, switches and dialogs.

use std::ops::RangeInclusive;
use std::time::Instant;

use eframe::egui::{
    self, Align, Button, Context, CornerRadius, FontId, Frame, Id, Layout, Margin, Modal, Pos2,
    Rect, Response, RichText, Sense, Slider, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

use crate::settle::Settling;
use crate::style::{Palette, icon, semibold};

/// Width kept free for the control at the right of a row.
const CONTROL_WIDTH: f32 = 270.0;
/// Least height of a row.
const ROW_HEIGHT: f32 = 34.0;

/// A heading with a symbol and a card below it.
pub fn section(
    ui: &mut Ui,
    palette: &Palette,
    glyph: char,
    title: &str,
    content: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(icon(glyph, 15.0).color(palette.highlight));
        ui.label(semibold(title, 14.5).color(palette.text));
    });
    card(ui, palette, content);
    ui.add_space(18.0);
}

/// A rounded area over the whole width.
pub fn card(ui: &mut Ui, palette: &Palette, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(palette.card)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

/// A title with an explanation below it, and a control at the right. The first widget that
/// `control` adds stands outermost.
pub fn row<R>(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    subtitle: Option<&str>,
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    let width = ui.available_width();
    let text_width = (width - CONTROL_WIDTH).max(120.0);
    let title_text = ui.painter().layout(
        title.to_owned(),
        FontId::proportional(14.0),
        palette.text,
        text_width,
    );
    let subtitle_text = subtitle.map(|subtitle| {
        ui.painter().layout(
            subtitle.to_owned(),
            FontId::proportional(12.5),
            palette.secondary,
            text_width,
        )
    });
    let gap = 1.0;
    let text_height = title_text.size().y
        + subtitle_text
            .as_ref()
            .map_or(0.0, |text| gap + text.size().y);
    let (_, area) = ui.allocate_space(Vec2::new(width, text_height.max(ROW_HEIGHT)));

    let top = area.center().y - text_height / 2.0;
    let below = top + title_text.size().y + gap;
    ui.painter()
        .galley(Pos2::new(area.left(), top), title_text, palette.text);
    if let Some(text) = subtitle_text {
        ui.painter()
            .galley(Pos2::new(area.left(), below), text, palette.secondary);
    }

    let right = Rect::from_min_max(
        Pos2::new(area.right() - CONTROL_WIDTH, area.top()),
        area.max,
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(title)
            .max_rect(right)
            .layout(Layout::right_to_left(Align::Center)),
    );
    control(&mut child)
}

/// The line between two rows of a card.
pub fn separator(ui: &mut Ui, palette: &Palette) {
    let (_, area) = ui.allocate_space(Vec2::new(ui.available_width(), 5.0));
    ui.painter().hline(
        area.x_range(),
        area.center().y,
        Stroke::new(1.0, palette.separator),
    );
}

/// An explanation in small text over the whole width.
pub fn note(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(palette.secondary));
}

/// A switch. `label` tells switches of one page apart. `true` when the user clicked it; the
/// caller asks for the change, and the switch follows once the setting has changed.
pub fn switch(ui: &mut Ui, palette: &Palette, on: bool, label: &str) -> bool {
    let id = ui.make_persistent_id(("switch", label));
    let (area, response) = ui.allocate_exact_size(Vec2::new(38.0, 20.0), Sense::click());
    let position = ui.ctx().animate_bool_responsive(id, on);
    let fill = palette.control.lerp_to_gamma(palette.accent, position);
    let radius = area.height() / 2.0;
    let painter = ui.painter();
    painter.rect_filled(area, radius, fill);
    let travel = area.width() - 2.0 * radius;
    let center = Pos2::new(area.left() + radius + travel * position, area.center().y);
    painter.circle_filled(center, radius - 2.5, egui::Color32::WHITE);
    if response.has_focus() {
        painter.rect_stroke(
            area.expand(2.0),
            radius + 2.0,
            Stroke::new(1.5, palette.text),
            StrokeKind::Outside,
        );
    }
    response.clicked()
}

/// A symbol that can be clicked, with a hint that says what it does.
pub fn icon_button(ui: &mut Ui, palette: &Palette, glyph: char, label: &str) -> Response {
    let symbol = icon(glyph, 14.0).color(palette.secondary);
    ui.add(
        Button::new(symbol)
            .frame(false)
            .min_size(Vec2::new(24.0, 24.0)),
    )
    .on_hover_text(label)
}

/// The button that a dialog is about.
pub fn main_button(ui: &mut Ui, palette: &Palette, enabled: bool, label: &str) -> Response {
    let text = RichText::new(label).color(palette.on_accent);
    ui.add_enabled(enabled, Button::new(text).fill(palette.accent))
}

/// Widgets at the right end of a line. The first one stands outermost.
pub fn trailing<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), content)
            .inner
    })
    .inner
}

/// What the user did with a dialog.
pub struct Dialog<R> {
    /// The value of its content.
    pub inner: R,
    /// The user pressed Escape or clicked outside.
    pub dismissed: bool,
}

/// A dialog in front of the page.
pub fn dialog<R>(
    ctx: &Context,
    palette: &Palette,
    id: &str,
    width: f32,
    content: impl FnOnce(&mut Ui) -> R,
) -> Dialog<R> {
    let frame = Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.separator))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20));
    let modal = Modal::new(Id::unique(id)).frame(frame).show(ctx, |ui| {
        ui.set_width(width);
        content(ui)
    });
    // A click next to an open list closes only the list, not the dialog.
    let dismissed = modal.should_close() && !modal.any_popup_open;
    Dialog {
        inner: modal.inner,
        dismissed,
    }
}

/// Asks before something is lost. `Some(true)` for `action`, `Some(false)` for `cancel`, `None`
/// while the question is open.
pub fn confirm(
    ctx: &Context,
    palette: &Palette,
    id: &str,
    title: &str,
    text: &str,
    action: &str,
    cancel: &str,
) -> Option<bool> {
    let asked = dialog(ctx, palette, id, 360.0, |ui| {
        ui.label(semibold(title, 15.0).color(palette.text));
        note(ui, palette, text);
        ui.add_space(10.0);
        trailing(ui, |ui| {
            let label = RichText::new(action).color(palette.error);
            let confirmed = ui.button(label).clicked();
            let cancelled = ui.button(cancel).clicked();
            confirmed.then_some(true).or(cancelled.then_some(false))
        })
    });
    asked.inner.or(asked.dismissed.then_some(false))
}

/// The values of a slider.
pub struct Scale {
    /// Smallest and largest value.
    pub range: RangeInclusive<u32>,
    /// Distance between two values.
    pub step: u32,
    /// Whether doubling a value always takes the same way.
    pub logarithmic: bool,
}

/// A slider with its value next to it, for a layout from right to left. Gives the value to save,
/// once it rests.
pub fn slider(
    ui: &mut Ui,
    settling: &mut Settling<u32>,
    saved: u32,
    scale: &Scale,
    shown: impl FnOnce(u32) -> String,
) -> Option<u32> {
    let now = Instant::now();
    let mut value = settling.shown(saved);
    let label = RichText::new(shown(value)).size(13.0);
    ui.add_sized(Vec2::new(64.0, 20.0), egui::Label::new(label));
    let response = ui.add(
        Slider::new(&mut value, scale.range.clone())
            .step_by(f64::from(scale.step))
            .logarithmic(scale.logarithmic)
            .show_value(false),
    );
    if response.changed() {
        settling.propose(value, now);
    }
    settled(ui.ctx(), settling, response.drag_stopped()).filter(|value| *value != saved)
}

/// The value of `settling` that is due. Otherwise the window is drawn again when it is.
pub fn settled<T: Copy + PartialEq>(
    ctx: &Context,
    settling: &mut Settling<T>,
    released: bool,
) -> Option<T> {
    let now = Instant::now();
    let due = settling.take_due(now, released);
    if let Some(wait) = settling.wait(now) {
        ctx.request_repaint_after(wait);
    }
    due
}
