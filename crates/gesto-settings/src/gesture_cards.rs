//! The gestures of a page as cards: arrows, action, keys, a switch and a cross.

use eframe::egui::{
    Align2, CornerRadius, FontId, Label, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2,
};
use gesto::tray_menu::Language;
use gesto_core::{BoundAction, GestureRow, RowState};

use crate::style::{Palette, icon_font};
use crate::widgets::{icon_button, switch};
use crate::{glyph, texts};

const MINIMUM_WIDTH: f32 = 200.0;
const HEIGHT: f32 = 84.0;
const GAP: f32 = 12.0;

/// What the user wants to do with the cards. The number is the place in the list of rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    /// Add a gesture.
    Add,
    /// Change this gesture.
    Change(usize),
    /// Delete this gesture.
    Delete(usize),
    /// Switch the action of this gesture on or off.
    Switch(usize, bool),
}

/// Which cards to show.
pub struct Cards<'a> {
    /// All gestures of the page.
    pub rows: &'a [GestureRow],
    /// The places of those to show.
    pub visible: &'a [usize],
    /// Whether the last card adds a gesture.
    pub can_add: bool,
    /// Whether built-in actions get a switch.
    pub has_switches: bool,
}

/// Draws the cards in as many columns as fit.
pub fn show(
    ui: &mut Ui,
    palette: &Palette,
    language: Language,
    cards: &Cards<'_>,
) -> Option<CardAction> {
    let width = ui.available_width();
    let columns = ((width + GAP) / (MINIMUM_WIDTH + GAP)).floor().max(1.0);
    let size = Vec2::new((width - GAP * (columns - 1.0)) / columns, HEIGHT);
    let mut action = None;
    let mut items: Vec<Option<usize>> = cards.visible.iter().copied().map(Some).collect();
    if cards.can_add {
        items.push(None);
    }
    // In a scope of its own, so that the gaps do not reach the rest of the page.
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        for line in items.chunks(columns as usize) {
            ui.horizontal(|ui| {
                for item in line {
                    let chosen = match item {
                        None => add_card(ui, palette, language, size).then_some(CardAction::Add),
                        Some(index) => cards.rows.get(*index).and_then(|row| {
                            gesture_card(
                                ui,
                                palette,
                                language,
                                size,
                                *index,
                                row,
                                cards.has_switches,
                            )
                        }),
                    };
                    action = action.or(chosen);
                }
            });
        }
    });
    action
}

fn add_card(ui: &mut Ui, palette: &Palette, language: Language, size: Vec2) -> bool {
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    let color = if response.hovered() || response.has_focus() {
        palette.highlight
    } else {
        palette.secondary
    };
    let edge = area.shrink(0.5);
    let corners = [
        edge.left_top(),
        edge.right_top(),
        edge.right_bottom(),
        edge.left_bottom(),
        edge.left_top(),
    ];
    let painter = ui.painter();
    painter.extend(Shape::dashed_line(
        &corners,
        Stroke::new(1.0, color),
        5.0,
        4.0,
    ));
    let center = area.center();
    painter.text(
        center - Vec2::new(0.0, 12.0),
        Align2::CENTER_CENTER,
        glyph::ADD,
        icon_font(16.0),
        color,
    );
    painter.text(
        center + Vec2::new(0.0, 12.0),
        Align2::CENTER_CENTER,
        texts::new_gesture(language),
        FontId::proportional(13.5),
        color,
    );
    response.clicked()
}

fn gesture_card(
    ui: &mut Ui,
    palette: &Palette,
    language: Language,
    size: Vec2,
    index: usize,
    row: &GestureRow,
    has_switch: bool,
) -> Option<CardAction> {
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    let active = row.state == RowState::Active;
    let border = if response.hovered() || response.has_focus() {
        palette.accent
    } else {
        palette.separator
    };
    let painter = ui.painter();
    painter.rect(
        area,
        CornerRadius::same(10),
        palette.card,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    // The arrows on a badge of their own.
    let color = if active {
        palette.highlight
    } else {
        palette.secondary
    };
    let arrows = painter.layout_no_wrap(
        texts::arrows(&row.gesture),
        FontId::proportional(17.0),
        color,
    );
    let badge = Rect::from_min_size(
        area.min + Vec2::new(10.0, 9.0),
        arrows.size() + Vec2::new(14.0, 4.0),
    );
    painter.rect_filled(badge, CornerRadius::same(6), palette.control);
    painter.galley(badge.min + Vec2::new(7.0, 2.0), arrows, color);

    let mut chosen = None;
    let corner = Rect::from_min_max(
        Pos2::new(area.right() - 34.0, area.top() + 6.0),
        Pos2::new(area.right() - 6.0, area.top() + 34.0),
    );
    let mut child = ui.new_child(UiBuilder::new().id_salt(("delete", index)).max_rect(corner));
    if icon_button(
        &mut child,
        palette,
        glyph::CLOSE,
        texts::delete_gesture(language),
    )
    .clicked()
    {
        chosen = Some(CardAction::Delete(index));
    }

    let switchable = has_switch
        && matches!(row.action, Some(BoundAction::BuiltIn(_)))
        && row.state != RowState::Unsupported;
    let text_right = area.right() - if switchable { 56.0 } else { 10.0 };
    let text = Rect::from_min_max(
        Pos2::new(area.left() + 12.0, area.top() + 40.0),
        Pos2::new(text_right, area.bottom() - 4.0),
    );
    let title_color = if active {
        palette.text
    } else {
        palette.secondary
    };
    let layout = Layout::top_down(eframe::egui::Align::Min);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(("text", index))
            .max_rect(text)
            .layout(layout),
    );
    child.spacing_mut().item_spacing.y = 1.0;
    let title = RichText::new(texts::row_title(language, row)).size(14.0);
    child.add(Label::new(title.color(title_color)).truncate());
    let detail = RichText::new(texts::row_detail(language, row)).size(12.0);
    child.add(Label::new(detail.color(palette.secondary)).truncate());

    if switchable {
        let place = Rect::from_min_size(
            Pos2::new(area.right() - 48.0, area.bottom() - 32.0),
            Vec2::new(38.0, 20.0),
        );
        let mut child = ui.new_child(UiBuilder::new().id_salt(("switch", index)).max_rect(place));
        if switch(&mut child, palette, active, "action") {
            chosen = Some(CardAction::Switch(index, !active));
        }
    }
    chosen.or(response.clicked().then_some(CardAction::Change(index)))
}
