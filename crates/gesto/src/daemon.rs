//! Starts the background process: the hook on a thread of its own, recognition on another one.

use std::process::ExitCode;
use std::thread;

use gesto_core::{
    Engine, GesturePoint, KeyCombination, Platform, PlatformError, PointerEvent, bundled_catalog,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{Error, HSTRING, Result, w};

use crate::hook::MouseHook;
use crate::input_queue::{InputQueue, Phase, RawEvent};
use crate::single_instance::SingleInstance;
use crate::trail_overlay::TrailOverlay;
use crate::{display, foreground, keyboard, mouse};

/// Events on their way from the hook to recognition. Static, because Windows passes no user data
/// to a low-level hook.
pub static INPUT: InputQueue = InputQueue::new();

/// Runs until the process is asked to quit. A failure is shown in a message box, because the
/// process has no console.
pub fn run() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&error);
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<()> {
    // First of all, so that a second start in the same session changes nothing.
    let Some(_instance) = SingleInstance::acquire(w!("Local\\Gesto.SingleInstance"))? else {
        return Ok(());
    };
    // Before any window or position, so that every position is in physical pixels.
    // SAFETY: Takes a constant, and no window exists yet.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }?;

    // Before the hook is told about recognition: from then on it swallows every right click, so a
    // slow start of the overlay would hold the button up. Without an overlay gestures still work.
    let trail = TrailOverlay::start();

    let recognition = thread::Builder::new()
        .name("recognition".to_owned())
        .spawn(move || recognize(trail))?;
    INPUT.attach(recognition.thread().clone());
    let _hook = MouseHook::install()?;
    // The hook lives as long as the process, which only the system ends so far.
    loop {
        thread::park();
    }
}

fn recognize(trail: Option<TrailOverlay>) {
    let mut engine = Engine::new(bundled_catalog(), Win32Platform { trail });
    loop {
        // The outcome is dropped: there is no one to tell, and input is never logged.
        INPUT.drain(|event| {
            engine.handle(pointer_event(event));
        });
        thread::park();
    }
}

struct Win32Platform {
    trail: Option<TrailOverlay>,
}

impl Platform for Win32Platform {
    fn foreground_app(&mut self) -> Option<String> {
        foreground::foreground_app()
    }

    fn send_shortcut(&mut self, keys: &KeyCombination) -> std::result::Result<(), PlatformError> {
        keyboard::send(keys).map_err(|_| PlatformError)
    }

    fn replay_click(&mut self, at: GesturePoint) -> std::result::Result<(), PlatformError> {
        mouse::replay_right_click(at.x as i32, at.y as i32).map_err(|_| PlatformError)
    }

    fn draw_trail(&mut self, start: GesturePoint, to: GesturePoint) {
        if let Some(trail) = &self.trail {
            trail.draw(start, to);
        }
    }

    fn hide_trail(&mut self) {
        if let Some(trail) = &self.trail {
            trail.hide();
        }
    }
}

fn pointer_event(event: RawEvent) -> PointerEvent {
    let (x, y) = display::on_screen(event.x, event.y);
    let at = GesturePoint {
        x: f64::from(x),
        y: f64::from(y),
    };
    match event.phase {
        Phase::Down => PointerEvent::Down {
            at,
            scale: display::scale_at(x, y),
        },
        Phase::Move => PointerEvent::Move { at },
        Phase::Up => PointerEvent::Up { at },
        Phase::Cancel => PointerEvent::Cancel,
    }
}

fn report(error: &Error) {
    let text = HSTRING::from(format!(
        "Gesto could not start (error 0x{:08X}).",
        error.code().0
    ));
    // SAFETY: Both texts are zero-terminated and outlive the call.
    unsafe { MessageBoxW(None, &text, w!("Gesto"), MB_OK | MB_ICONERROR) };
}
