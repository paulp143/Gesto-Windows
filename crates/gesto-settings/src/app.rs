//! The window: the list of pages at the left, the open page at the right. Pages only draw and ask
//! for changes; the window carries them out after drawing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, CornerRadius, Event, FontId, Frame, Margin, OutputCommand, Pos2, Sense, Theme,
    Ui, Vec2,
};
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, wgpu};
use gesto::accent_color::accent_color;
use gesto::autostart::Autostart;
use gesto::file_dialog::choose_executable;
use gesto::gesto_process;
use gesto::installation::is_installed;
use gesto::open_programs::{Program, open_programs, program_at};
use gesto::page_request;
use gesto::settings_folder::SettingsFolder;
use gesto::settings_watch::SettingsWatch;
use gesto::start_page::StartPage;
use gesto::tray_menu::{Failure, Language, failure_text};
use gesto::update_helper::UpdateHelper;
use gesto::web_page;
use gesto_core::{
    LATEST_RELEASE_PAGE, ReleaseVersion, SettingsChange, SettingsView, UpdateFailure, UpdateGoal,
    UpdateMessage, seen_version,
};

use crate::news_view::NewsView;
use crate::panes::appearance::AppearancePane;
use crate::panes::apps::AppsPane;
use crate::panes::blocked::BlockedPane;
use crate::panes::general::GeneralPane;
use crate::panes::gestures::GesturesPane;
use crate::panes::update;
use crate::recorder;
use crate::request::Request;
use crate::store::{SaveError, Store};
use crate::style::{self, Palette, icon_font, install_fonts, program_icon};
use crate::tutorial_view::TutorialView;
use crate::update_status::UpdateStatus;
use crate::widgets::{icon_button, note};
use crate::{glyph, texts};

/// How long to wait before a file that could not be read is tried again.
const RETRY: Duration = Duration::from_millis(150);
/// How long a Gesto that was just started is waited for, and how often it is looked for.
const GESTO_START: Duration = Duration::from_secs(5);
const GESTO_LOOK: Duration = Duration::from_millis(200);

/// Opens the window at `page` and returns when it is closed.
pub fn run(language: Language, page: StartPage) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(texts::window_title(language))
        .with_inner_size([950.0, 600.0])
        .with_min_inner_size([800.0, 500.0]);
    if let Some(icon) = program_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: graphics(),
        centered: true,
        persist_window: false,
        system_font_fallback: false,
        // Otherwise Ctrl+C, Ctrl+X and Ctrl+V arrive as clipboard events and cannot be recorded.
        clipboard_shortcuts: false,
        ..Default::default()
    };
    eframe::run_native(
        "Gesto Settings",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx)?;
            let store = Store::open(SettingsFolder::locate()?);
            Ok(Box::new(App::new(language, &cc.egui_ctx, store, page)))
        }),
    )
}

/// DX12 on the graphics card that saves power. Without a card, Windows brings a software one.
fn graphics() -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::DX12;
    setup.power_preference = wgpu::PowerPreference::LowPower;
    // The default reserves memory in blocks of 64 MB and more, for games. A window with some text
    // needs a small part of one.
    let describe = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter| wgpu::DeviceDescriptor {
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..describe(adapter)
    });
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

/// What every page gets.
pub struct Shared<'a> {
    /// The language of the texts.
    pub language: Language,
    /// The colors of the current theme.
    pub palette: &'a Palette,
    /// The settings to show.
    pub view: &'a SettingsView,
    /// Whether Gesto starts at login.
    pub autostart: bool,
    /// Whether the background process runs.
    pub gesto_runs: bool,
    /// The programs with an open window, to choose an app from.
    pub programs: &'a [Program],
    /// The program from the file dialog, for one frame. An open picker takes it.
    pub chosen: &'a mut Option<Program>,
    /// What the user asks for.
    pub requests: &'a mut Vec<Request>,
    /// Outcome of the last change, for one frame. An open dialog takes it: `Ok` closes it, `Err`
    /// is its message. What nobody takes is shown above the page.
    pub outcome: &'a mut Option<Result<(), String>>,
    /// Where an update stands.
    pub update: &'a UpdateStatus,
    /// Whether the setup installed this Gesto. Only then can an update replace it.
    pub is_installed: bool,
}

