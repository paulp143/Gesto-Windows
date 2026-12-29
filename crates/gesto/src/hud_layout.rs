//! Where the HUD and its texts go. Free of Windows calls, so that it is tested on every platform.

use gesto_core::PixelRect;

// All lengths are in pixels at 100 %. The values are those of Gesto for macOS.
const PADDING_X: f32 = 16.0;
const PADDING_Y: f32 = 10.0;
const MINIMUM_WIDTH: f32 = 64.0;
/// Keeps long names from covering the whole screen.
const MAXIMUM_WIDTH: f32 = 640.0;
/// Between the arrows and the name of the action.
const NAME_SPACING: f32 = 10.0;
/// Above every hint.
const HINT_SPACING: f32 = 4.0;
/// Between the box and the lower edge of the work area.
const BOTTOM_MARGIN: f32 = 24.0;

/// The size of a text in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// The sizes of all texts.
#[derive(Clone, Debug, PartialEq)]
pub struct HudSizes {
    /// The arrows.
    pub title: Size,
    /// The name of the action, if there is one.
    pub name: Option<Size>,
    /// The possible next gestures.
    pub hints: Vec<Size>,
}

/// Where everything goes. The positions are upper left corners, relative to that of `area`.
#[derive(Clone, Debug, PartialEq)]
pub struct HudLayout {
    /// The box in screen pixels.
    pub area: PixelRect,
    /// The arrows.
    pub title: (f32, f32),
    /// The name of the action.
    pub name: Option<(f32, f32)>,
    /// The possible next gestures.
    pub hints: Vec<(f32, f32)>,
}

/// The widest a line may be on a screen with this work area.
pub fn content_width(work: PixelRect, scale: f64) -> f32 {
    let scale = scale as f32;
    (box_limit(work, scale) - 2.0 * PADDING_X * scale).max(0.0)
}

/// What is left of a line of `content` pixels for the name, beside arrows of `title` pixels.
pub fn name_width(content: f32, title: f32, scale: f64) -> f32 {
    (content - title - NAME_SPACING * scale as f32).max(0.0)
}

/// Places the box at the bottom center of the work area. Arrows and name form a centered line;
/// the hints below share their left edge and are centered as a block.
pub fn layout(work: PixelRect, scale: f64, sizes: &HudSizes) -> HudLayout {
    let scale = scale as f32;
    let (padding_x, padding_y) = (PADDING_X * scale, PADDING_Y * scale);
    let name_spacing = NAME_SPACING * scale;
    let hint_spacing = HINT_SPACING * scale;

    let title = sizes.title;
    let line_width = title.width + sizes.name.map_or(0.0, |name| name_spacing + name.width);
    let line_height = title.height.max(sizes.name.map_or(0.0, |name| name.height));
    let hints_width = sizes
        .hints
        .iter()
        .map(|hint| hint.width)
        .fold(0.0, f32::max);
    let hints_height: f32 = sizes
        .hints
        .iter()
        .map(|hint| hint_spacing + hint.height)
        .sum();

    let width = (line_width.max(hints_width) + 2.0 * padding_x)
        .max(MINIMUM_WIDTH * scale)
        .min(box_limit(work, scale))
        .ceil();
    let height = (line_height + hints_height + 2.0 * padding_y).ceil();
    let left = work.left + (work.width() - width as i32) / 2;
    let top = (work.bottom - (BOTTOM_MARGIN * scale).round() as i32 - height as i32).max(work.top);

    let centered = |inner: f32| ((width - inner) / 2.0).max(padding_x);
    let line_left = centered(line_width);
    let middle = |inner: f32| padding_y + (line_height - inner) / 2.0;
    let hints_left = centered(hints_width);
    let mut below = padding_y + line_height;
    HudLayout {
        area: PixelRect {
            left,
            top,
            right: left + width as i32,
            bottom: top + height as i32,
        },
        title: (line_left, middle(title.height)),
        name: sizes
            .name
            .map(|name| (line_left + title.width + name_spacing, middle(name.height))),
        hints: sizes
            .hints
            .iter()
            .map(|hint| {
                let at = (hints_left, below + hint_spacing);
                below = at.1 + hint.height;
                at
            })
            .collect(),
    }
}

/// The widest the box may be.
fn box_limit(work: PixelRect, scale: f32) -> f32 {
    (MAXIMUM_WIDTH * scale).min(work.width() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: PixelRect = PixelRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    fn size(width: f32, height: f32) -> Size {
        Size { width, height }
    }

    fn title_only(width: f32, height: f32) -> HudSizes {
        HudSizes {
            title: size(width, height),
            name: None,
            hints: Vec::new(),
        }
    }

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn the_box_is_centered_above_the_edge_of_the_work_area() {
        let placed = layout(WORK, 1.0, &title_only(100.0, 40.0));

        assert_eq!(placed.area, area(894, 956, 1026, 1016));
        assert_eq!(placed.title, (16.0, 10.0));
        assert_eq!(placed.name, None);

        // A screen left of the primary one.
        let left_screen = area(-1920, 0, 0, 1040);
        let placed = layout(left_screen, 1.0, &title_only(100.0, 40.0));
        assert_eq!(placed.area, area(-1026, 956, -894, 1016));
    }

    #[test]
    fn all_measures_follow_the_scale() {
        let placed = layout(WORK, 2.0, &title_only(200.0, 80.0));

        assert_eq!(placed.area, area(828, 872, 1092, 992));
        assert_eq!(placed.title, (32.0, 20.0));
    }

    #[test]
    fn a_narrow_text_is_centered_in_the_smallest_box() {
        let placed = layout(WORK, 1.0, &title_only(20.0, 40.0));

        assert_eq!(placed.area.width(), 64);
        assert_eq!(placed.title, (22.0, 10.0));
    }

    #[test]
    fn the_name_stands_right_of_the_arrows_at_half_height() {
        let sizes = HudSizes {
            name: Some(size(80.0, 30.0)),
            ..title_only(100.0, 40.0)
        };

        let placed = layout(WORK, 1.0, &sizes);

        assert_eq!(placed.area.width(), 222);
        assert_eq!(placed.area.height(), 60);
        assert_eq!(placed.title, (16.0, 10.0));
        assert_eq!(placed.name, Some((126.0, 15.0)));
    }

    #[test]
    fn hints_share_their_left_edge() {
        let sizes = HudSizes {
            hints: vec![size(150.0, 20.0), size(120.0, 20.0)],
            ..title_only(100.0, 40.0)
        };

        let placed = layout(WORK, 1.0, &sizes);

        assert_eq!((placed.area.width(), placed.area.height()), (182, 108));
        assert_eq!(placed.title, (41.0, 10.0));
        assert_eq!(placed.hints, [(16.0, 54.0), (16.0, 78.0)]);
    }

    #[test]
    fn a_wide_name_is_limited_and_the_box_stays_on_the_screen() {
        assert_eq!(content_width(WORK, 1.0), 608.0);
        assert_eq!(name_width(608.0, 100.0, 1.0), 498.0);
        assert_eq!(name_width(50.0, 100.0, 1.0), 0.0);

        let sizes = HudSizes {
            name: Some(size(5000.0, 30.0)),
            ..title_only(100.0, 40.0)
        };
        let placed = layout(WORK, 1.0, &sizes);
        assert_eq!(placed.area.width(), 640);
        assert_eq!(placed.title.0, 16.0);

        let small = area(0, 0, 300, 200);
        assert_eq!(content_width(small, 1.0), 268.0);
        assert!(small.contains(&layout(small, 1.0, &sizes).area));
    }
}
