//! The page for the apps and websites in which gestures are off.

use eframe::egui::{Button, ScrollArea, Ui};
use gesto_core::SettingsChange;

use crate::app::Shared;
use crate::panes::sites::SitesSection;
use crate::program_picker::{Picked, ProgramPicker};
use crate::request::Request;
use crate::texts::AppQuestion;
use crate::widgets::{confirm, icon_button, note, row, section, separator, switch};
use crate::{glyph, texts};

/// Blocked apps.
#[derive(Debug, Default)]
pub struct BlockedPane {
    picker: Option<ProgramPicker>,
    /// The app that the user is asked about.
    removing: Option<String>,
    sites: SitesSection,
}

impl BlockedPane {
    /// Creates the page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the page.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.list(ui, shared);
                self.sites.show(ui, shared);
            });
        if let Some(picker) = &mut self.picker {
            match picker.show(ui.ctx(), shared) {
                Picked::Open => {}
                Picked::Closed => self.picker = None,
                Picked::Chosen(program) => {
                    self.picker = None;
                    shared
                        .requests
                        .push(Request::Change(SettingsChange::BlockApp {
                            app: program.app,
                            name: Some(program.name),
                        }));
                }
            }
        }
        self.question(ui, shared);
    }

    /// The user went to another page.
    pub fn leave(&mut self) {
        *self = Self::default();
    }

    fn list(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let palette = shared.palette;
        let apps = &shared.view.blocked_apps;
        let requests = &mut *shared.requests;
        section(
            ui,
            palette,
            glyph::BLOCKED,
            texts::tab_blocked(language),
            |ui| {
                note(ui, palette, texts::blocked_hint(language));
                separator(ui, palette);
                if apps.is_empty() {
                    note(ui, palette, texts::no_blocked(language));
                    separator(ui, palette);
                }
                for blocked in apps {
                    let name = texts::app_name(language, &blocked.app, blocked.name.as_deref());
                    let file = (name != blocked.app).then_some(blocked.app.as_str());
                    row(ui, palette, &name, file, |ui| {
                        if icon_button(ui, palette, glyph::DELETE, texts::remove_app(language))
                            .clicked()
                        {
                            self.removing = Some(blocked.app.clone());
                        }
                        if switch(ui, palette, !blocked.paused, &blocked.app) {
                            requests.push(Request::Change(SettingsChange::BlockedAppPaused {
                                app: blocked.app.clone(),
                                paused: !blocked.paused,
                            }));
                        }
                    });
                    separator(ui, palette);
                }
                if ui.add(Button::new(texts::add_app(language))).clicked() {
                    self.picker = Some(ProgramPicker::new());
                }
            },
        );
    }

    fn question(&mut self, ui: &Ui, shared: &mut Shared<'_>) {
        let language = shared.language;
        let Some(app) = self.removing.clone() else {
            return;
        };
        let name = shared
            .view
            .blocked_apps
            .iter()
            .find(|blocked| blocked.app == app)
            .and_then(|blocked| blocked.name.as_deref());
        let name = texts::app_name(language, &app, name);
        let answer = confirm(
            ui.ctx(),
            shared.palette,
            "unblock app",
            &texts::app_question(language, AppQuestion::Unblock, &name),
            texts::unblock_text(language),
            texts::remove(language),
            texts::cancel(language),
        );
        if answer.is_some() {
            self.removing = None;
        }
        if answer == Some(true) {
            let change = SettingsChange::UnblockApp { app };
            shared.requests.push(Request::Change(change));
        }
    }
}