/// The pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    General,
    Appearance,
    Gestures,
    Apps,
    Blocked,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::General,
        Self::Appearance,
        Self::Gestures,
        Self::Apps,
        Self::Blocked,
    ];

    fn glyph(self) -> char {
        match self {
            Self::General => glyph::GENERAL,
            Self::Appearance => glyph::APPEARANCE,
            Self::Gestures => glyph::GESTURES,
            Self::Apps => glyph::APPS,
            Self::Blocked => glyph::BLOCKED,
        }
    }

    fn title(self, language: Language) -> &'static str {
        match self {
            Self::General => texts::tab_general(language),
            Self::Appearance => texts::tab_appearance(language),
            Self::Gestures => texts::tab_gestures(language),
            Self::Apps => texts::tab_apps(language),
            Self::Blocked => texts::tab_blocked(language),
        }
    }
}

struct App {
    language: Language,
    light: Palette,
    dark: Palette,
    tab: Tab,
    general: GeneralPane,
    appearance: AppearancePane,
    gestures: GesturesPane,
    apps: AppsPane,
    blocked: BlockedPane,
    programs: Vec<Program>,
    /// The answer of the file dialog while one is open.
    dialog: Option<Receiver<Option<Program>>>,
    /// What the file dialog gave.
    chosen: Option<Program>,
    store: Store,
    /// `None` if the folder cannot be watched.
    watch: Option<SettingsWatch>,
    /// Set by the watching thread when the files have to be read again.
    changed: Arc<AtomicBool>,
    /// When to read a file again that could not be read.
    retry_at: Option<Instant>,
    /// Whether Gesto starts at login, as last read from Windows.
    autostart: bool,
    /// Places that another start of this program asks for.
    asked: Receiver<StartPage>,
    requests: Vec<Request>,
    outcome: Option<Result<(), String>>,
    /// Shown above the page until the user closes it.
    error: Option<String>,
    /// Whether the background process runs, as last looked up.
    gesto_runs: bool,
    /// Until when a Gesto that was just started is waited for.
    gesto_awaited: Option<Instant>,
    /// Takes the place of the pages while it is open.
    tutorial: Option<TutorialView>,
    /// What is new, after an update.
    news: Option<NewsView>,
    /// Where an update stands.
    update: UpdateStatus,
    /// The update program while it runs. Dropping it cancels what it does.
    helper: Option<UpdateHelper>,
    /// What the update program said.
    messages: Option<Receiver<UpdateMessage>>,
    /// Whether the setup installed this Gesto.
    is_installed: bool,
}

impl App {
    fn new(language: Language, ctx: &egui::Context, store: Store, page: StartPage) -> Self {
        ctx.set_theme(egui::ThemePreference::System);
        let (light, dark) = palettes(ctx);
        // Set from the start: it closes the gap between reading the files and watching them, and
        // tries a file again that was locked.
        let changed = Arc::new(AtomicBool::new(true));
        let watch = watch_settings(&store, &changed, ctx);
        let (sender, asked) = mpsc::channel();
        let repaint = ctx.clone();
        // Without it a second start only brings the window forward.
        let _ = page_request::listen(move |page| {
            let _ = sender.send(page);
            repaint.request_repaint();
        });
        let mut app = Self {
            language,
            light,
            dark,
            tab: Tab::General,
            general: GeneralPane::new(),
            appearance: AppearancePane::new(),
            gestures: GesturesPane::new(),
            apps: AppsPane::new(),
            blocked: BlockedPane::new(),
            programs: Vec::new(),
            dialog: None,
            chosen: None,
            store,
            watch,
            changed,
            retry_at: None,
            // Read before the first page is drawn, together with the files.
            autostart: false,
            update: UpdateStatus::Idle,
            helper: None,
            messages: None,
            is_installed: is_installed(),
            gesto_runs: gesto_process::is_running(),
            gesto_awaited: None,
            tutorial: None,
            news: None,
            requests: Vec::new(),
            outcome: None,
            error: None,
            asked,
        };
        app.open_page(page);
        app
    }

