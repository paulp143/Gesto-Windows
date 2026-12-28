//! The window itself: three views in one window, the list, the editor and the open programs.

use eframe::egui::{self, Align2, FontData, FontId, Key, Pos2, Sense, Shape, Stroke, Vec2};
use gesto_core::{BoundAction, Gesture, ShortcutKey, ShortcutModifiers, SpecialKey};
use gesto_ui_model::bindings::{ARROWS, BUILT_IN, Binding, Bindings, arrow};
use gesto_ui_model::draft::Draft;
use gesto_ui_model::shortcut;
use gesto_ui_model::system;
use gesto_ui_model::text::{
    Language, Text, action_name, arrows, bind_message, shortcut_message, text,
};

/// Size of the drawing field in points.
const FIELD: Vec2 = Vec2::new(300.0, 210.0);

/// Segoe UI, relative to the Windows folder. It is read once at start and not written.
const SEGOE_UI: &str = "Fonts\\segoeui.ttf";

/// Starts the window and returns when it closes.
pub fn run(language: Language) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(text(language, Text::WindowTitle))
            .with_inner_size([840.0, 600.0])
            .with_min_inner_size([680.0, 500.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_options(),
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
            setup(&cc.egui_ctx);
            Ok(Box::new(App::new(language)))
        }),
    )
}

/// Only DX12 is asked for. wgpu sorts the software adapter (WARP) last but keeps it, so it is
/// used when the VM has no hardware adapter. The OpenGL backend is not requested at all.
fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut create_new = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    create_new.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::DX12;
    eframe::egui_wgpu::WgpuConfiguration {
        wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(create_new),
        ..Default::default()
    }
}

/// Follows the Windows theme and uses Segoe UI when the font file can be read.
fn setup(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::System);
    // The same generous spacing as the Win32 prototype, so that the comparison is fair.
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(12.0, 8.0);
        style.spacing.button_padding = Vec2::new(16.0, 8.0);
        for (kind, size) in [
            (egui::TextStyle::Body, 14.0),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Small, 13.0),
            (egui::TextStyle::Heading, 22.0),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
    });
    if let Some(bytes) = segoe_ui() {
        ctx.add_font(egui::FontInsert::new(
            "Segoe UI",
            FontData::from_owned(bytes),
            vec![egui::InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority: egui::FontPriority::Highest,
            }],
        ));
    }
}

fn segoe_ui() -> Option<Vec<u8>> {
    let windows = std::env::var_os("WINDIR")?;
    std::fs::read(std::path::Path::new(&windows).join(SEGOE_UI)).ok()
}

/// Which part of the window is shown.
enum View {
    /// The global gestures and the apps.
    List,
    /// The editor. `target` is the index of the gesture that is changed, `None` for a new one.
    Editor(Editing),
    /// The open programs, to choose an app from.
    OpenPrograms,
}

/// What the editor holds while it is open.
struct Editing {
    target: Option<usize>,
    draft: Draft,
    /// The points of the last stroke, in field coordinates.
    stroke: Vec<(f64, f64)>,
    action: Option<BoundAction>,
    recording: bool,
    message: Option<String>,
}

impl Editing {
    fn new(binding: Option<(usize, &Binding)>) -> Self {
        let (target, draft, action) = match binding {
            Some((index, binding)) => (
                Some(index),
                Draft::from_gesture(binding.gesture()),
                Some(binding.action().clone()),
            ),
            None => (None, Draft::default(), None),
        };
        Self {
            target,
            draft,
            stroke: Vec::new(),
            action,
            recording: false,
            message: None,
        }
    }
}

struct App {
    language: Language,
    bindings: Bindings,
    apps: Vec<String>,
    view: View,
    selected: Option<usize>,
    open_programs: Vec<String>,
    selected_program: Option<usize>,
    confirm_delete: Option<usize>,
}

impl App {
    fn new(language: Language) -> Self {
        Self {
            language,
            bindings: Bindings::start(),
            apps: Vec::new(),
            view: View::List,
            selected: None,
            open_programs: Vec::new(),
            selected_program: None,
            confirm_delete: None,
        }
    }

