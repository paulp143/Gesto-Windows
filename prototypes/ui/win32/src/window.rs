//! The main window of the Win32 prototype: the three views, the editor, and the message handling.
//! Every control is a real child window. Buttons, list boxes and labels are owner-drawn or
//! colored where the system would paint them in light colors.

use std::ffi::c_void;

use gesto_core::{BoundAction, Gesture, ShortcutKey, ShortcutModifiers, SpecialKey};
use gesto_ui_model::bindings::{ARROWS, BUILT_IN, Binding, Bindings, arrow};
use gesto_ui_model::draft::Draft;
use gesto_ui_model::shortcut;
use gesto_ui_model::system;
use gesto_ui_model::text::{
    Language, Text, action_name, arrows, bind_message, shortcut_message, text,
};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, FillRect, HDC, InvalidateRect, PAINTSTRUCT, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_BUTTON, ODT_LISTBOX};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, ReleaseCapture, SetCapture, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetDlgCtrlID, GetDlgItem, GetMessageW, GetParent, GetWindowLongPtrW, IDYES,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, MB_ICONQUESTION, MB_YESNO, MSG, MessageBoxW,
    MoveWindow, PostQuitMessage, RegisterClassExW, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER,
    SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORLISTBOX,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MEASUREITEM, WM_MOUSEMOVE, WM_NCCREATE, WM_NCDESTROY,
    WM_PAINT, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE, WM_SYSKEYDOWN, WNDCLASSEXW, WS_CHILD,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWLP_USERDATA, HCURSOR, IDC_ARROW, LoadCursorW, WNDPROC,
};
use windows::core::{PCWSTR, w};

use crate::paint::{Fonts, Theme, draw_button, draw_field, draw_row};

/// The main window. Its children are the controls of all views.
const MAIN_CLASS: PCWSTR = w!("GestoSettingsWin32");
/// The drawing field. It is a plain window that paints the stroke.
const FIELD_CLASS: PCWSTR = w!("GestoSettingsField");

const ID_HEADING: i32 = 100;
const ID_NOTE: i32 = 101;
const ID_LIST: i32 = 102;
const ID_ADD: i32 = 103;
const ID_CHANGE: i32 = 104;
const ID_DELETE: i32 = 105;
const ID_APPS_HEADING: i32 = 106;
const ID_APPS: i32 = 107;
const ID_ADD_APP: i32 = 108;
const ID_OPEN: i32 = 110;
const ID_OPEN_ADD: i32 = 111;
const ID_BACK: i32 = 112;
const ID_FIELD: i32 = 120;
const ID_PREVIEW_CAPTION: i32 = 121;
const ID_PREVIEW: i32 = 122;
/// Four ids, one per entry of `ARROWS`.
const ID_ARROW_BASE: i32 = 123;
const ID_REMOVE_LAST: i32 = 127;
const ID_ACTION_HEADING: i32 = 128;
/// Six ids, one per entry of `BUILT_IN`.
const ID_ACTION_BASE: i32 = 130;
const ID_RECORD: i32 = 140;
const ID_HINT: i32 = 141;
const ID_MESSAGE: i32 = 142;
const ID_SAVE: i32 = 143;
const ID_CANCEL: i32 = 144;

/// Notification codes of `WM_COMMAND`.
const BN_CLICKED: u32 = 0;
const LBN_SELCHANGE: u32 = 1;
/// Style bits that the windows crate does not name for these controls.
const BS_OWNERDRAW: u32 = 0x0B;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_HASSTRINGS: u32 = 0x0040;
const LBS_OWNERDRAWFIXED: u32 = 0x0010;
const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
const SS_LEFT: u32 = 0x0000;
const MK_LBUTTON: usize = 0x0001;
const VK_ESCAPE: u16 = 0x1B;

/// Which part of the window is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    List,
    Editor,
    OpenPrograms,
}