    /// Shows the place that the start of the program asked for.
    fn open_page(&mut self, page: StartPage) {
        // The tutorial may not come back once the update page is opened from its notice.
        if page == StartPage::Update && self.tutorial.take().is_some() {
            self.store.note(&SettingsChange::TutorialFinished);
        }
        match page {
            StartPage::Settings => {}
            StartPage::Tutorial => self.requests.push(Request::StartTutorial),
            // The tutorial goes first. The news then wait for the next start.
            StartPage::News if self.tutorial.is_none() => self.show_news(),
            StartPage::News => {}
            StartPage::Update => {
                if self.tab != Tab::General {
                    self.leave();
                    self.tab = Tab::General;
                }
                self.general.show_update();
            }
        }
    }

    /// Shows what is new since the last version the user has seen, and remembers that. With a file
    /// that cannot be used nothing is shown, because it could not be remembered.
    fn show_news(&mut self) {
        let view = self.store.view();
        if !view.file_is_usable {
            return;
        }
        let running = ReleaseVersion::RUNNING;
        let seen = seen_version(view);
        if seen >= running {
            return;
        }
        self.news = NewsView::new(seen, running, self.language);
        self.store.note(&SettingsChange::ReleaseNotesSeen(running));
    }

    fn sidebar(&mut self, ui: &mut Ui, palette: &Palette) {
        ui.add_space(4.0);
        for tab in Tab::ALL {
            if sidebar_item(ui, palette, tab, self.tab == tab, self.language) && self.tab != tab {
                self.leave();
                self.tab = tab;
                self.read_programs();
            }
        }
    }

    /// Reads the open programs for the pages that offer them.
    fn read_programs(&mut self) {
        if matches!(self.tab, Tab::Apps | Tab::Blocked) {
            self.programs = open_programs();
        }
    }

    fn page(&mut self, ui: &mut Ui, palette: &Palette) {
        if let Some(text) = &self.error
            && banner(ui, palette, text, self.language)
        {
            self.error = None;
        }
        if !self.store.view().file_is_usable {
            note(ui, palette, texts::unusable_file(self.language));
            ui.add_space(12.0);
        }
        let mut shared = Shared {
            language: self.language,
            palette,
            view: self.store.view(),
            autostart: self.autostart,
            update: &self.update,
            is_installed: self.is_installed,
            gesto_runs: self.gesto_runs,
            programs: &self.programs,
            chosen: &mut self.chosen,
            requests: &mut self.requests,
            outcome: &mut self.outcome,
        };
        let is_over = if let Some(tutorial) = &mut self.tutorial {
            !tutorial.show(ui, &mut shared)
        } else {
            match self.tab {
                Tab::General => self.general.show(ui, &mut shared),
                Tab::Appearance => self.appearance.show(ui, &mut shared),
                Tab::Gestures => self.gestures.show(ui, &mut shared),
                Tab::Apps => self.apps.show(ui, &mut shared),
                Tab::Blocked => self.blocked.show(ui, &mut shared),
            }
            false
        };
        // Before the settings are written below, because `shared` borrows them.
        update::question(&ui.ctx().clone(), &mut shared);
        if is_over {
            self.tutorial = None;
            self.store.note(&SettingsChange::TutorialFinished);
            ui.ctx().request_repaint();
        }
    }

    /// Ends what the open page is in the middle of.
    fn leave(&mut self) {
        match self.tab {
            Tab::General => self.general.leave(),
            Tab::Appearance => {
                let changes = self.appearance.leave();
                self.requests
                    .extend(changes.into_iter().map(Request::Change));
            }
            Tab::Gestures => {
                let change = self.gestures.leave();
                self.requests.extend(change.map(Request::Change));
            }
            Tab::Apps => self.apps.leave(),
            Tab::Blocked => self.blocked.leave(),
        }
    }

