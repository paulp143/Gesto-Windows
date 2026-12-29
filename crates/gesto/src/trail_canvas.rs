//! Draws the trail into a memory bitmap with Direct2D, rendered in software.

use gesto_core::{GesturePoint, TrailFrame};
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LINE_JOIN_ROUND, D2D1_STROKE_STYLE_PROPERTIES, D2D1CreateFactory, ID2D1Brush,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1GeometrySink, ID2D1PathGeometry, ID2D1SolidColorBrush,
    ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Gdi::HDC;
use windows::core::Result;

use crate::accent_color::Rgb;
use crate::surface::{Surface, software_target, solid_brush};

/// What all strokes share: the Direct2D factory and the style of the line.
#[derive(Debug)]
pub struct TrailRenderer {
    factory: ID2D1Factory,
    stroke: ID2D1StrokeStyle,
}

impl TrailRenderer {
    /// Loads Direct2D. The renderer belongs to the thread that creates it.
    pub fn new() -> Result<Self> {
        // SAFETY: Takes a constant and no options.
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let round = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 1.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        // SAFETY: The pointer refers to a live local variable.
        let stroke = unsafe { factory.CreateStrokeStyle(&round, None) }?;
        Ok(Self { factory, stroke })
    }

    /// A target that draws into memory DCs, and the brush that belongs to it.
    fn target(&self, color: Rgb) -> Result<(ID2D1DCRenderTarget, ID2D1SolidColorBrush)> {
        let target = software_target(&self.factory)?;
        let brush = solid_brush(&target, color)?;
        Ok((target, brush))
    }

    /// A geometry whose figures `build` adds.
    fn geometry(&self, build: impl FnOnce(&ID2D1GeometrySink)) -> Result<ID2D1PathGeometry> {
        // SAFETY: The factory is alive.
        let geometry = unsafe { self.factory.CreatePathGeometry() }?;
        // SAFETY: The geometry is new and opened only once.
        let sink = unsafe { geometry.Open() }?;
        build(&sink);
        // SAFETY: Every figure that was begun has been ended.
        unsafe { sink.Close() }?;
        Ok(geometry)
    }
}

/// The picture of one stroke.
#[derive(Debug)]
pub struct TrailCanvas<'a> {
    renderer: &'a TrailRenderer,
    color: Rgb,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    surface: Option<Surface>,
}

impl<'a> TrailCanvas<'a> {
    /// An empty picture that will be drawn in `color`.
    pub fn new(renderer: &'a TrailRenderer, color: Rgb) -> Result<Self> {
        let (target, brush) = renderer.target(color)?;
        Ok(Self {
            renderer,
            color,
            target,
            brush,
            surface: None,
        })
    }

    /// Redraws the dirty part of `frame` and returns the DC that holds the picture of
    /// `frame.surface`. The DC is valid until the next call.
    pub fn paint(&mut self, frame: &TrailFrame) -> Result<HDC> {
        let dc = match &self.surface {
            Some(surface) if surface.area == frame.surface => surface.dc,
            // A frame with another surface is dirty as a whole, so nothing has to be copied. The
            // old surface is freed only once the new one exists.
            _ => self.surface.insert(Surface::new(frame.surface)?).dc,
        };
        match self.draw(dc, frame) {
            Err(error) if error.code() == D2DERR_RECREATE_TARGET => {
                (self.target, self.brush) = self.renderer.target(self.color)?;
                self.draw(dc, frame)?;
            }
            result => result?,
        }
        Ok(dc)
    }

    fn draw(&self, dc: HDC, frame: &TrailFrame) -> Result<()> {
        // One geometry for the whole line: separate segments would thicken the anti-aliased edge
        // where their round ends overlap.
        let line = self.renderer.geometry(|sink| {
            for run in frame.runs() {
                let Some((&first, rest)) = run.split_first() else {
                    continue;
                };
                let rest: Vec<_> = rest.iter().map(|&point| vector(point)).collect();
                // SAFETY: The sink is open and no figure is.
                unsafe { sink.BeginFigure(vector(first), D2D1_FIGURE_BEGIN_HOLLOW) };
                // SAFETY: A figure is open.
                unsafe { sink.AddLines(&rest) };
                // SAFETY: A figure is open.
                unsafe { sink.EndFigure(D2D1_FIGURE_END_OPEN) };
            }
        })?;
        let arrow = match frame.arrow {
            Some([tip, left, right]) => Some(self.renderer.geometry(|sink| {
                // SAFETY: The sink is open and no figure is.
                unsafe { sink.BeginFigure(vector(tip), D2D1_FIGURE_BEGIN_FILLED) };
                // SAFETY: A figure is open.
                unsafe { sink.AddLines(&[vector(left), vector(right)]) };
                // SAFETY: A figure is open.
                unsafe { sink.EndFigure(D2D1_FIGURE_END_CLOSED) };
            })?),
            None => None,
        };

        let changed = RECT {
            left: frame.dirty.left - frame.surface.left,
            top: frame.dirty.top - frame.surface.top,
            right: frame.dirty.right - frame.surface.left,
            bottom: frame.dirty.bottom - frame.surface.top,
        };
        // SAFETY: The DC holds a bitmap, and the rectangle lies within it.
        unsafe { self.target.BindDC(dc, &changed) }?;
        // The origin of the bound target is the corner of the rectangle.
        let to_target = Matrix3x2::translation(-frame.dirty.left as f32, -frame.dirty.top as f32);
        // SAFETY: The target is bound.
        unsafe { self.target.BeginDraw() };
        // SAFETY: The pointer refers to a live local variable.
        unsafe { self.target.SetTransform(&to_target) };
        // SAFETY: Without a color everything becomes transparent.
        unsafe { self.target.Clear(None) };
        // SAFETY: Geometry, brush and style are alive and belong to this factory and target.
        unsafe {
            self.target.DrawGeometry(
                &line,
                &self.brush,
                frame.line_width as f32,
                &self.renderer.stroke,
            )
        };
        if let Some(arrow) = arrow {
            // SAFETY: Geometry and brush are alive and belong to this factory and target.
            unsafe {
                self.target
                    .FillGeometry(&arrow, &self.brush, None::<&ID2D1Brush>)
            };
        }
        // SAFETY: Follows `BeginDraw`. The tags are not wanted.
        unsafe { self.target.EndDraw(None, None) }
    }
}