/// What the editor holds while it is open.
struct Editing {
    target: Option<usize>,
    draft: Draft,
    /// The points of the last stroke, in field pixels.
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

/// Everything the window shows. It lives in a box whose pointer is stored in the window.
struct State {
    window: HWND,
    language: Language,
    dpi: u32,
    dark: bool,
    theme: Theme,
    fonts: Fonts,
    bindings: Bindings,
    apps: Vec<String>,
    view: View,
    open_programs: Vec<String>,
    editing: Editing,
}

/// Creates the window and runs the message loop until the window closes.
pub fn run() -> windows::core::Result<()> {
    // SAFETY: RoInitialize starts the WinRT runtime on this thread. It is needed for the theme
    // query. A failure only leaves the theme at light.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    register_classes();
    let language = system::ui_language();
    // SAFETY: GetDpiForSystem has no arguments and no preconditions.
    let dpi = unsafe { GetDpiForSystem() };
    let state = Box::into_raw(Box::new(State::new(language, dpi)));
    let title = wide(text(language, Text::WindowTitle));
    // SAFETY: the class is registered above, the title is NUL-terminated, and the state pointer
    // is stored by WM_NCCREATE. The window is destroyed only by the message loop.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            MAIN_CLASS,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            840 * dpi as i32 / 96,
            600 * dpi as i32 / 96,
            None,
            None,
            Some(instance()),
            Some(state.cast::<c_void>()),
        )
    }?;
    // SAFETY: the window handle is valid; ShowWindow only changes its visibility.
    let _ = unsafe { ShowWindow(window, SW_SHOW) };
    let mut message = MSG::default();
    // SAFETY: the message is a valid out pointer; the loop ends when GetMessageW returns 0 or -1.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: the message comes from GetMessageW above.
        let _ = unsafe { TranslateMessage(&message) };
        // SAFETY: as above; the message is dispatched to the window procedure of its window.
        unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}

/// Registers the window class of the main window and the drawing field.
fn register_classes() {
    // SAFETY: the standard arrow cursor is a system resource that the call only loads.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    register_class(MAIN_CLASS, Some(main_proc), cursor);
    register_class(FIELD_CLASS, Some(field_proc), cursor);
}

/// Registers one window class. Its procedure receives every message of its windows.
fn register_class(name: PCWSTR, procedure: WNDPROC, cursor: HCURSOR) {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: procedure,
        hInstance: instance(),
        hCursor: cursor,
        lpszClassName: name,
        ..Default::default()
    };
    // SAFETY: the class is copied by the call, and its name and procedure live for the program.
    let _ = unsafe { RegisterClassExW(&class) };
}

/// The module handle of this program.
fn instance() -> HINSTANCE {
    // SAFETY: a null name asks for the module of the executable; the call has no other effects.
    let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    HINSTANCE(module.0)
}

/// A NUL-terminated UTF-16 copy of `value`.
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

/// The state of a window of ours, or `None` before `WM_NCCREATE`.
fn state_of<'a>(window: HWND) -> Option<&'a mut State> {
    // SAFETY: the user data is the state pointer that WM_NCCREATE stored. It stays valid until
    // WM_NCDESTROY, and the handlers use the reference only while one message is handled.
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut State;
    // SAFETY: the pointer is null or points at the live state, as described above.
    unsafe { pointer.as_mut() }
}

/// The state of the main window that owns the drawing field `field`.
fn parent_state<'a>(field: HWND) -> Option<&'a mut State> {
    // SAFETY: the field is a child of the main window, which therefore exists.
    let parent = unsafe { GetParent(field) }.unwrap_or_default();
    state_of(parent)
}

/// The control with `id` in the main window.
fn control(window: HWND, id: i32) -> HWND {
    // SAFETY: the window is ours and the id names a child that was created with it.
    unsafe { GetDlgItem(Some(window), id) }.unwrap_or_default()
}

/// The ids of every control of the main window.
fn all_ids() -> impl Iterator<Item = i32> {
    [
        ID_HEADING,
        ID_NOTE,
        ID_LIST,
        ID_ADD,
        ID_CHANGE,
        ID_DELETE,
        ID_APPS_HEADING,
        ID_APPS,
        ID_ADD_APP,
        ID_OPEN,
        ID_OPEN_ADD,
        ID_BACK,
        ID_FIELD,
        ID_PREVIEW_CAPTION,
        ID_PREVIEW,
        ID_REMOVE_LAST,
        ID_ACTION_HEADING,
        ID_RECORD,
        ID_HINT,
        ID_MESSAGE,
        ID_SAVE,
        ID_CANCEL,
    ]
    .into_iter()
    .chain(ID_ARROW_BASE..ID_ARROW_BASE + 4)
    .chain(ID_ACTION_BASE..ID_ACTION_BASE + 6)
}

/// Whether the control with `id` is part of `view`.
fn belongs(view: View, id: i32) -> bool {
    let arrow = (ID_ARROW_BASE..ID_ARROW_BASE + 4).contains(&id);
    let action = (ID_ACTION_BASE..ID_ACTION_BASE + 6).contains(&id);
    match view {
        View::List => matches!(
            id,
            ID_HEADING
                | ID_NOTE
                | ID_LIST
                | ID_ADD
                | ID_CHANGE
                | ID_DELETE
                | ID_APPS_HEADING
                | ID_APPS
                | ID_ADD_APP
        ),
        View::Editor => {
            arrow
                || action
                || matches!(
                    id,
                    ID_HEADING
                        | ID_FIELD
                        | ID_PREVIEW_CAPTION
                        | ID_PREVIEW
                        | ID_REMOVE_LAST
                        | ID_ACTION_HEADING
                        | ID_RECORD
                        | ID_HINT
                        | ID_MESSAGE
                        | ID_SAVE
                        | ID_CANCEL
                )
        }
        View::OpenPrograms => matches!(id, ID_HEADING | ID_OPEN | ID_OPEN_ADD | ID_BACK),
    }
}