    /// Does what the pages asked for while they were drawn.
    fn carry_out(&mut self, ctx: &egui::Context) {
        // No dialog wanted the last outcome, so a failure is shown above the page.
        if let Some(Err(text)) = self.outcome.take() {
            self.error = Some(text);
            ctx.request_repaint();
        }
        for request in std::mem::take(&mut self.requests) {
            match request {
                Request::Change(change) => {
                    let result = self.change(&change, ctx);
                    if result.is_ok() {
                        // An older failure is no longer true.
                        self.error = None;
                    }
                    // Of several changes in one frame, a failure must not be hidden by a success.
                    if !matches!(self.outcome, Some(Err(_))) {
                        self.outcome = Some(result);
                    }
                }
                Request::Autostart(enabled) => self.set_autostart(enabled),
                Request::ChooseExecutable => self.choose_executable(ctx),
                Request::CheckForUpdate => {
                    self.start_helper(UpdateGoal::Check, UpdateStatus::Checking, ctx);
                }
                Request::InstallUpdate(version) => self.install_update(version, ctx),
                Request::ConfirmUpdate => self.confirm_update(),
                Request::CancelUpdate => self.cancel_update(),
                Request::OpenReleasePage(version) => self.open_release_page(version),
                Request::StartTutorial => {
                    self.leave();
                    self.news = None;
                    self.tutorial = Some(TutorialView::new(self.store.view()));
                }
                Request::StartGesto => match gesto_process::start() {
                    Ok(()) => self.gesto_awaited = Some(Instant::now() + GESTO_START),
                    Err(_) => {
                        self.error = Some(texts::gesto_not_started(self.language).to_owned());
                    }
                },
            }
            ctx.request_repaint();
        }
    }

