//! Starts the background process: the hook on a thread of its own, recognition on another one, and
//! the tray icon with its menu on the main thread.

use std::io;
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;

use gesto_core::{
    Engine, EngineConfiguration, FileState, Files, GesturePoint, HudUpdate, KeyCombination,
    LoadReport, Loader, Platform, PlatformError, PointerEvent, ReleaseVersion, Rewrite,
    SettingsChange, Startup, TriggerButton, TriggerModifiers, Welcome, should_announce, startup,
};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::core::{Error, HRESULT, Result, h};

use crate::autostart::Autostart;
use crate::folder_watch::FolderWatch;
use crate::foreground_watch::ForegroundWatch;
use crate::hook::MouseHook;
use crate::hud_overlay::HudOverlay;
use crate::input_queue::{InputQueue, Phase, RawEvent};
use crate::pause::PauseState;
use crate::retry::Retry;
use crate::settings_folder::{SettingsFolder, error_code};
use crate::settings_process;
use crate::single_instance::SingleInstance;
use crate::start_check::StartCheck;
use crate::start_page::StartPage;
use crate::trail_overlay::TrailOverlay;
use crate::tray::{Tray, TrayEvent};
use crate::tray_menu::{Command, Failure, Language, MenuState, failure_text};
use crate::ui_language::ui_language;
use crate::{display, foreground, keyboard, message_box, mouse, practice};

/// Events on their way from the hook to recognition. Static, because Windows passes no user data
/// to a low-level hook.
pub static INPUT: InputQueue = InputQueue::new();