impl State {
    fn new(language: Language, dpi: u32) -> Self {
        let dark = prefers_dark();
        Self {
            window: HWND::default(),
            language,
            dpi,
            dark,
            theme: Theme::new(dark),
            fonts: Fonts::new(dpi),
            bindings: Bindings::start(),
            apps: Vec::new(),
            view: View::List,
            open_programs: Vec::new(),
            editing: Editing::new(None),
        }
    }

    fn t(&self, key: Text) -> &'static str {
        text(self.language, key)
    }

    /// Creates the controls, sets their texts and fonts, and shows the list.
    fn build(&mut self) {
        let window = self.window;
        let statics = [
            (ID_NOTE, self.t(Text::PreviewOnly)),
            (ID_APPS_HEADING, self.t(Text::Apps)),
            (ID_PREVIEW_CAPTION, self.t(Text::Preview)),
            (ID_ACTION_HEADING, self.t(Text::Action)),
            (ID_HINT, ""),
            (ID_MESSAGE, ""),
        ];
        for (id, label) in statics {
            create(window, w!("STATIC"), label, SS_LEFT, id);
        }
        let buttons = [
            (ID_ADD, self.t(Text::AddGesture)),
            (ID_CHANGE, self.t(Text::ChangeGesture)),
            (ID_DELETE, self.t(Text::DeleteGesture)),
            (ID_ADD_APP, self.t(Text::AddApp)),
            (ID_OPEN_ADD, self.t(Text::Add)),
            (ID_BACK, self.t(Text::Back)),
            (ID_REMOVE_LAST, self.t(Text::RemoveLast)),
            (ID_RECORD, self.t(Text::RecordShortcut)),
            (ID_SAVE, self.t(Text::Save)),
            (ID_CANCEL, self.t(Text::Cancel)),
        ];
        for (id, label) in buttons {
            create(window, w!("BUTTON"), label, BS_OWNERDRAW, id);
        }
        for (index, direction) in ARROWS.iter().enumerate() {
            let label = arrow(*direction).to_string();
            create(
                window,
                w!("BUTTON"),
                &label,
                BS_OWNERDRAW,
                ID_ARROW_BASE + index as i32,
            );
        }
        for (index, action) in BUILT_IN.iter().enumerate() {
            let label = action_name(self.language, &BoundAction::BuiltIn(*action));
            create(
                window,
                w!("BUTTON"),
                &label,
                BS_OWNERDRAW,
                ID_ACTION_BASE + index as i32,
            );
        }
        for id in [ID_LIST, ID_APPS, ID_OPEN] {
            create(
                window,
                w!("LISTBOX"),
                "",
                LBS_NOTIFY
                    | LBS_HASSTRINGS
                    | LBS_OWNERDRAWFIXED
                    | LBS_NOINTEGRALHEIGHT
                    | WS_VSCROLL.0,
                id,
            );
        }
        create(window, FIELD_CLASS, "", SS_LEFT, ID_FIELD);
        create(window, w!("STATIC"), "", SS_LEFT, ID_HEADING);
        create(window, w!("STATIC"), "", SS_LEFT, ID_PREVIEW);
        for id in all_ids() {
            set_font(control(window, id), self.fonts.body);
        }
        set_font(control(window, ID_HEADING), self.fonts.title);
        set_font(control(window, ID_PREVIEW), self.fonts.title);
        self.refresh_bindings();
        self.refresh_apps();
        self.show(View::List);
    }

    /// Shows the controls of `view`, sets its heading, and places the controls.
    fn show(&mut self, view: View) {
        self.view = view;
        for id in all_ids() {
            let visible = if belongs(view, id) { SW_SHOW } else { SW_HIDE };
            // SAFETY: the control belongs to this window; ShowWindow only changes its visibility.
            let _ = unsafe { ShowWindow(control(self.window, id), visible) };
        }
        let heading = match view {
            View::List => self.t(Text::Gestures),
            View::Editor if self.editing.target.is_some() => self.t(Text::EditGesture),
            View::Editor => self.t(Text::NewGesture),
            View::OpenPrograms => self.t(Text::OpenPrograms),
        };
        set_text(control(self.window, ID_HEADING), heading);
        self.layout();
        if view == View::Editor {
            self.refresh_editor();
        }
        self.update_buttons();
    }

    /// Places the controls of the current view, scaled to the DPI of the window.
    fn layout(&self) {
        let scale = |pixels: i32| pixels * self.dpi as i32 / 96;
        let mut client = RECT::default();
        // SAFETY: the window handle is valid and `client` is a valid out pointer.
        unsafe { GetClientRect(self.window, &mut client) }.ok();
        let (width, height) = (client.right, client.bottom);
        let margin = scale(24);
        let place = |id: i32, x: i32, y: i32, w: i32, h: i32| {
            // SAFETY: the control belongs to this window; MoveWindow only moves and sizes it.
            unsafe { MoveWindow(control(self.window, id), x, y, w, h, true) }.ok();
        };
        let full = width - 2 * margin;
        match self.view {
            View::List => {
                place(ID_HEADING, margin, margin, full, scale(36));
                place(ID_NOTE, margin, margin + scale(36), full, scale(22));
                let top = margin + scale(64);
                let list_height = (height - top - scale(220)).max(scale(120));
                place(ID_LIST, margin, top, full, list_height);
                let row = top + list_height + scale(12);
                place(ID_ADD, margin, row, scale(150), scale(34));
                place(ID_CHANGE, margin + scale(162), row, scale(150), scale(34));
                place(ID_DELETE, margin + scale(324), row, scale(150), scale(34));
                let apps_top = row + scale(52);
                place(ID_APPS_HEADING, margin, apps_top, full, scale(30));
                place(
                    ID_APPS,
                    margin,
                    apps_top + scale(34),
                    full - scale(170),
                    scale(70),
                );
                place(
                    ID_ADD_APP,
                    width - margin - scale(160),
                    apps_top + scale(34),
                    scale(160),
                    scale(34),
                );
            }
            View::Editor => {
                place(ID_HEADING, margin, margin, full, scale(36));
                let top = margin + scale(56);
                place(ID_FIELD, margin, top, scale(300), scale(210));
                let x = margin + scale(320);
                place(ID_PREVIEW_CAPTION, x, top, scale(220), scale(22));
                place(
                    ID_PREVIEW,
                    x,
                    top + scale(26),
                    width - x - margin,
                    scale(56),
                );
                for index in 0..4 {
                    let offset = index * scale(50);
                    place(
                        ID_ARROW_BASE + index,
                        x + offset,
                        top + scale(92),
                        scale(44),
                        scale(34),
                    );
                }
                place(ID_REMOVE_LAST, x, top + scale(136), scale(220), scale(34));
                let action_top = top + scale(230);
                place(ID_ACTION_HEADING, margin, action_top, full, scale(22));
                for index in 0..6 {
                    let column = index % 3;
                    let row = index / 3;
                    place(
                        ID_ACTION_BASE + index,
                        margin + column * scale(170),
                        action_top + scale(28) + row * scale(42),
                        scale(160),
                        scale(34),
                    );
                }
                let record_top = action_top + scale(120);
                place(ID_RECORD, margin, record_top, scale(220), scale(34));
                place(
                    ID_HINT,
                    margin + scale(232),
                    record_top,
                    full - scale(232),
                    scale(34),
                );
                place(ID_MESSAGE, margin, record_top + scale(44), full, scale(24));
                place(
                    ID_SAVE,
                    margin,
                    height - margin - scale(34),
                    scale(150),
                    scale(34),
                );
                place(
                    ID_CANCEL,
                    margin + scale(162),
                    height - margin - scale(34),
                    scale(150),
                    scale(34),
                );
            }
            View::OpenPrograms => {
                place(ID_HEADING, margin, margin, full, scale(36));
                let top = margin + scale(56);
                place(ID_OPEN, margin, top, full, height - top - scale(100));
                place(
                    ID_OPEN_ADD,
                    margin,
                    height - margin - scale(34),
                    scale(150),
                    scale(34),
                );
                place(
                    ID_BACK,
                    margin + scale(162),
                    height - margin - scale(34),
                    scale(150),
                    scale(34),
                );
            }
        }
    }

    /// Fills the list of bindings with the current gestures.
    fn refresh_bindings(&self) {
        let rows: Vec<String> = self
            .bindings
            .items()
            .iter()
            .map(|binding| {
                format!(
                    "{}    {}",
                    arrows(binding.gesture()),
                    action_name(self.language, binding.action())
                )
            })
            .collect();
        fill_list(control(self.window, ID_LIST), &rows);
        self.update_buttons();
    }

    /// Fills the list of apps.
    fn refresh_apps(&self) {
        fill_list(control(self.window, ID_APPS), &self.apps);
    }

    /// The index of the selected gesture, if any.
    fn selected(&self) -> Option<usize> {
        selection(control(self.window, ID_LIST))
    }

    /// Enables the change and delete buttons only when a gesture is selected.
    fn update_buttons(&self) {
        let enabled = self.selected().is_some();
        for id in [ID_CHANGE, ID_DELETE] {
            // SAFETY: the control belongs to this window; EnableWindow changes only its state.
            let _ = unsafe { EnableWindow(control(self.window, id), enabled) };
        }
    }

    /// Updates the preview, the hint, the message and the buttons of the editor.
    fn refresh_editor(&self) {
        let preview = self.editing.draft.gesture();
        let shown = if preview.is_empty() {
            "-".to_owned()
        } else {
            arrows(&preview)
        };
        set_text(control(self.window, ID_PREVIEW), &shown);
        let hint = if self.editing.recording {
            self.t(Text::RecordingHint).to_owned()
        } else if let Some(action) = &self.editing.action {
            format!("→ {}", action_name(self.language, action))
        } else {
            String::new()
        };
        set_text(control(self.window, ID_HINT), &hint);
        set_text(
            control(self.window, ID_MESSAGE),
            self.editing.message.as_deref().unwrap_or(""),
        );
        for id in (ID_ACTION_BASE..ID_ACTION_BASE + 6)
            .chain(ID_ARROW_BASE..ID_ARROW_BASE + 4)
            .chain([ID_FIELD, ID_MESSAGE])
        {
            // SAFETY: the control belongs to this window; InvalidateRect only queues a repaint.
            let _ = unsafe { InvalidateRect(Some(control(self.window, id)), None, true) };
        }
    }

    /// Stores the gesture of the editor. The error is the message for the user.
    fn try_save(&mut self) -> Result<(), String> {
        let Some(action) = self.editing.action.clone() else {
            return Err(self.t(Text::ChooseAction).to_owned());
        };
        let gesture: Gesture = self.editing.draft.gesture();
        let result = match self.editing.target {
            Some(index) => self.bindings.change(index, gesture, action),
            None => self.bindings.add(gesture, action),
        };
        result.map_err(|error| bind_message(self.language, &error))
    }

    /// Opens the editor for a new gesture, or for the binding at `target`.
    fn open_editor(&mut self, target: Option<usize>) {
        let binding = target.and_then(|index| self.bindings.items().get(index).map(|b| (index, b)));
        self.editing = Editing::new(binding);
        self.show(View::Editor);
    }

    /// Asks before a gesture is deleted, as the Yes/No dialog of Windows.
    fn confirm_delete(&mut self) {
        let Some(index) = self.selected() else {
            return;
        };
        let question = wide(self.t(Text::ConfirmDeleteQuestion));
        let title = wide(self.t(Text::ConfirmDeleteTitle));
        // SAFETY: both strings are NUL-terminated and live for the call.
        let answer = unsafe {
            MessageBoxW(
                Some(self.window),
                PCWSTR(question.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_YESNO | MB_ICONQUESTION,
            )
        };
        if answer == IDYES {
            self.bindings.delete(index);
            self.refresh_bindings();
        }
    }

    /// Handles a click on a button, or a change of the selection in a list.
    fn on_click(&mut self, id: i32) {
        match id {
            ID_ADD => self.open_editor(None),
            ID_CHANGE => {
                if let Some(index) = self.selected() {
                    self.open_editor(Some(index));
                }
            }
            ID_DELETE => self.confirm_delete(),
            ID_ADD_APP => {
                self.open_programs = system::open_programs();
                fill_list(control(self.window, ID_OPEN), &self.open_programs);
                self.show(View::OpenPrograms);
            }
            ID_OPEN_ADD => {
                let chosen = selection(control(self.window, ID_OPEN))
                    .and_then(|index| self.open_programs.get(index).cloned());
                if let Some(name) = chosen {
                    if !self.apps.contains(&name) {
                        self.apps.push(name);
                    }
                    self.refresh_apps();
                    self.show(View::List);
                }
            }
            ID_BACK | ID_CANCEL => self.show(View::List),
            ID_SAVE => match self.try_save() {
                Ok(()) => {
                    self.refresh_bindings();
                    self.show(View::List);
                }
                Err(message) => {
                    self.editing.message = Some(message);
                    self.refresh_editor();
                }
            },
            ID_RECORD => {
                self.editing.recording = !self.editing.recording;
                self.editing.message = None;
                if self.editing.recording {
                    // SAFETY: the window is ours; keys go to the focused window, so this makes the
                    // main window receive the next key press.
                    unsafe { SetFocus(Some(self.window)) }.ok();
                }
                self.refresh_editor();
            }
            ID_REMOVE_LAST => {
                self.editing.draft.remove_last();
                self.refresh_editor();
            }
            id if (ID_ARROW_BASE..ID_ARROW_BASE + 4).contains(&id) => {
                self.editing
                    .draft
                    .push(ARROWS[(id - ID_ARROW_BASE) as usize]);
                self.refresh_editor();
            }
            id if (ID_ACTION_BASE..ID_ACTION_BASE + 6).contains(&id) => {
                let action = BUILT_IN[(id - ID_ACTION_BASE) as usize];
                self.editing.action = Some(BoundAction::BuiltIn(action));
                self.editing.recording = false;
                self.editing.message = None;
                self.refresh_editor();
            }
            _ => {}
        }
    }

    /// Takes a key pressed while recording. Escape cancels; modifier keys alone are ignored.
    fn on_key(&mut self, key: u16) {
        const MODIFIERS: [u16; 5] = [0x10, 0x11, 0x12, 0x5B, 0x5C];
        if MODIFIERS.contains(&key) {
            return;
        }
        if key == VK_ESCAPE {
            self.editing.recording = false;
        } else {
            let modifiers = ShortcutModifiers {
                control: key_down(0x11),
                option: key_down(0x12),
                shift: key_down(0x10),
                command: false,
            };
            match shortcut::record(shortcut_key(key), modifiers) {
                Ok(action) => {
                    self.editing.action = Some(action);
                    self.editing.recording = false;
                }
                Err(error) => {
                    self.editing.message = Some(shortcut_message(self.language, error).to_owned());
                    self.refresh_editor();
                    return;
                }
            }
        }
        self.editing.message = None;
        self.refresh_editor();
    }

    /// Applies the Windows theme when it has changed.
    fn refresh_theme(&mut self) {
        let dark = prefers_dark();
        if dark == self.dark {
            return;
        }
        self.dark = dark;
        self.theme = Theme::new(dark);
        set_dark_title_bar(self.window, dark);
        // SAFETY: the window is ours; InvalidateRect only queues a repaint of all of it.
        let _ = unsafe { InvalidateRect(Some(self.window), None, true) };
    }

    /// Uses the fonts of a new DPI and places the controls again.
    fn set_dpi(&mut self, dpi: u32) {
        self.dpi = dpi;
        self.fonts = Fonts::new(dpi);
        for id in all_ids() {
            set_font(control(self.window, id), self.fonts.body);
        }
        set_font(control(self.window, ID_HEADING), self.fonts.title);
        set_font(control(self.window, ID_PREVIEW), self.fonts.title);
        self.layout();
    }
}