    /// Opens the file dialog, unless one is open already. It returns only when the user closes it,
    /// so it runs on a thread of its own, and this window goes on drawing behind it.
    fn choose_executable(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            return;
        }
        let title = texts::choose_app(self.language);
        let ctx = ctx.clone();
        let (sender, answer) = mpsc::channel();
        let started = thread::Builder::new()
            .name("file dialog".to_owned())
            .spawn(move || {
                let program = choose_executable(title).and_then(|path| program_at(&path));
                // Nobody receives it if the window is closed by now.
                let _ = sender.send(program);
                ctx.request_repaint();
            });
        self.dialog = started.is_ok().then_some(answer);
    }

    /// Takes the answer of the file dialog, if there is one.
    fn take_choice(&mut self) {
        let Some(dialog) = &self.dialog else {
            return;
        };
        match dialog.try_recv() {
            Ok(program) => {
                self.chosen = program;
                self.dialog = None;
            }
            Err(TryRecvError::Disconnected) => self.dialog = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    /// Starts the update program, unless the check is off.
    fn start_helper(&mut self, goal: UpdateGoal, status: UpdateStatus, ctx: &egui::Context) {
        self.cancel_update();
        if !self.store.view().checks_for_updates {
            return;
        }
        let (sender, messages) = mpsc::channel();
        let ctx = ctx.clone();
        let started = UpdateHelper::start(goal, move |message| {
            // Nobody receives it once the user has cancelled.
            let _ = sender.send(message);
            ctx.request_repaint();
        });
        match started {
            Ok(helper) => {
                self.helper = Some(helper);
                self.messages = Some(messages);
                self.update = status;
            }
            Err(_) => self.update = UpdateStatus::Failed(UpdateFailure::CannotStart),
        }
    }

    /// Installs `version`. The setup can only replace a Gesto that it installed itself.
    fn install_update(&mut self, version: ReleaseVersion, ctx: &egui::Context) {
        if self.is_installed {
            let status = UpdateStatus::Downloading(version, 0);
            self.start_helper(UpdateGoal::Install(version), status, ctx);
        } else {
            self.open_release_page(Some(version));
        }
    }

    /// The user agreed. The setup soon closes this window.
    fn confirm_update(&mut self) {
        let confirmed = self
            .helper
            .as_mut()
            .is_some_and(|helper| helper.confirm().is_ok());
        if confirmed {
            self.update = UpdateStatus::Installing;
        } else {
            self.cancel_update();
            self.update = UpdateStatus::Failed(UpdateFailure::CannotStart);
        }
    }

    /// Ends the update program and forgets what it still says.
    fn cancel_update(&mut self) {
        self.helper = None;
        self.messages = None;
        self.update = self.update.cancelled(self.store.view().checks_for_updates);
    }

    fn open_release_page(&mut self, version: Option<ReleaseVersion>) {
        let page = version.map_or_else(|| LATEST_RELEASE_PAGE.to_owned(), ReleaseVersion::page);
        if web_page::open(&page).is_err() {
            self.error = Some(texts::update_page_failed(self.language).to_owned());
        }
    }

    /// Takes what the update program said, and stops it if the check was switched off.
    fn follow_the_update(&mut self) {
        let is_starting = self.update == UpdateStatus::Installing;
        if !self.store.view().checks_for_updates
            && self.update != UpdateStatus::Idle
            && !is_starting
        {
            self.cancel_update();
        }
        let messages: Vec<UpdateMessage> = self
            .messages
            .as_ref()
            .map(|messages| messages.try_iter().collect())
            .unwrap_or_default();
        for message in messages {
            self.update = self.update.after(message);
            // It ends by itself after its result.
            if let UpdateMessage::Result(_) = message {
                self.helper = None;
                self.messages = None;
            }
        }
        if self.update == UpdateStatus::Idle && self.store.view().checks_for_updates {
            let announced = self.store.view().announced_update;
            self.update = UpdateStatus::known(announced, ReleaseVersion::RUNNING);
        }
    }

    /// Looks for a Gesto that was just started, for a few seconds.
    fn await_gesto(&mut self, ctx: &egui::Context) {
        let Some(until) = self.gesto_awaited else {
            return;
        };
        self.gesto_runs = gesto_process::is_running();
        if self.gesto_runs {
            self.gesto_awaited = None;
        } else if Instant::now() >= until {
            self.gesto_awaited = None;
            self.error = Some(texts::gesto_not_started(self.language).to_owned());
        } else {
            ctx.request_repaint_after(GESTO_LOOK);
        }
    }

    /// Saves a change. The error is the message for the user.
    fn change(&mut self, change: &SettingsChange, ctx: &egui::Context) -> Result<(), String> {
        // A folder that was deleted is created again, and the old watch does not see it.
        let is_new_folder = !self.store.folder().is_dir();
        let result = self.store.change(change);
        // A lock can go away without a change of the file, which the watch would not report.
        if !self.store.view().file_is_usable {
            self.retry_at = Some(Instant::now() + RETRY);
        }
        if is_new_folder {
            self.watch = None;
        }
        self.keep_watching(ctx);
        result.map_err(|error| match error {
            SaveError::Refused(refusal) => texts::refusal(self.language, &refusal),
            SaveError::Failed(code) => texts::save_failure(self.language, code),
        })
    }

    /// Reads the files again if they changed or could not be read before.
    fn follow_the_files(&mut self, ctx: &egui::Context) {
        let is_due = self.retry_at.is_some_and(|at| at <= Instant::now());
        if self.changed.swap(false, Ordering::AcqRel) || is_due {
            self.retry_at = self.store.reload().then(|| Instant::now() + RETRY);
            if !self.store.folder().is_dir() {
                // The old watch stays silent even if the folder is created again.
                self.watch = None;
            }
            self.keep_watching(ctx);
            self.autostart = starts_at_login();
            self.gesto_runs = gesto_process::is_running();
        }
        if let Some(at) = self.retry_at {
            ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
        }
    }

    /// Starts watching again if that has ended.
    fn keep_watching(&mut self, ctx: &egui::Context) {
        if !self.watch.as_ref().is_some_and(SettingsWatch::is_running) {
            self.watch = watch_settings(&self.store, &self.changed, ctx);
        }
    }

    /// Changes the entry that starts Gesto at login, and shows what holds afterwards.
    fn set_autostart(&mut self, enabled: bool) {
        let result = Autostart::for_gesto().and_then(|entry| {
            if enabled {
                entry.enable()
            } else {
                entry.disable()
            }
        });
        self.error = match result {
            Ok(()) => None,
            Err(error) => {
                let code = error.code().0;
                Some(failure_text(Failure::Autostart, code, self.language))
            }
        };
        self.autostart = starts_at_login();
    }
}

/// Puts what a text field copied in this frame on the clipboard of Windows. The window library
/// keeps it only for itself.
fn pass_on_copied(ctx: &egui::Context) {
    let copied = ctx.output(|output| {
        output
            .commands
            .iter()
            .rev()
            .find_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            })
    });
    if let Some(text) = copied {
        // Nothing to do if another program holds the clipboard; the user can copy again.
        let _ = gesto::clipboard::set_text(&text);
    }
}

/// Whether Windows starts the Gesto in the folder of this program at login.
fn starts_at_login() -> bool {
    Autostart::for_gesto().is_ok_and(|entry| entry.is_enabled())
}

/// Wakes the window when the settings change outside of it. `None` if the folder is gone.
fn watch_settings(
    store: &Store,
    changed: &Arc<AtomicBool>,
    ctx: &egui::Context,
) -> Option<SettingsWatch> {
    let changed = Arc::clone(changed);
    let ctx = ctx.clone();
    SettingsWatch::start(store.folder().to_owned(), move || {
        changed.store(true, Ordering::Release);
        ctx.request_repaint();
    })
    .ok()
}

