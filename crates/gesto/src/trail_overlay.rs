//! Shows the trail on its own thread, so that neither the hook nor recognition waits for drawing.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use gesto_core::{GesturePoint, TrailColor, TrailLook, TrailPlanner};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP,
};
use windows::core::Result;

use crate::accent_color::accent_color;
use crate::display::display_at;
use crate::layered_window::LayeredWindow;
use crate::trail_canvas::{TrailCanvas, TrailRenderer};
use crate::trail_mailbox::{Request, TrailMailbox};

/// How long the start waits for the overlay thread.
const START_TIMEOUT: Duration = Duration::from_secs(2);
/// How long `hide` waits for the trail to be gone, so that a gesture is never held up.
const HIDE_TIMEOUT: Duration = Duration::from_millis(50);
/// Tells the overlay thread that its mailbox holds something.
const WAKE: u32 = WM_APP;

/// The trail on screen. Drawing happens on a thread of its own that lives as long as the process.
/// Clones speak to the same thread.
#[derive(Clone, Debug)]
pub struct TrailOverlay {
    thread: u32,
    mailbox: Arc<TrailMailbox>,
}

impl TrailOverlay {
    /// Starts the overlay thread. `None` if there can be no overlay; gestures work without it.
    pub fn start() -> Option<Self> {
        let mailbox = Arc::new(TrailMailbox::default());
        let (ready, started) = mpsc::channel();
        let theirs = Arc::clone(&mailbox);
        thread::Builder::new()
            .name("overlay".to_owned())
            .spawn(move || run(&theirs, ready))
            .ok()?;
        match started.recv_timeout(START_TIMEOUT) {
            Ok(thread) => Some(Self { thread, mailbox }),
            Err(_) => {
                mailbox.close();
                None
            }
        }
    }

    /// Extends the trail to `to`, or begins it at `start`. Does not wait for the drawing.
    pub fn draw(&self, start: GesturePoint, to: GesturePoint) {
        if self.mailbox.push(start, to) {
            self.wake();
        }
    }

    /// Removes the trail and waits at most 50 ms until it is gone.
    pub fn hide(&self) {
        // Without a confirmation the action runs anyway.
        self.hide_within(HIDE_TIMEOUT);
    }

    /// Sets how the trail looks from the next stroke on. Nothing has to be woken for that.
    pub fn set_look(&self, look: TrailLook) {
        self.mailbox.set_look(look);
    }

    /// `true` once the overlay confirms that the trail is gone, `false` after `timeout`.
    fn hide_within(&self, timeout: Duration) -> bool {
        if self.mailbox.request_hide() {
            self.wake();
        }
        self.mailbox.wait_hidden(timeout)
    }

    fn wake(&self) {
        // SAFETY: Takes plain values and touches no memory. No wake-up is asked for once the
        // mailbox is closed, which the thread does before it ends; only one that races with the
        // end could still use the ID, and the message carries no data.
        let posted = unsafe { PostThreadMessageW(self.thread, WAKE, WPARAM(0), LPARAM(0)) };
        if posted.is_err() {
            self.mailbox.close();
        }
    }
}

/// The overlay thread: owns the window and every drawing object.
fn run(mailbox: &TrailMailbox, ready: Sender<u32>) {
    let mut message = MSG::default();
    // Creates the message queue, so that no wake-up can get lost.
    // SAFETY: The pointer refers to a live local variable.
    let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
    let Ok(renderer) = TrailRenderer::new() else {
        return;
    };
    // SAFETY: Has no preconditions.
    let thread = unsafe { GetCurrentThreadId() };
    // Nobody receives it if the start gave up waiting.
    if ready.send(thread).is_err() {
        return;
    }

    let mut trail = Trail::Idle;
    let mut points = Vec::new();
    loop {
        // SAFETY: The pointer refers to a live local variable.
        let received = unsafe { GetMessageW(&mut message, None, 0, 0) };
        // 0 asks the thread to quit, -1 is an error.
        if received.0 <= 0 {
            break;
        }
        if !message.hwnd.is_invalid() || message.message != WAKE {
            // SAFETY: The message was just received.
            unsafe { DispatchMessageW(&message) };
            continue;
        }
        match mailbox.take(&mut points) {
            Request::Draw => trail.draw(&renderer, mailbox, &points),
            Request::Hide => {
                trail = Trail::Idle;
                mailbox.confirm_hidden();
            }
            Request::Nothing => {}
        }
    }
    mailbox.close();
}

/// What is on screen.
enum Trail<'a> {
    Idle,
    Drawing(Box<Stroke<'a>>),
    /// Something went wrong; nothing is shown until the stroke is over.
    Failed,
}