/// Runs until the process is asked to quit. A failure is shown in a message box, because the
/// process has no console.
pub fn run() -> ExitCode {
    let language = ui_language();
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
    // installer/gesto.iss knows this name. After a change it needs the old one as well.
    let Some(_instance) = SingleInstance::acquire(h!("Local\\Gesto.SingleInstance"))? else {
        return Ok(());
    };
    // Before any window or position, so that every position is in physical pixels.
    // SAFETY: Takes a constant, and no window exists yet.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }?;

    // Before the hook is told about recognition: from then on it swallows every right click, so a
    // slow start of the overlay would hold the button up. Without an overlay gestures still work.
    let trail = TrailOverlay::start();
    // Recognition takes the overlay with it, and this handle passes on how the trail looks.
    let trail_look = trail.clone();
    // Also before the hook, for the same reason.
    let hud = HudOverlay::start(language);
    // The folder is watched before it is read, so that a change in between is not lost.
    let folder = SettingsFolder::locate().ok();
    let mut watch = folder
        .as_ref()
        .and_then(|folder| FolderWatch::new(folder.path()).ok());
    let files = read_files(folder.as_ref());
    let unreadable_at_start = files.has_unreadable();
    let (mut loader, loaded) = Loader::start(files);
    // Asked before the report is written, because the report is what tells.
    let is_first_start = folder.as_ref().is_some_and(SettingsFolder::is_first_start);
    write_report(folder.as_ref(), &loaded.report);
    let gestures_enabled = loaded.configuration.gestures_enabled;
    let checks_for_updates = loaded.configuration.checks_for_updates;
    INPUT.set_trigger(loaded.configuration.trigger);
    if let Some(overlay) = &trail_look {
        overlay.set_look(loaded.configuration.trail);
    }
    let mut foreground = ForegroundWatch::new();
    foreground.set_rules(loaded.configuration.block_rules.clone());
    let mut pause = PauseState::new(gestures_enabled);
    let (updates, configurations) = mpsc::channel();

    let recognition = thread::Builder::new()
        .name("recognition".to_owned())
        .spawn(move || recognize(trail, hud, loaded.configuration.engine, configurations))?;
    let recognition_thread = recognition.thread().clone();
    INPUT.attach(recognition.thread().clone());
    let autostart = Autostart::for_this_program()?;
    // A paused file starts without the hook, so that the right button behaves as before Gesto.
    let mut hook = if gestures_enabled {
        Some(MouseHook::install()?)
    } else {
        None
    };
    // Declared before the tray, so that the icon disappears before the hook is removed.
    let Ok(mut tray) = Tray::new(language, hook.is_some()) else {
        // Without an icon gestures still work, and only the system ends the process.
        loop {
            thread::park();
        }
    };
    // The tutorial may have started Gesto.
    foreground.set_practice(practice::open_window());

    // A file that was locked at login is read again soon.
    let mut attempts = 0;
    if unreadable_at_start {
        tray.settle();
        attempts = 1;
    }
    // Last, so that it does not delay anything. It runs in a program of its own.
    let waker = tray.waker();
    let mut update = StartCheck::start(checks_for_updates, move || waker.wake());
    // A settings file that could not be read at start may switch the check on later. It is then
    // checked once, at the first load that works.
    let mut update_check_pending = unreadable_at_start;

    // Only now, so that the window finds a Gesto that runs.
    let greeting = startup(is_first_start, &loader.view(), ReleaseVersion::RUNNING);
    greet(folder.as_ref(), &loader, greeting);

    // It ends when the user quits, the window is closed or no more messages can be received.
    while let Ok(event) = tray.next_event(
        || MenuState {
            active: hook.is_some(),
            autostart: autostart.is_enabled(),
            update_available: update.found().is_some(),
        },
        watch.as_ref().map(FolderWatch::handle),
    ) {
        match event {
            TrayEvent::Command(Command::Quit) | TrayEvent::Closed => break,
            TrayEvent::Command(Command::OpenSettings) => {
                if let Err(error) = settings_process::open(StartPage::Settings) {
                    report(Failure::OpenSettings, &win32_error(error), language);
                }
            }
            TrayEvent::Woken => {
                if let Some(version) = update.take()
                    && should_announce(loader.view().announced_update, version)
                    && tray.announce(version)
                {
                    // If it cannot be saved, the next start tells the user once more.
                    let change = SettingsChange::AnnouncedUpdate(version);
                    let _ = save_note(folder.as_ref(), &loader, &change);
                }
            }
            TrayEvent::Command(Command::ShowUpdate) => {
                if let Err(error) = settings_process::open_in_front(StartPage::Update) {
                    report(Failure::OpenSettings, &win32_error(error), language);
                }
            }
            TrayEvent::Command(Command::OpenSettingsFolder) => {
                // The watch is set up again, because the folder may have been deleted.
                restore_watch(folder.as_ref(), &mut watch, &mut tray);
                let opened = match folder.as_ref() {
                    Some(folder) => folder.open().map_err(win32_error),
                    None => Err(Error::from_hresult(E_FAIL)),
                };
                if let Err(error) = opened {
                    report(Failure::OpenFolder, &error, language);
                }
            }
            TrayEvent::Command(command) => {
                let pausing = matches!(command, Command::Pause | Command::Resume);
                match apply(command, &mut hook, &autostart) {
                    Err((failure, error)) => report(failure, &error, language),
                    Ok(()) if pausing => {
                        // The pause lasts for this session in any case. A save that fails is
                        // reported, and the file keeps its old value.
                        if watch.is_none()
                            || folder
                                .as_ref()
                                .is_some_and(|folder| !folder.path().is_dir())
                        {
                            restore_watch(folder.as_ref(), &mut watch, &mut tray);
                        }
                        let saved = save_pause(folder.as_ref(), &loader, hook.is_some());
                        if let Err(error) = saved {
                            report(Failure::SavePause, &error, language);
                        }
                    }
                    Ok(()) => {}
                }
                tray.set_active(hook.is_some());
            }
            TrayEvent::Practice(window) => foreground.set_practice(practice::reported(window)),
            TrayEvent::FilesChanged => {
                // A watch that cannot be armed is dropped, so that it cannot signal forever.
                if watch.as_ref().is_some_and(|watch| watch.rearm().is_err()) {
                    watch = None;
                }
                tray.settle();
            }
            TrayEvent::FilesSettled => {
                if watch.is_none() {
                    watch = folder
                        .as_ref()
                        .and_then(|folder| FolderWatch::new(folder.path()).ok());
                }
                let files = read_files(folder.as_ref());
                let unreadable = files.has_unreadable();
                if let Some(loaded) = loader.load(files) {
                    write_report(folder.as_ref(), &loaded.report);
                    if std::mem::take(&mut update_check_pending)
                        && loaded.configuration.checks_for_updates
                    {
                        update = StartCheck::start(true, move || waker.wake());
                    }
                    if !loaded.configuration.checks_for_updates {
                        update.stop();
                    }
                    INPUT.set_trigger(loaded.configuration.trigger);
                    if let Some(overlay) = &trail_look {
                        overlay.set_look(loaded.configuration.trail);
                    }
                    foreground.set_rules(loaded.configuration.block_rules.clone());
                    // A changed value of gesturesEnabled changes the running state, an unchanged
                    // one does not, so a pause that could not be saved stays in effect.
                    if let Some(enabled) = pause.loaded(loaded.configuration.gestures_enabled) {
                        match (enabled, hook.is_some()) {
                            (true, false) => match MouseHook::install() {
                                Ok(installed) => hook = Some(installed),
                                Err(error) => report(Failure::Resume, &error, language),
                            },
                            (false, true) => hook = None,
                            _ => {}
                        }
                        tray.set_active(hook.is_some());
                    }
                    // The engine takes it at the next press. A closed channel means the
                    // recognition thread has ended, and then nothing needs the configuration.
                    if updates.send(loaded.configuration.engine).is_ok() {
                        recognition_thread.unpark();
                    }
                }
                // A file that cannot be read yet is tried again a few times.
                attempts = if unreadable && attempts < Retry::LIMIT {
                    tray.settle();
                    attempts + 1
                } else {
                    0
                };
            }
        }
    }
    Ok(())
}