fn vector(point: GesturePoint) -> Vector2 {
    Vector2 {
        x: point.x as f32,
        y: point.y as f32,
    }
}

#[cfg(test)]
mod tests {
    use gesto_core::{PixelRect, TrailLook, TrailPlanner};

    use super::*;

    const COLOR: Rgb = Rgb {
        red: 0x12,
        green: 0x34,
        blue: 0x56,
    };
    /// `COLOR`, fully opaque, in the byte order of the bitmap.
    const OPAQUE: [u8; 4] = [0x56, 0x34, 0x12, 0xFF];
    const TRANSPARENT: [u8; 4] = [0; 4];

    /// A screen left of the primary one, so the surface has a negative origin.
    const DISPLAY: PixelRect = PixelRect {
        left: -2560,
        top: -300,
        right: 0,
        bottom: 1140,
    };

    fn point(x: f64, y: f64) -> GesturePoint {
        GesturePoint { x, y }
    }

    /// One stroke, painted frame by frame as the overlay does it.
    struct Stroke<'a> {
        planner: TrailPlanner,
        canvas: TrailCanvas<'a>,
        shown: Option<(HDC, PixelRect)>,
    }

    impl<'a> Stroke<'a> {
        fn new(renderer: &'a TrailRenderer, scale: f64, start: GesturePoint) -> Self {
            Self::with_look(renderer, scale, start, &TrailLook::default())
        }

        fn with_look(
            renderer: &'a TrailRenderer,
            scale: f64,
            start: GesturePoint,
            look: &TrailLook,
        ) -> Self {
            Self {
                planner: TrailPlanner::new(DISPLAY, scale, start, look),
                canvas: TrailCanvas::new(renderer, COLOR).expect("the canvas is created"),
                shown: None,
            }
        }

        /// Returns the dirty area of the frame, `None` if the points change nothing.
        fn draw(&mut self, points: &[GesturePoint]) -> Option<PixelRect> {
            let frame = self.planner.extend(points)?;
            let dc = self.canvas.paint(&frame).expect("the frame is painted");
            self.shown = Some((dc, frame.surface));
            Some(frame.dirty)
        }

        fn surface(&self) -> PixelRect {
            self.shown.expect("something was drawn").1
        }

        /// The pixel at a screen position, transparent outside the surface.
        fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
            let (dc, area) = self.shown.expect("something was drawn");
            crate::surface::pixel(dc, area, x, y)
        }

        /// Rows of a column that are more than half covered.
        fn covered_rows(&self, x: i32) -> usize {
            let area = self.surface();
            (area.top..area.bottom)
                .filter(|&y| self.pixel(x, y)[3] > 127)
                .count()
        }
    }

    fn renderer() -> TrailRenderer {
        TrailRenderer::new().expect("Direct2D is available")
    }

    #[test]
    fn the_line_has_the_exact_color_and_nothing_beside_it() {
        let renderer = renderer();
        let mut stroke = Stroke::new(&renderer, 1.0, point(-2000.0, 100.0));

        stroke.draw(&[point(-1900.0, 100.0)]);

        assert_eq!(stroke.pixel(-1950, 99), OPAQUE);
        assert_eq!(stroke.pixel(-1950, 100), OPAQUE);
        assert_eq!(stroke.pixel(-1950, 95), TRANSPARENT);
        assert_eq!(stroke.pixel(-1950, 105), TRANSPARENT);
    }

    #[test]
    fn where_line_and_arrow_overlap_the_pixel_is_just_opaque() {
        let renderer = renderer();
        let mut stroke = Stroke::new(&renderer, 1.0, point(-2000.0, 100.0));

        stroke.draw(&[point(-1900.0, 100.0)]);

        // The arrow spans from x = -1910 to -1896 and lies on the line.
        assert_eq!(stroke.pixel(-1908, 100), OPAQUE);
        assert_eq!(stroke.pixel(-1908, 94), OPAQUE);
    }

    #[test]
    fn the_line_grows_with_the_scale() {
        let renderer = renderer();
        for (scale, width) in [(1.0, 4), (2.0, 8)] {
            let mut stroke = Stroke::new(&renderer, scale, point(-2000.0, 100.0));

            stroke.draw(&[point(-1700.0, 100.0)]);

            let rows = stroke.covered_rows(-1850);
            assert!(rows.abs_diff(width) <= 1, "{rows} rows at {scale}");
        }
    }

    #[test]
    fn a_later_picture_hits_the_absolute_pixels_and_removes_the_old_arrow() {
        let renderer = renderer();
        let mut stroke = Stroke::new(&renderer, 1.0, point(-2000.0, 100.0));
        stroke.draw(&[point(-1900.0, 100.0)]);
        assert_eq!(stroke.pixel(-1908, 94), OPAQUE);
        let surface = stroke.surface();

        let dirty = stroke
            .draw(&[point(-1820.0, 100.0)])
            .expect("there is a frame");

        assert_eq!(stroke.surface(), surface);
        assert!(dirty.left > surface.left, "{dirty:?} in {surface:?}");
        assert_eq!(stroke.pixel(-1908, 94), TRANSPARENT);
        assert_eq!(stroke.pixel(-1860, 100), OPAQUE);
        assert_eq!(stroke.pixel(-1860, 95), TRANSPARENT);
        assert_eq!(stroke.pixel(-1960, 100), OPAQUE);
        assert_eq!(stroke.pixel(-1828, 94), OPAQUE);
    }

    #[test]
    fn a_picture_drawn_step_by_step_matches_one_drawn_at_once() {
        let renderer = renderer();
        let start = point(-2400.0, -200.0);
        // A wave that turns back over itself and crosses a step of the surface grid.
        let path: Vec<_> = (1..=90)
            .map(|step| {
                let angle = f64::from(step) / 8.0;
                point(
                    -2400.0 + f64::from(step) * 3.0 + 40.0 * angle.sin(),
                    -200.0 + 90.0 * (1.0 - angle.cos()),
                )
            })
            .collect();
        let mut stepwise = Stroke::new(&renderer, 1.0, start);
        for next in &path {
            stepwise.draw(std::slice::from_ref(next));
        }
        let mut whole = Stroke::new(&renderer, 1.0, start);
        whole.draw(&path);

        for y in -250..50 {
            for x in -2480..-2050 {
                let (a, b) = (stepwise.pixel(x, y), whole.pixel(x, y));
                let close = a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= 8);
                assert!(close, "{x} {y}: {a:?} != {b:?}");
            }
        }
    }

    #[test]
    fn the_picture_survives_two_enlargements() {
        let renderer = renderer();
        let mut stroke = Stroke::new(&renderer, 1.0, point(-2500.0, 0.0));
        stroke.draw(&[point(-2400.0, 0.0)]);
        let first = stroke.surface();

        stroke.draw(&[point(-2100.0, 0.0)]);
        let second = stroke.surface();
        stroke.draw(&[point(-1800.0, 0.0)]);
        let third = stroke.surface();

        assert!(first.width() < second.width() && second.width() < third.width());
        for x in [-2490, -2300, -2000, -1850] {
            assert_eq!(stroke.pixel(x, 0), OPAQUE, "{x}");
        }
    }

    #[test]
    fn a_frame_without_an_arrow_is_painted() {
        let renderer = renderer();
        let mut stroke = Stroke::new(&renderer, 1.0, point(-2000.0, 100.0));

        stroke.draw(&[point(-1995.0, 100.0)]);

        assert_eq!(stroke.pixel(-1998, 100), OPAQUE);
        assert_eq!(stroke.pixel(-1995, 94), TRANSPARENT);
    }

    #[test]
    fn the_line_is_as_wide_as_the_look_says() {
        let renderer = renderer();
        for width in [1, 12] {
            let look = TrailLook {
                width,
                ..TrailLook::default()
            };
            let start = point(-2000.0, 100.0);
            let mut stroke = Stroke::with_look(&renderer, 1.0, start, &look);

            // Half a pixel down, so that a line of one pixel fills exactly one row.
            stroke.draw(&[point(-1990.0, 100.5), point(-1700.0, 100.5)]);

            let rows = stroke.covered_rows(-1850);
            assert!(rows.abs_diff(width as usize) <= 1, "{rows} rows at {width}");
            assert!(rows > 0);
        }
    }

    #[test]
    fn a_look_without_an_arrow_paints_none() {
        let renderer = renderer();
        let look = TrailLook {
            arrow: false,
            ..TrailLook::default()
        };
        let mut stroke = Stroke::with_look(&renderer, 1.0, point(-2000.0, 100.0), &look);

        stroke.draw(&[point(-1900.0, 100.0)]);

        assert_eq!(stroke.pixel(-1908, 100), OPAQUE);
        assert_eq!(stroke.pixel(-1908, 94), TRANSPARENT);
    }
}
