//! Starts the background process: the hook on a thread of its own, recognition on another one, and
//! the tray icon with its menu on the main thread.

use std::process::ExitCode;
use std::thread;

use gesto_core::{
    Configuration, Engine, FileState, Files, GesturePoint, KeyCombination, Loader, Platform,
    PlatformError, PointerEvent,
};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{Error, HSTRING, Result, h, w};

use crate::autostart::Autostart;
use crate::hook::MouseHook;
use crate::input_queue::{InputQueue, Phase, RawEvent};
use crate::settings_folder::SettingsFolder;
use crate::single_instance::SingleInstance;
use crate::trail_overlay::TrailOverlay;
use crate::tray::Tray;
use crate::tray_menu::{Command, Failure, Language, MenuState, failure_text};
use crate::{display, foreground, keyboard, mouse};

/// Events on their way from the hook to recognition. Static, because Windows passes no user data
/// to a low-level hook.
pub static INPUT: InputQueue = InputQueue::new();

/// Runs until the process is asked to quit. A failure is shown in a message box, because the
/// process has no console.
pub fn run() -> ExitCode {
    // SAFETY: Has no preconditions.
    let language = Language::from_ui_language(unsafe { GetUserDefaultUILanguage() });
    match start(language) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(Failure::Start, &error, language);
            ExitCode::FAILURE
        }
    }
}

fn start(language: Language) -> Result<()> {
    // First of all, so that a second start in the same session changes nothing.
    let Some(_instance) = SingleInstance::acquire(h!("Local\\Gesto.SingleInstance"))? else {
        return Ok(());
    };
    // Before any window or position, so that every position is in physical pixels.
    // SAFETY: Takes a constant, and no window exists yet.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }?;

    // Before the hook is told about recognition: from then on it swallows every right click, so a
    // slow start of the overlay would hold the button up. Without an overlay gestures still work.
    let trail = TrailOverlay::start();
    let configuration = load_settings();

    let recognition = thread::Builder::new()
        .name("recognition".to_owned())
        .spawn(move || recognize(trail, configuration))?;
    INPUT.attach(recognition.thread().clone());
    let autostart = Autostart::for_this_program()?;
    // Declared before the tray, so that the icon disappears before the hook is removed.
    let mut hook = Some(MouseHook::install()?);
    let Ok(mut tray) = Tray::new(language) else {
        // Without an icon gestures still work, and only the system ends the process.
        loop {
            thread::park();
        }
    };

    // It ends when the user quits, the window is closed or no more messages can be received.
    while let Ok(Some(command)) = tray.next_command(|| MenuState {
        active: hook.is_some(),
        autostart: autostart.is_enabled(),
    }) {
        if command == Command::Quit {
            break;
        }
        if let Err((failure, error)) = apply(command, &mut hook, &autostart) {
            report(failure, &error, language);
        }
        tray.set_active(hook.is_some());
    }
    Ok(())
}

/// Carries out a command of the menu. Quitting is up to the caller.
fn apply(
    command: Command,
    hook: &mut Option<MouseHook>,
    autostart: &Autostart,
) -> std::result::Result<(), (Failure, Error)> {
    match command {
        // Without the hook the right button behaves as if Gesto did not run.
        Command::Pause => *hook = None,
        Command::Resume => {
            if hook.is_none() {
                let installed = MouseHook::install().map_err(|error| (Failure::Resume, error))?;
                *hook = Some(installed);
            }
        }
        Command::EnableAutostart => autostart
            .enable()
            .map_err(|error| (Failure::Autostart, error))?,
        Command::DisableAutostart => autostart
            .disable()
            .map_err(|error| (Failure::Autostart, error))?,
        Command::Quit => {}
    }
    Ok(())
}

/// Reads `settings.json` and writes the load report next to it. Without a settings folder the
/// defaults apply, and Gesto runs as it did before settings existed.
fn load_settings() -> Configuration {
    let folder = SettingsFolder::locate().ok();
    let files = match &folder {
        Some(folder) => folder.read(),
        None => Files {
            settings: FileState::Missing,
            profiles: Vec::new(),
        },
    };
    let (_loader, loaded) = Loader::start(files);
    if let Some(folder) = &folder {
        // A report that cannot be written changes nothing else.
        let _ = folder.write_report(&loaded.report);
    }
    loaded.configuration
}

fn recognize(trail: Option<TrailOverlay>, configuration: Configuration) {
    let mut engine = Engine::new(configuration.engine, Win32Platform { trail });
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

fn report(failure: Failure, error: &Error, language: Language) {
    let text = HSTRING::from(failure_text(failure, error.code().0, language));
    // SAFETY: Both texts are zero-terminated and outlive the call.
    unsafe { MessageBoxW(None, &text, w!("Gesto"), MB_OK | MB_ICONERROR) };
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use windows::Win32::Foundation::ERROR_FILENAME_EXCED_RANGE;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};

    use super::*;

    /// An entry that cannot be turned on, because its path is too long. Nothing is ever written.
    fn refused_autostart() -> Autostart {
        let path = PathBuf::from(format!(r"C:\{}.exe", "a".repeat(300)));
        Autostart::new(r"Software\Gesto-Test\daemon", &path)
    }

    #[test]
    fn pausing_removes_the_hook_and_resuming_installs_it() {
        let autostart = refused_autostart();
        let mut hook = Some(MouseHook::install().expect("the hook installs"));

        // Twice each: a command names the state to reach.
        for command in [Command::Pause, Command::Pause] {
            apply(command, &mut hook, &autostart).expect("gestures pause");
            assert!(hook.is_none());
        }
        for command in [Command::Resume, Command::Resume] {
            apply(command, &mut hook, &autostart).expect("gestures resume");
            assert!(hook.is_some());
        }
    }

    #[test]
    fn a_refused_autostart_is_reported_and_leaves_the_hook_alone() {
        let mut hook = None;

        let (failure, error) = apply(Command::EnableAutostart, &mut hook, &refused_autostart())
            .expect_err("the path is too long");

        assert_eq!(failure, Failure::Autostart);
        assert_eq!(error.code(), ERROR_FILENAME_EXCED_RANGE.to_hresult());
        assert!(hook.is_none());
    }

    #[test]
    fn autostart_is_turned_on_and_off() {
        // Not the key that Windows reads.
        let key = format!(r"Software\Gesto-Test\daemon.{}", std::process::id());
        let autostart = Autostart::new(&key, &PathBuf::from(r"C:\Gesto\gesto.exe"));

        let turned_on = apply(Command::EnableAutostart, &mut None, &autostart);
        let was_on = autostart.is_enabled();
        let turned_off = apply(Command::DisableAutostart, &mut None, &autostart);
        let is_on = autostart.is_enabled();
        // SAFETY: The name is zero-terminated.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)) };

        turned_on.expect("the entry is written");
        assert!(was_on);
        turned_off.expect("the entry is removed");
        assert!(!is_on);
    }
}
