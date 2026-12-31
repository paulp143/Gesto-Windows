//! The section about updates on the page for general settings.

use eframe::egui::{Button, Ui};
use gesto_core::SettingsChange;

use crate::app::Shared;
use crate::request::Request;
use crate::update_status::UpdateStatus;
use crate::widgets::{note, row, section as titled, separator, switch};
use crate::{glyph, texts};

/// Draws the section.
pub fn section(ui: &mut Ui, shared: &mut Shared<'_>) {
    let Shared {
        language,
        palette,
        view,
        update,
        ..
    } = *shared;
    let requests = &mut *shared.requests;
    let is_on = view.checks_for_updates;
    titled(ui, palette, glyph::UPDATE, texts::updates(language), |ui| {
        let title = texts::check_for_updates(language);
        let hint = texts::check_for_updates_hint(language);
        if row(ui, palette, title, Some(hint), |ui| {
            switch(ui, palette, is_on, title)
        }) {
            requests.push(Request::Change(SettingsChange::ChecksForUpdates(!is_on)));
        }
        separator(ui, palette);

        let title = texts::check_now(language);
        let status = texts::update_status(language, *update);
        if row(ui, palette, title, status.as_deref(), |ui| {
            ui.add_enabled(is_on && !update.is_busy(), Button::new(title))
                .clicked()
        }) {
            requests.push(Request::CheckForUpdate);
        }
        if let UpdateStatus::Available(version) = *update {
            note(ui, palette, &version.page());
        }
    });
}
