//! Shows the HUD on its own thread, so that recognition never waits for it. The thread of the
//! trail would not do: removing the trail waits for that one before an action runs.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use gesto_core::{GesturePoint, HudContent, HudUpdate};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetTimer, WM_APP, WM_TIMER,
};

use crate::display::display_at;
use crate::hud_canvas::HudRenderer;
use crate::hud_text::hud_text;
use crate::layered_window::LayeredWindow;
use crate::theme::is_dark;
use crate::tray_menu::Language;

/// How long the start waits for the thread.
const START_TIMEOUT: Duration = Duration::from_secs(2);
/// How long the recognized gesture stays after the release, as in Gesto for macOS.
const LINGER_MILLISECONDS: u32 = 600;
/// Tells the thread that there is an update.
const WAKE: u32 = WM_APP;
/// Opacity of the box, 95 %, so that the suggestions stay readable over a busy page.
const OPACITY: u8 = 242;

/// The HUD on screen. Its thread lives as long as the process.
#[derive(Debug)]
pub struct HudOverlay {
    thread: u32,
    updates: Sender<HudUpdate>,
}

impl HudOverlay {
    /// Starts the thread. `None` if there can be no HUD; gestures work without it.
    pub fn start(language: Language) -> Option<Self> {
        let (updates, received) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        thread::Builder::new()
            .name("hud".to_owned())
            .spawn(move || run(language, &received, &ready))
            .ok()?;
        let thread = started.recv_timeout(START_TIMEOUT).ok()?;
        Some(Self { thread, updates })
    }