/// Whether the Windows theme is dark. The Windows Runtime tells the background color of the
/// system UI, which is dark in dark mode. Any failure gives light.
fn prefers_dark() -> bool {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let Ok(settings) = UISettings::new() else {
        return false;
    };
    let Ok(color) = settings.GetColorValue(UIColorType::Background) else {
        return false;
    };
    u32::from(color.R) + u32::from(color.G) + u32::from(color.B) < 3 * 128
}

/// Asks the window to draw its title bar in the dark or the light style.
fn set_dark_title_bar(window: HWND, dark: bool) {
    let value = windows::core::BOOL::from(dark);
    // SAFETY: the value is a BOOL of the size given, which is what the attribute expects.
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            std::ptr::from_ref(&value).cast::<c_void>(),
            std::mem::size_of::<windows::core::BOOL>() as u32,
        )
    }
    .ok();
}

/// Creates a child of the main window. The control gets `id` as its menu ID.
fn create(window: HWND, class: PCWSTR, label: &str, style: u32, id: i32) -> HWND {
    let label = wide(label);
    // SAFETY: the class names are registered or built into the system, the label is
    // NUL-terminated, and the parent is the main window.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR(label.as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
            0,
            0,
            0,
            0,
            Some(window),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                id as usize as *mut c_void,
            )),
            Some(instance()),
            None,
        )
    }
    .unwrap_or_default()
}