/// The colors of both themes with the current accent color, already in use.
fn palettes(ctx: &egui::Context) -> (Palette, Palette) {
    let accent = accent_color();
    let light = Palette::new(false, accent);
    let dark = Palette::new(true, accent);
    style::apply(ctx, &light, &dark);
    (light, dark)
}

/// One entry of the list of pages. `true` when it was clicked.
fn sidebar_item(
    ui: &mut Ui,
    palette: &Palette,
    tab: Tab,
    selected: bool,
    language: Language,
) -> bool {
    let size = Vec2::new(ui.available_width(), 32.0);
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        Some(palette.accent)
    } else if response.hovered() || response.has_focus() {
        Some(palette.control)
    } else {
        None
    };
    let painter = ui.painter();
    if let Some(fill) = fill {
        painter.rect_filled(area, CornerRadius::same(7), fill);
    }
    let (symbol_color, text_color) = if selected {
        (palette.on_accent, palette.on_accent)
    } else {
        (palette.highlight, palette.text)
    };
    painter.text(
        Pos2::new(area.left() + 19.0, area.center().y),
        Align2::CENTER_CENTER,
        tab.glyph(),
        icon_font(16.0),
        symbol_color,
    );
    painter.text(
        Pos2::new(area.left() + 38.0, area.center().y),
        Align2::LEFT_CENTER,
        tab.title(language),
        FontId::proportional(14.0),
        text_color,
    );
    response.clicked()
}

/// A failure above the page. `true` when the user closed it.
fn banner(ui: &mut Ui, palette: &Palette, text: &str, language: Language) -> bool {
    let closed = Frame::new()
        .fill(palette.error.gamma_multiply(0.15))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let closed =
                    icon_button(ui, palette, glyph::CLOSE, texts::close(language)).clicked();
                // Labels in a row do not wrap by themselves.
                let text = egui::RichText::new(text).color(palette.error);
                ui.add(egui::Label::new(text).wrap());
                closed
            })
            .inner
        })
        .inner;
    ui.add_space(12.0);
    closed
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        recorder::filter(ctx, input);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // The accent color can only change while another program is in front.
        let focused = ctx.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, Event::WindowFocused(true)))
        });
        if focused {
            (self.light, self.dark) = palettes(ctx);
            self.gesto_runs = gesto_process::is_running();
            // The user may have opened the program that was missing from the list.
            self.read_programs();
            // In case the folder could not be watched in the meantime.
            self.changed.store(true, Ordering::Release);
        }
        self.follow_the_files(ctx);
        self.take_choice();
        self.await_gesto(ctx);
        self.follow_the_update();
        if let Some(page) = self.asked.try_iter().last() {
            self.open_page(page);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let palette = match ui.ctx().theme() {
            Theme::Dark => self.dark,
            Theme::Light => self.light,
        };
        if self.tutorial.is_none() {
            let side = Frame::new()
                .fill(palette.sidebar)
                .inner_margin(Margin::same(10));
            egui::Panel::left("pages")
                .exact_size(200.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(side)
                .show(ui, |ui| self.sidebar(ui, &palette));
        }
        let page = Frame::new()
            .fill(palette.window)
            .inner_margin(Margin::symmetric(26, 20));
        egui::CentralPanel::default()
            .frame(page)
            .show(ui, |ui| self.page(ui, &palette));
        if let Some(news) = &self.news
            && !news.show(ui.ctx(), &palette, self.language)
        {
            self.news = None;
        }
        // No picker is open that wanted it.
        self.chosen = None;
        self.carry_out(ui.ctx());
        pass_on_copied(ui.ctx());
    }

    /// Saves what the user changed right before closing the window.
    fn on_exit(&mut self) {
        self.leave();
        for request in std::mem::take(&mut self.requests) {
            if let Request::Change(change) = request {
                // The window is gone, so there is nowhere left to show a failure.
                let _ = self.store.change(&change);
            }
        }
        // Closing the window skips the tutorial.
        if self.tutorial.take().is_some() {
            self.store.note(&SettingsChange::TutorialFinished);
        }
    }
}