    /// Changes the HUD. Does not wait for the drawing.
    pub fn update(&self, update: HudUpdate) {
        // Fails only once the thread has ended, and then there is nothing to change.
        if self.updates.send(update).is_ok() {
            // A lost wake-up is made up for by the next one.
            // SAFETY: Takes plain values and touches no memory. The message carries no data.
            let _ = unsafe { PostThreadMessageW(self.thread, WAKE, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// The thread: owns the window, the timer and every drawing object.
fn run(language: Language, updates: &Receiver<HudUpdate>, ready: &Sender<u32>) {
    let mut message = MSG::default();
    // Creates the message queue, so that no wake-up can get lost.
    // SAFETY: The pointer refers to a live local variable.
    let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: Has no preconditions.
    let thread = unsafe { GetCurrentThreadId() };
    // Nobody receives it if the start gave up waiting.
    if ready.send(thread).is_err() {
        return;
    }

    let mut hud = Hud {
        language,
        renderer: None,
        window: None,
        timer: None,
    };
    loop {
        // SAFETY: The pointer refers to a live local variable.
        let received = unsafe { GetMessageW(&mut message, None, 0, 0) };
        // 0 asks the thread to quit, -1 is an error.
        if received.0 <= 0 {
            break;
        }
        if message.hwnd.is_invalid() && message.message == WAKE {
            // Every update is complete, so only the latest counts.
            if let Some(update) = updates.try_iter().last() {
                hud.apply(&update);
            }
        } else if message.hwnd.is_invalid() && message.message == WM_TIMER {
            hud.expire(message.wParam.0);
        } else {
            // SAFETY: The message was just received.
            unsafe { DispatchMessageW(&message) };
        }
    }
}

/// What the thread keeps.
struct Hud {
    language: Language,
    /// Loaded with the first picture, so that a HUD that is switched off costs nothing.
    renderer: Option<HudRenderer>,
    /// Exists while the HUD is visible.
    window: Option<LayeredWindow>,
    /// The timer that ends the lingering.
    timer: Option<usize>,
}

impl Hud {
    fn apply(&mut self, update: &HudUpdate) {
        self.stop_timer();
        match update {
            HudUpdate::Show { start, content } => self.show(*start, content),
            HudUpdate::Linger { start, content } => {
                self.show(*start, content);
                self.start_timer();
            }
            HudUpdate::Hide => self.window = None,
        }
    }

    /// Shows `content`. If that fails there is no HUD until the next update.
    fn show(&mut self, start: GesturePoint, content: &HudContent) {
        if self.draw(start, content).is_none() {
            self.window = None;
        }
    }

    fn draw(&mut self, start: GesturePoint, content: &HudContent) -> Option<()> {
        let display = display_at(start.x as i32, start.y as i32)?;
        if self.renderer.is_none() {
            self.renderer = Some(HudRenderer::new().ok()?);
        }
        let text = hud_text(self.language, content);
        let picture = self
            .renderer
            .as_ref()?
            .paint(&text, display.work, display.scale, is_dark())
            .ok()?;
        if self.window.is_none() {
            self.window = Some(LayeredWindow::new(OPACITY).ok()?);
        }
        // Windows copies the picture, so it can go afterwards.
        self.window
            .as_mut()?
            .present(picture.dc, picture.area, picture.area)
            .ok()
    }

    fn start_timer(&mut self) {
        if self.window.is_none() {
            return;
        }
        // SAFETY: Takes plain values. Without a window the message goes to this thread.
        let timer = unsafe { SetTimer(None, 0, LINGER_MILLISECONDS, None) };
        if timer == 0 {
            // Nothing would remove the HUD later.
            self.window = None;
        } else {
            self.timer = Some(timer);
        }
    }

    fn stop_timer(&mut self) {
        if let Some(timer) = self.timer.take() {
            // SAFETY: The timer was started on this thread. A failure leaves nothing to do.
            let _ = unsafe { KillTimer(None, timer) };
        }
    }

    /// The timer `timer` has run out. One that was stopped before does not count.
    fn expire(&mut self, timer: usize) {
        if self.timer == Some(timer) {
            self.stop_timer();
            self.window = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use gesto_core::Direction::{Left, Up};
    use gesto_core::{BoundAction, Gesture, GestureAction};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    use super::*;
    use crate::layered_window::visible_window_of;

    const START: GesturePoint = GesturePoint { x: 300.0, y: 300.0 };
    /// Long enough for any runner, also for the first text.
    const PATIENT: Duration = Duration::from_secs(10);

    fn overlay() -> HudOverlay {
        HudOverlay::start(Language::English).expect("the HUD starts")
    }

    fn content() -> HudContent {
        HudContent::Gesture {
            gesture: Gesture::new([Up, Left]),
            action: Some(BoundAction::BuiltIn(GestureAction::Undo)),
            continuations: Vec::new(),
        }
    }

    fn show() -> HudUpdate {
        HudUpdate::Show {
            start: START,
            content: content(),
        }
    }

    fn linger() -> HudUpdate {
        HudUpdate::Linger {
            start: START,
            content: content(),
        }
    }

    fn is_shown(overlay: &HudOverlay) -> bool {
        visible_window_of(overlay.thread).is_some()
    }

    /// Waits, because `update` does not.
    fn becomes(overlay: &HudOverlay, shown: bool) -> bool {
        let deadline = Instant::now() + PATIENT;
        while is_shown(overlay) != shown {
            if Instant::now() > deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
        true
    }

    #[test]
    fn the_hud_appears_and_hides() {
        let overlay = overlay();
        assert!(!is_shown(&overlay));

        overlay.update(show());
        assert!(becomes(&overlay, true));

        overlay.update(HudUpdate::Hide);
        assert!(becomes(&overlay, false));
    }

    #[test]
    fn lingering_ends_on_its_own() {
        let overlay = overlay();

        overlay.update(linger());

        assert!(becomes(&overlay, true));
        assert!(becomes(&overlay, false));
    }

    #[test]
    fn a_new_stroke_stops_the_lingering() {
        let overlay = overlay();
        overlay.update(linger());
        assert!(becomes(&overlay, true));

        overlay.update(show());
        thread::sleep(Duration::from_millis(900));

        // Asks again, because a window of another test that vanishes can end the search early.
        assert!(becomes(&overlay, true));
    }

    #[test]
    fn the_latest_update_wins() {
        let overlay = overlay();

        for _ in 0..50 {
            overlay.update(show());
        }
        overlay.update(HudUpdate::Hide);
        overlay.update(show());

        assert!(becomes(&overlay, true));
        thread::sleep(Duration::from_millis(100));
        // Asks again, because a window of another test that vanishes can end the search early.
        assert!(becomes(&overlay, true));
    }

    #[test]
    fn updating_stays_below_one_millisecond() {
        let overlay = overlay();

        let mut durations: Vec<_> = (0..1_000)
            .map(|_| {
                let update = show();
                let begun = Instant::now();
                overlay.update(update);
                begun.elapsed()
            })
            .collect();

        durations.sort_unstable();
        let p99 = durations[durations.len() * 99 / 100];
        assert!(p99 < Duration::from_millis(1), "p99 is {p99:?}");
    }

    #[test]
    fn the_hud_never_becomes_the_foreground_window() {
        let overlay = overlay();
        overlay.update(show());
        assert!(becomes(&overlay, true));

        // SAFETY: Has no preconditions.
        let foreground = unsafe { GetForegroundWindow() };

        assert_ne!(Some(foreground), visible_window_of(overlay.thread));
    }
}