fn set_text(window: HWND, label: &str) {
    let label = wide(label);
    // SAFETY: the window is one of ours and the label is NUL-terminated for the call.
    unsafe { SetWindowTextW(window, PCWSTR(label.as_ptr())) }.ok();
}

fn set_font(window: HWND, font: windows::Win32::Graphics::Gdi::HFONT) {
    // SAFETY: the window is one of ours and the font lives as long as the state.
    unsafe {
        SendMessageW(
            window,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        )
    };
}

/// Replaces the rows of a list box.
fn fill_list(list: HWND, rows: &[String]) {
    // SAFETY: the list box is ours; each row is a NUL-terminated copy that lives for its call.
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in rows {
        let row = wide(row);
        // SAFETY: as above; LB_ADDSTRING copies the text.
        unsafe {
            SendMessageW(
                list,
                LB_ADDSTRING,
                None,
                Some(LPARAM(row.as_ptr() as isize)),
            )
        };
    }
}

/// The selected row of a list box, if any.
fn selection(list: HWND) -> Option<usize> {
    // SAFETY: the list box is ours; the result is -1 when nothing is selected.
    let index = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    usize::try_from(index).ok()
}

/// Whether a key is held down.
fn key_down(key: i32) -> bool {
    // SAFETY: GetKeyState has no preconditions; the high bit tells whether the key is down.
    let state = unsafe { GetKeyState(key) };
    state < 0
}