/// Makes sure the settings folder exists and is watched, and reads it again. Gesto's own write of
/// the pause and opening the folder both need this.
fn restore_watch(
    folder: Option<&SettingsFolder>,
    watch: &mut Option<FolderWatch>,
    tray: &mut Tray,
) {
    let Some(folder) = folder else {
        return;
    };
    drop(watch.take());
    // A folder that cannot be made shows up as a failure of what the caller does next.
    let _ = folder.create();
    *watch = FolderWatch::new(folder.path()).ok();
    tray.settle();
}

/// The settings files as they are now. Without a settings folder, the defaults apply.
fn read_files(folder: Option<&SettingsFolder>) -> Files {
    match folder {
        Some(folder) => folder.read(),
        None => Files {
            settings: FileState::Missing,
            profiles: Vec::new(),
        },
    }
}

/// Writes `gesturesEnabled` for the running state `enabled`, into the file as it is now. Without
/// a readable settings file there is nothing to write over.
fn save_pause(folder: Option<&SettingsFolder>, loader: &Loader, enabled: bool) -> Result<()> {
    let (folder, rewrite) = rewrite(folder, loader, &SettingsChange::GesturesEnabled(enabled))?;
    folder.save(&rewrite).map_err(win32_error)
}

/// Writes something that Gesto keeps for itself. A broken file stays as it is, because only the
/// user may decide to replace it.
fn save_note(
    folder: Option<&SettingsFolder>,
    loader: &Loader,
    change: &SettingsChange,
) -> Result<()> {
    let (folder, rewrite) = rewrite(folder, loader, change)?;
    if rewrite.keep_invalid {
        return Err(Error::from_hresult(E_FAIL));
    }
    folder.save(&rewrite).map_err(win32_error)
}

/// Opens what a new user or an updated Gesto shows. If the version cannot be noted, nothing opens,
/// because it would open again at every start.
fn greet(folder: Option<&SettingsFolder>, loader: &Loader, startup: Startup) {
    let page = match startup.welcome {
        Welcome::Nothing => None,
        Welcome::Tutorial => Some(StartPage::Tutorial),
        Welcome::News => Some(StartPage::News),
    };
    if let Some(version) = startup.remember
        && save_note(folder, loader, &SettingsChange::ReleaseNotesSeen(version)).is_err()
    {
        return;
    }
    if let Some(page) = page {
        // Gestures work without the window, so a failure is not worth a message.
        let _ = settings_process::open_in_front(page);
    }
}

/// The settings file as it is now, with `change` applied, and the folder to save it in.
fn rewrite<'a>(
    folder: Option<&'a SettingsFolder>,
    loader: &Loader,
    change: &SettingsChange,
) -> Result<(&'a SettingsFolder, Rewrite)> {
    let not_saved = || Error::from_hresult(E_FAIL);
    let folder = folder.ok_or_else(not_saved)?;
    let files = folder.read();
    let rewrite = loader
        .edit(&files.settings, change)
        .map_err(|_| not_saved())?;
    Ok((folder, rewrite))
}

/// The Windows error of an I/O error that came from a Windows call, or a generic failure.
fn win32_error(error: io::Error) -> Error {
    Error::from_hresult(HRESULT(error_code(&error)))
}