    fn t(&self, key: Text) -> &'static str {
        text(self.language, key)
    }

    /// Shows the current view and switches to the next one.
    fn show(&mut self, ui: &mut egui::Ui) {
        let view = std::mem::replace(&mut self.view, View::List);
        self.view = match view {
            View::List => self.list(ui),
            View::Editor(editing) => self.editor(ui, editing),
            View::OpenPrograms => self.open_programs(ui),
        };
    }

    fn list(&mut self, ui: &mut egui::Ui) -> View {
        let mut next = View::List;
        ui.heading(self.t(Text::Gestures));
        ui.label(
            egui::RichText::new(self.t(Text::PreviewOnly))
                .weak()
                .small(),
        );
        egui::ScrollArea::vertical()
            .max_height(270.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (index, binding) in self.bindings.items().iter().enumerate() {
                    let label = format!(
                        "{}    {}",
                        arrows(binding.gesture()),
                        action_name(self.language, binding.action())
                    );
                    if ui
                        .selectable_label(self.selected == Some(index), label)
                        .clicked()
                    {
                        self.selected = Some(index);
                    }
                }
            });
        let has_selection = self.selected.is_some();
        ui.horizontal(|ui| {
            if ui.button(self.t(Text::AddGesture)).clicked() {
                next = View::Editor(Editing::new(None));
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(self.t(Text::ChangeGesture)),
                )
                .clicked()
                && let Some(index) = self.selected
                && let Some(binding) = self.bindings.items().get(index)
            {
                next = View::Editor(Editing::new(Some((index, binding))));
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(self.t(Text::DeleteGesture)),
                )
                .clicked()
            {
                self.confirm_delete = self.selected;
            }
        });

        ui.separator();
        ui.heading(self.t(Text::Apps));
        if self.apps.is_empty() {
            ui.label(egui::RichText::new("-").weak());
        }
        for app in &self.apps {
            ui.label(app);
        }
        if ui.button(self.t(Text::AddApp)).clicked() {
            self.open_programs = system::open_programs();
            self.selected_program = None;
            next = View::OpenPrograms;
        }
        next
    }

    fn editor(&mut self, ui: &mut egui::Ui, mut editing: Editing) -> View {
        let title = if editing.target.is_some() {
            Text::EditGesture
        } else {
            Text::NewGesture
        };
        ui.heading(self.t(title));
        ui.horizontal_top(|ui| {
            field(ui, &mut editing, self.t(Text::DrawHere));
            ui.vertical(|ui| {
                ui.label(self.t(Text::Preview));
                let preview = editing.draft.gesture();
                let shown = if preview.is_empty() {
                    "-".to_owned()
                } else {
                    arrows(&preview)
                };
                ui.label(egui::RichText::new(shown).size(28.0));
                ui.horizontal(|ui| {
                    for direction in ARROWS {
                        if ui.button(arrow(direction).to_string()).clicked() {
                            editing.draft.push(direction);
                        }
                    }
                });
                if ui.button(self.t(Text::RemoveLast)).clicked() {
                    editing.draft.remove_last();
                }
            });
        });

        ui.separator();
        ui.label(self.t(Text::Action));
        ui.horizontal_wrapped(|ui| {
            for action in BUILT_IN {
                let candidate = BoundAction::BuiltIn(action);
                let selected = editing.action.as_ref() == Some(&candidate);
                let name = action_name(self.language, &candidate);
                if ui.selectable_label(selected, name).clicked() {
                    editing.action = Some(candidate);
                    editing.recording = false;
                    editing.message = None;
                }
            }
        });
        ui.horizontal(|ui| {
            let recording_text = if editing.recording {
                self.t(Text::RecordingHint)
            } else {
                self.t(Text::RecordShortcut)
            };
            if ui
                .selectable_label(editing.recording, recording_text)
                .clicked()
            {
                editing.recording = !editing.recording;
                editing.message = None;
            }
            if let Some(action) = &editing.action {
                ui.label(format!("→ {}", action_name(self.language, action)));
            }
        });
        if editing.recording {
            self.read_shortcut(ui.ctx(), &mut editing);
        }
        if let Some(message) = &editing.message {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }

        ui.separator();
        let (mut save, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            save = ui.button(self.t(Text::Save)).clicked();
            cancel = ui.button(self.t(Text::Cancel)).clicked();
        });
        if cancel {
            return View::List;
        }
        if save {
            match self.try_save(&editing) {
                Ok(()) => return View::List,
                Err(message) => editing.message = Some(message),
            }
        }
        View::Editor(editing)
    }

    /// Stores the gesture of the editor. The error is the message for the user.
    fn try_save(&mut self, editing: &Editing) -> Result<(), String> {
        let Some(action) = editing.action.clone() else {
            return Err(self.t(Text::ChooseAction).to_owned());
        };
        let gesture: Gesture = editing.draft.gesture();
        let result = match editing.target {
            Some(index) => self.bindings.change(index, gesture, action),
            None => self.bindings.add(gesture, action),
        };
        result.map_err(|error| bind_message(self.language, &error))
    }

    /// Takes the key pressed while recording. Escape cancels.
    fn read_shortcut(&self, ctx: &egui::Context, editing: &mut Editing) {
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if key == Key::Escape {
                editing.recording = false;
                editing.message = None;
                continue;
            }
            let modifiers = ShortcutModifiers {
                control: modifiers.ctrl,
                option: modifiers.alt,
                shift: modifiers.shift,
                command: false,
            };
            match shortcut::record(shortcut_key(key), modifiers) {
                Ok(action) => {
                    editing.action = Some(action);
                    editing.recording = false;
                    editing.message = None;
                }
                Err(error) => {
                    editing.message = Some(shortcut_message(self.language, error).to_owned());
                }
            }
        }
    }

    fn open_programs(&mut self, ui: &mut egui::Ui) -> View {
        let mut next = View::OpenPrograms;
        ui.heading(self.t(Text::OpenPrograms));
        egui::ScrollArea::vertical()
            .max_height(380.0)
            .show(ui, |ui| {
                for (index, name) in self.open_programs.iter().enumerate() {
                    if ui
                        .selectable_label(self.selected_program == Some(index), name)
                        .clicked()
                    {
                        self.selected_program = Some(index);
                    }
                }
            });
        ui.horizontal(|ui| {
            let chosen = self
                .selected_program
                .and_then(|index| self.open_programs.get(index));
            if ui
                .add_enabled(chosen.is_some(), egui::Button::new(self.t(Text::Add)))
                .clicked()
                && let Some(name) = chosen.cloned()
            {
                if !self.apps.contains(&name) {
                    self.apps.push(name);
                }
                next = View::List;
            }
            if ui.button(self.t(Text::Back)).clicked() {
                next = View::List;
            }
        });
        next
    }

    fn confirm_delete(&mut self, ctx: &egui::Context) {
        let Some(index) = self.confirm_delete else {
            return;
        };
        let mut answer = None;
        egui::Window::new(self.t(Text::ConfirmDeleteTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(self.t(Text::ConfirmDeleteQuestion));
                ui.horizontal(|ui| {
                    if ui.button(self.t(Text::Yes)).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(self.t(Text::No)).clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(true) => {
                self.bindings.delete(index);
                self.selected = None;
                self.confirm_delete = None;
            }
            Some(false) => self.confirm_delete = None,
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame = egui::Frame::central_panel(ui.style()).inner_margin(24.0);
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| self.show(ui));
        self.confirm_delete(ui.ctx());
    }
}

/// Draws the stroke of the editor and recognizes it when the button is released.
fn field(ui: &mut egui::Ui, editing: &mut Editing, caption: &str) {
    let (rect, response) = ui.allocate_exact_size(FIELD, Sense::drag());
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals().clone();
    painter.rect_filled(rect, 6.0, visuals.extreme_bg_color);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Inside,
    );
    if response.drag_started_by(egui::PointerButton::Primary) {
        editing.stroke.clear();
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(position) = response.interact_pointer_pos()
    {
        let local = position - rect.min;
        editing
            .stroke
            .push((f64::from(local.x), f64::from(local.y)));
    }
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        editing.draft.draw(&editing.stroke);
    }
    if editing.stroke.len() >= 2 {
        let points: Vec<Pos2> = editing
            .stroke
            .iter()
            .map(|&(x, y)| rect.min + Vec2::new(x as f32, y as f32))
            .collect();
        painter.add(Shape::line(
            points,
            Stroke::new(3.0, visuals.selection.bg_fill),
        ));
    }
    painter.text(
        rect.left_top() + Vec2::new(10.0, 8.0),
        Align2::LEFT_TOP,
        caption,
        FontId::proportional(13.0),
        visuals.weak_text_color(),
    );
}

/// The shortcut key of an egui key, or `None` for keys that a shortcut cannot use.
fn shortcut_key(key: Key) -> Option<ShortcutKey> {
    let character = match key {
        Key::ArrowLeft => return Some(ShortcutKey::Special(SpecialKey::LeftArrow)),
        Key::ArrowRight => return Some(ShortcutKey::Special(SpecialKey::RightArrow)),
        Key::ArrowUp => return Some(ShortcutKey::Special(SpecialKey::UpArrow)),
        Key::ArrowDown => return Some(ShortcutKey::Special(SpecialKey::DownArrow)),
        Key::Tab => return Some(ShortcutKey::Special(SpecialKey::Tab)),
        Key::Space => return Some(ShortcutKey::Special(SpecialKey::Space)),
        Key::Home => return Some(ShortcutKey::Special(SpecialKey::Home)),
        Key::End => return Some(ShortcutKey::Special(SpecialKey::End)),
        Key::PageUp => return Some(ShortcutKey::Special(SpecialKey::PageUp)),
        Key::PageDown => return Some(ShortcutKey::Special(SpecialKey::PageDown)),
        Key::Backspace => return Some(ShortcutKey::Special(SpecialKey::Backspace)),
        Key::Minus => '-',
        Key::Equals => '=',
        Key::Comma => ',',
        Key::Period => '.',
        Key::Semicolon => ';',
        Key::Slash => '/',
        Key::Backslash => '\\',
        Key::OpenBracket => '[',
        Key::CloseBracket => ']',
        Key::Backtick => '`',
        Key::Quote => '\'',
        // Letters and digits are named by their character.
        _ => {
            let name = key.name();
            let mut characters = name.chars();
            return match (characters.next(), characters.next()) {
                (Some(character), None) if character.is_ascii_alphanumeric() => {
                    Some(ShortcutKey::Character(character.to_ascii_lowercase()))
                }
                _ => None,
            };
        }
    };
    Some(ShortcutKey::Character(character))
}