/// The shortcut key of a virtual key code, or `None` for keys that a shortcut cannot use.
fn shortcut_key(key: u16) -> Option<ShortcutKey> {
    let special = match key {
        0x25 => Some(SpecialKey::LeftArrow),
        0x26 => Some(SpecialKey::UpArrow),
        0x27 => Some(SpecialKey::RightArrow),
        0x28 => Some(SpecialKey::DownArrow),
        0x09 => Some(SpecialKey::Tab),
        0x20 => Some(SpecialKey::Space),
        0x21 => Some(SpecialKey::PageUp),
        0x22 => Some(SpecialKey::PageDown),
        0x23 => Some(SpecialKey::End),
        0x24 => Some(SpecialKey::Home),
        0x08 => Some(SpecialKey::Backspace),
        _ => None,
    };
    if let Some(special) = special {
        return Some(ShortcutKey::Special(special));
    }
    let character = match key {
        // Letters and digits are their own virtual key codes.
        0x41..=0x5A => char::from(b'a' + (key - 0x41) as u8),
        0x30..=0x39 => char::from(b'0' + (key - 0x30) as u8),
        0xBA => ';',
        0xBB => '=',
        0xBC => ',',
        0xBD => '-',
        0xBE => '.',
        0xBF => '/',
        0xC0 => '`',
        0xDB => '[',
        0xDC => '\\',
        0xDD => ']',
        0xDE => '\'',
        _ => return None,
    };
    Some(ShortcutKey::Character(character))
}