/// Writes the load report. A report that cannot be written changes nothing else.
fn write_report(folder: Option<&SettingsFolder>, report: &LoadReport) {
    if let Some(folder) = folder {
        let _ = folder.write_report(report);
    }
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
        Command::Quit
        | Command::OpenSettings
        | Command::OpenSettingsFolder
        | Command::ShowUpdate => {}
    }
    Ok(())
}

/// Recognition runs on its own thread. New configurations come in through `updates` and take
/// effect at the next press.
fn recognize(
    trail: Option<TrailOverlay>,
    hud: Option<HudOverlay>,
    configuration: EngineConfiguration,
    updates: mpsc::Receiver<EngineConfiguration>,
) {
    let mut engine = Engine::new(configuration, Win32Platform { trail, hud });
    loop {
        for configuration in updates.try_iter() {
            engine.configure(configuration);
        }
        // The outcome is dropped: there is no one to tell, and input is never logged.
        INPUT.drain(|event| {
            engine.handle(pointer_event(event));
        });
        thread::park();
    }
}

struct Win32Platform {
    trail: Option<TrailOverlay>,
    hud: Option<HudOverlay>,
}

impl Platform for Win32Platform {
    fn foreground_app(&mut self) -> Option<String> {
        foreground::foreground_app()
    }

    fn send_shortcut(
        &mut self,
        keys: &KeyCombination,
        trigger: TriggerModifiers,
    ) -> std::result::Result<(), PlatformError> {
        keyboard::send(keys, trigger).map_err(|_| PlatformError)
    }

    fn mask_menu(&mut self) {
        keyboard::mask_menu();
    }

    fn close_window(&mut self) -> std::result::Result<(), PlatformError> {
        foreground::close_foreground_window().map_err(|_| PlatformError)
    }

    fn open_gesto_settings(&mut self) -> std::result::Result<(), PlatformError> {
        settings_process::open_in_front(StartPage::Settings).map_err(|_| PlatformError)
    }

    fn replay_click(
        &mut self,
        button: TriggerButton,
        at: GesturePoint,
    ) -> std::result::Result<(), PlatformError> {
        mouse::replay_click(button, at.x as i32, at.y as i32).map_err(|_| PlatformError)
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

    fn update_hud(&mut self, update: HudUpdate) {
        if let Some(hud) = &self.hud {
            hud.update(update);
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
            button: event.button,
            modifiers: event.modifiers,
        },
        Phase::Move => PointerEvent::Move { at },
        Phase::Up => PointerEvent::Up { at },
        Phase::Cancel => PointerEvent::Cancel,
    }
}

fn report(failure: Failure, error: &Error, language: Language) {
    message_box::show_error(&failure_text(failure, error.code().0, language));
}

#[cfg(test)]
mod tests {
    use gesto_core::ReleaseVersion;
    use std::path::PathBuf;

    use windows::Win32::Foundation::ERROR_FILENAME_EXCED_RANGE;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    use windows::core::HSTRING;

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

    #[test]
    fn a_note_is_saved_but_never_replaces_a_broken_file() {
        let path = std::env::temp_dir().join(format!("gesto-daemon-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the temporary folder can be created");
        let file = path.join("settings.json");
        let folder = SettingsFolder::at(path.clone());
        let change = SettingsChange::AnnouncedUpdate(ReleaseVersion::new(0, 3, 0));

        let mut texts = Vec::new();
        for text in ["{}", "{"] {
            std::fs::write(&file, text).expect("the file is written");
            let (loader, _) = Loader::start(folder.read());
            let saved = save_note(Some(&folder), &loader, &change).is_ok();
            texts.push((
                saved,
                std::fs::read_to_string(&file).expect("the file is there"),
            ));
        }
        std::fs::remove_file(&file).expect("the file is removed");
        let (loader, _) = Loader::start(folder.read());
        let is_created = save_note(Some(&folder), &loader, &change).is_ok() && file.exists();
        let _ = std::fs::remove_dir_all(&path);

        assert_eq!(
            texts,
            [
                (true, "{\"announcedUpdate\": \"0.3.0\"}".to_owned()),
                (false, "{".to_owned())
            ]
        );
        assert!(is_created);
        assert!(save_note(None, &loader, &change).is_err());
    }
}