impl<'a> Trail<'a> {
    /// Adds points. The first point of a stroke is where the button was pressed.
    fn draw(
        &mut self,
        renderer: &'a TrailRenderer,
        mailbox: &TrailMailbox,
        points: &[GesturePoint],
    ) {
        let mut rest = points;
        if matches!(self, Self::Idle) {
            let Some((&start, others)) = points.split_first() else {
                return;
            };
            rest = others;
            *self = match Stroke::begin(renderer, start, mailbox.look()) {
                Some(stroke) => Self::Drawing(Box::new(stroke)),
                None => Self::Failed,
            };
        }
        if let Self::Drawing(stroke) = self
            && stroke.extend(rest).is_err()
        {
            *self = Self::Failed;
        }
    }
}

/// The window and picture of one stroke. Dropping it removes the trail.
struct Stroke<'a> {
    planner: TrailPlanner,
    canvas: TrailCanvas<'a>,
    window: LayeredWindow,
}

impl<'a> Stroke<'a> {
    /// Takes display, color and look from the moment the stroke starts; they hold until it ends.
    fn begin(renderer: &'a TrailRenderer, start: GesturePoint, look: TrailLook) -> Option<Self> {
        let display = display_at(start.x as i32, start.y as i32)?;
        let color = match look.color {
            TrailColor::Accent => accent_color(),
            TrailColor::Custom(color) => color,
        };
        Some(Self {
            planner: TrailPlanner::new(display.bounds, display.scale, start, &look),
            canvas: TrailCanvas::new(renderer, color).ok()?,
            window: LayeredWindow::new().ok()?,
        })
    }

    fn extend(&mut self, points: &[GesturePoint]) -> Result<()> {
        if let Some(frame) = self.planner.extend(points) {
            let picture = self.canvas.paint(&frame)?;
            self.window.present(picture, frame.surface, frame.dirty)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, IsWindowVisible,
    };

    use super::*;
    use crate::layered_window::CLASS_NAME;

    fn point(x: f64, y: f64) -> GesturePoint {
        GesturePoint { x, y }
    }

    /// Whether the overlay thread shows a trail window. Tests run in parallel, so other windows of
    /// the class do not count.
    fn shows_a_window(overlay: &TrailOverlay) -> bool {
        let mut previous: Option<HWND> = None;
        loop {
            // SAFETY: The class name is static.
            let found = unsafe { FindWindowExW(None, previous, CLASS_NAME, None) };
            let Ok(window) = found else {
                return false;
            };
            // SAFETY: Takes a plain handle.
            let thread = unsafe { GetWindowThreadProcessId(window, None) };
            // SAFETY: Takes a plain handle.
            if thread == overlay.thread && unsafe { IsWindowVisible(window) }.as_bool() {
                return true;
            }
            previous = Some(window);
        }
    }

    /// Long enough for any runner, unlike the 50 ms of `hide`.
    const PATIENT: Duration = Duration::from_secs(2);

    /// Waits up to 2 s, because `draw` does not wait and `hide` gives up after 50 ms.
    fn becomes(overlay: &TrailOverlay, shown: bool) -> bool {
        let deadline = Instant::now() + PATIENT;
        while shows_a_window(overlay) != shown {
            if Instant::now() > deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
        true
    }

    fn overlay() -> TrailOverlay {
        TrailOverlay::start().expect("the overlay starts")
    }

    #[test]
    fn a_stroke_shows_a_window_until_it_is_hidden() {
        let overlay = overlay();
        assert!(!shows_a_window(&overlay));

        overlay.draw(point(300.0, 300.0), point(400.0, 300.0));
        assert!(becomes(&overlay, true));
        overlay.draw(point(300.0, 300.0), point(400.0, 420.0));

        overlay.hide();
        assert!(becomes(&overlay, false));
    }

    #[test]
    fn hiding_without_a_trail_does_nothing() {
        let overlay = overlay();

        overlay.hide();
        overlay.hide();

        assert!(!shows_a_window(&overlay));
    }

    /// An action follows the confirmation at once, so the window must be gone by then.
    #[test]
    fn many_strokes_follow_each_other_and_each_is_gone_when_confirmed() {
        let overlay = overlay();

        for stroke in 0..20 {
            let start = point(300.0 + f64::from(stroke) * 5.0, 300.0);
            overlay.draw(start, point(start.x + 80.0, 340.0));
            assert!(becomes(&overlay, true), "stroke {stroke}");
            assert!(overlay.hide_within(PATIENT), "stroke {stroke}");
            assert!(!shows_a_window(&overlay), "stroke {stroke}");
        }
    }

    #[test]
    fn drawing_stays_below_one_millisecond() {
        let overlay = overlay();
        let start = point(300.0, 300.0);

        let mut durations: Vec<_> = (0..10_000)
            .map(|step| {
                let to = point(
                    300.0 + f64::from(step % 200),
                    300.0 + f64::from(step / 200 * 4),
                );
                let begun = Instant::now();
                overlay.draw(start, to);
                begun.elapsed()
            })
            .collect();

        durations.sort_unstable();
        let p99 = durations[durations.len() * 99 / 100];
        assert!(p99 < Duration::from_millis(1), "p99 is {p99:?}");
        overlay.hide();
    }
}