/// Points the window at the state and builds it.
unsafe extern "system" fn main_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCCREATE => {
            // SAFETY: for WM_NCCREATE the parameter points at the CREATESTRUCTW of the call.
            let create = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            // SAFETY: the pointer passed to CreateWindowExW is the state that `run` leaked.
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize) };
            // SAFETY: default processing for a message that is not handled here.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_CREATE => {
            if let Some(state) = state_of(window) {
                state.window = window;
                state.dpi = window_dpi(window, state.dpi);
                set_dark_title_bar(window, state.dark);
                state.build();
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if let Some(state) = state_of(window) {
                state.layout();
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            // SAFETY: for WM_DPICHANGED the parameter points at the RECT that the system suggests.
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            // SAFETY: the window is ours; it moves to the rectangle that the system suggests.
            unsafe {
                SetWindowPos(
                    window,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .ok();
            if let Some(state) = state_of(window) {
                state.set_dpi((wparam.0 & 0xFFFF) as u32);
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if let Some(state) = state_of(window) {
                state.refresh_theme();
            }
            // SAFETY: default processing for the settings message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_ERASEBKGND => {
            if let Some(state) = state_of(window) {
                let mut client = RECT::default();
                // SAFETY: the window and the out pointer are valid.
                unsafe { GetClientRect(window, &mut client) }.ok();
                // SAFETY: the device context is the one that the system passed in wparam.
                let _ = unsafe {
                    FillRect(
                        HDC(wparam.0 as *mut c_void),
                        &client,
                        state.theme.background,
                    )
                };
            }
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC => {
            let Some(state) = state_of(window) else {
                return LRESULT(0);
            };
            let label = HWND(lparam.0 as *mut c_void);
            let hdc = HDC(wparam.0 as *mut c_void);
            // SAFETY: the device context is the one that the system gave for the label.
            let color = if unsafe { GetDlgCtrlID(label) } == ID_MESSAGE
                && state.editing.message.is_some()
            {
                state.theme.error
            } else {
                state.theme.text
            };
            // SAFETY: as above.
            unsafe { SetTextColor(hdc, color) };
            // SAFETY: as above; a transparent background shows the theme's brush.
            unsafe { SetBkMode(hdc, TRANSPARENT) };
            LRESULT(state.theme.background.0 as isize)
        }
        // The area below the last row of a list box, which would be white in dark mode.
        WM_CTLCOLORLISTBOX => match state_of(window) {
            Some(state) => LRESULT(state.theme.control.0 as isize),
            None => LRESULT(0),
        },
        WM_MEASUREITEM => {
            // SAFETY: for WM_MEASUREITEM the parameter points at the struct of the call.
            let measure = unsafe { &mut *(lparam.0 as *mut MEASUREITEMSTRUCT) };
            if let Some(state) = state_of(window)
                && measure.CtlType == ODT_LISTBOX
            {
                measure.itemHeight = (28 * state.dpi / 96).max(1);
            }
            LRESULT(1)
        }
        WM_DRAWITEM => {
            // SAFETY: for WM_DRAWITEM the parameter points at the struct of the call.
            let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            if let Some(state) = state_of(window) {
                if item.CtlType == ODT_BUTTON {
                    let checked = match item.CtlID as i32 {
                        id if (ID_ACTION_BASE..ID_ACTION_BASE + 6).contains(&id) => {
                            state.editing.action.as_ref()
                                == Some(&BoundAction::BuiltIn(
                                    BUILT_IN[(id - ID_ACTION_BASE) as usize],
                                ))
                        }
                        _ => false,
                    };
                    draw_button(item, &state.theme, &state.fonts, checked);
                } else if item.CtlType == ODT_LISTBOX {
                    draw_row(item, &state.theme, &state.fonts);
                }
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if let Some(state) = state_of(window) {
                if code == BN_CLICKED {
                    state.on_click(id);
                } else if code == LBN_SELCHANGE {
                    state.update_buttons();
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Some(state) = state_of(window)
                && state.view == View::Editor
                && state.editing.recording
            {
                state.on_key(wparam.0 as u16);
                return LRESULT(0);
            }
            // SAFETY: default processing for keys that the recording does not take.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_CLOSE => {
            // SAFETY: the window is ours and is destroyed once.
            unsafe { DestroyWindow(window) }.ok();
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: posts the quit message that ends the loop in `run`.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: the state pointer is taken back here, the last message of the window, so
            // it is freed exactly once.
            let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut State;
            // SAFETY: the window no longer refers to the state after this.
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) };
            if !pointer.is_null() {
                // SAFETY: the pointer came from `Box::into_raw` in `run`, and is freed here only.
                drop(unsafe { Box::from_raw(pointer) });
            }
            // SAFETY: default processing for the last message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        _ => {
            // SAFETY: default processing for messages that are not handled here.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// The DPI of a window that exists, or the given value before it is known.
fn window_dpi(window: HWND, fallback: u32) -> u32 {
    // SAFETY: GetDpiForWindow only reads the window's DPI and returns 0 for an invalid handle.
    match unsafe { GetDpiForWindow(window) } {
        0 => fallback,
        dpi => dpi,
    }
}

/// Draws the drawing field and handles the mouse that draws on it.
unsafe extern "system" fn field_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let point = || {
        let x = (lparam.0 & 0xFFFF) as i16 as f64;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f64;
        (x, y)
    };
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: the window is ours; BeginPaint and EndPaint bracket the painting.
            let hdc = unsafe { BeginPaint(window, &mut paint) };
            if let Some(state) = parent_state(window) {
                let mut client = RECT::default();
                // SAFETY: the window and the out pointer are valid.
                unsafe { GetClientRect(window, &mut client).ok() };
                draw_field(
                    hdc,
                    &client,
                    &state.theme,
                    &state.fonts,
                    &state.editing.stroke,
                    state.t(Text::DrawHere),
                    state.dpi,
                );
            }
            // SAFETY: closes the painting that BeginPaint opened.
            let _ = unsafe { EndPaint(window, &paint) };
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_LBUTTONDOWN => {
            // SAFETY: the window is ours; the capture keeps the mouse moves until the release.
            unsafe { SetCapture(window) };
            if let Some(state) = parent_state(window) {
                state.editing.stroke.clear();
                state.editing.stroke.push(point());
                invalidate(window);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if wparam.0 & MK_LBUTTON != 0
                && let Some(state) = parent_state(window)
            {
                state.editing.stroke.push(point());
                invalidate(window);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            // SAFETY: releases the capture that WM_LBUTTONDOWN took.
            unsafe { ReleaseCapture() }.ok();
            if let Some(state) = parent_state(window) {
                let stroke = state.editing.stroke.clone();
                state.editing.draft.draw(&stroke);
                state.refresh_editor();
            }
            invalidate(window);
            LRESULT(0)
        }
        _ => {
            // SAFETY: default processing for messages that are not handled here.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// Queues a repaint of the window.
fn invalidate(window: HWND) {
    // SAFETY: the window is valid; InvalidateRect only queues a paint message.
    let _ = unsafe { InvalidateRect(Some(window), None, true) };
}
