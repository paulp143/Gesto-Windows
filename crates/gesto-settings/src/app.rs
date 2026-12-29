//! The window: the list of pages at the left, the open page at the right. Pages only draw and ask
//! for changes; the window carries them out after drawing.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, CornerRadius, Event, FontId, Frame, Margin, Pos2, Sense, Theme, Ui, Vec2,
};
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, wgpu};
use gesto::accent_color::accent_color;
use gesto::open_programs::{Program, open_programs};
use gesto::tray_menu::Language;
use gesto_core::SettingsView;

use crate::panes::appearance::AppearancePane;
use crate::panes::apps::AppsPane;
use crate::panes::blocked::BlockedPane;
use crate::panes::general::GeneralPane;
use crate::panes::gestures::GesturesPane;
use crate::ready::Ready;
use crate::recorder;
use crate::request::Request;
use crate::sample::Sample;
use crate::style::{self, Palette, icon_font, install_fonts, program_icon};
use crate::widgets::{icon_button, note};
use crate::{glyph, texts};

/// Opens the window and returns when it is closed.
pub fn run(language: Language) -> eframe::Result {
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
            Ok(Box::new(App::new(language, &cc.egui_ctx)))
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
    /// What can be operated.
    pub ready: Ready,
    /// The programs with an open window, to choose an app from.
    pub programs: &'a [Program],
    /// What the user asks for.
    pub requests: &'a mut Vec<Request>,
    /// Outcome of the last change, for one frame. An open dialog takes it: `Ok` closes it, `Err`
    /// is its message. What nobody takes is shown above the page.
    pub outcome: &'a mut Option<Result<(), String>>,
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
    sample: Sample,
    requests: Vec<Request>,
    outcome: Option<Result<(), String>>,
    /// Shown above the page until the user closes it.
    error: Option<String>,
}

impl App {
    fn new(language: Language, ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::ThemePreference::System);
        let (light, dark) = palettes(ctx);
        Self {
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
            sample: Sample::new(),
            requests: Vec::new(),
            outcome: None,
            error: None,
        }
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
        ui.add_space(12.0);
        note(ui, palette, texts::sample_note(self.language));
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
        let mut shared = Shared {
            language: self.language,
            palette,
            view: &self.sample.view,
            autostart: self.sample.autostart,
            ready: Ready::ALL,
            programs: &self.programs,
            requests: &mut self.requests,
            outcome: &mut self.outcome,
        };
        match self.tab {
            Tab::General => self.general.show(ui, &mut shared),
            Tab::Appearance => self.appearance.show(ui, &mut shared),
            Tab::Gestures => self.gestures.show(ui, &mut shared),
            Tab::Apps => self.apps.show(ui, &mut shared),
            Tab::Blocked => self.blocked.show(ui, &mut shared),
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
                    self.sample.apply(&change);
                    self.outcome = Some(Ok(()));
                }
                Request::Autostart(enabled) => self.sample.autostart = enabled,
                Request::ChooseExecutable => {}
            }
            ctx.request_repaint();
        }
    }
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
        (palette.accent, palette.text)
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
            // The user may have opened the program that was missing from the list.
            self.read_programs();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let palette = match ui.ctx().theme() {
            Theme::Dark => self.dark,
            Theme::Light => self.light,
        };
        let side = Frame::new()
            .fill(palette.sidebar)
            .inner_margin(Margin::same(10));
        egui::Panel::left("pages")
            .exact_size(200.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(side)
            .show(ui, |ui| self.sidebar(ui, &palette));
        let page = Frame::new()
            .fill(palette.window)
            .inner_margin(Margin::symmetric(26, 20));
        egui::CentralPanel::default()
            .frame(page)
            .show(ui, |ui| self.page(ui, &palette));
        self.carry_out(ui.ctx());
    }
}
