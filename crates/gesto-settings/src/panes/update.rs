//! The section about updates, on the page "General", and the question before an installation.

use eframe::egui::{Button, Context, ProgressBar, Ui};
use gesto_core::SettingsChange;

use crate::app::Shared;
use crate::request::Request;
use crate::style::semibold;
use crate::update_status::UpdateStatus;
use crate::widgets::{
    dialog, main_button, note, row, section as card_section, separator, switch, trailing,
};
use crate::{glyph, texts};

/// Width of the bar that shows the progress, next to the button that cancels.
const BAR_WIDTH: f32 = 140.0;

/// Draws the switch and where an update stands.
pub fn section(ui: &mut Ui, shared: &mut Shared<'_>) {
    let language = shared.language;
    let palette = shared.palette;
    let is_on = shared.view.checks_for_updates;
    let status = *shared.update;
    let is_installed = shared.is_installed;
    let requests = &mut *shared.requests;
    card_section(ui, palette, glyph::UPDATE, texts::update(language), |ui| {
        let title = texts::update_check(language);
        let hint = texts::update_check_hint(language);
        if row(ui, palette, title, Some(hint), |ui| {
            switch(ui, palette, is_on, title)
        }) {
            requests.push(Request::Change(SettingsChange::ChecksForUpdates(!is_on)));
        }
        separator(ui, palette);

        let title = texts::update_state(language, status);
        let wanted = row(ui, palette, &title, None, |ui| {
            controls(ui, language, palette, status, is_on, is_installed)
        });
        requests.extend(wanted);
        if matches!(status, UpdateStatus::Available(_)) && !is_installed {
            note(ui, palette, texts::update_not_installed(language));
        }
    });
}

/// The buttons for `status`. The first one stands at the right.
fn controls(
    ui: &mut Ui,
    language: gesto::tray_menu::Language,
    palette: &crate::style::Palette,
    status: UpdateStatus,
    is_on: bool,
    is_installed: bool,
) -> Option<Request> {
    let page = texts::update_page(language);
    match status {
        UpdateStatus::Available(version) => {
            let install = is_installed
                && main_button(ui, palette, is_on, texts::update_install(language)).clicked();
            let open = ui.button(page).clicked();
            let check = ui
                .add_enabled(
                    is_on && !status.is_busy(),
                    Button::new(texts::update_check_now(language)),
                )
                .clicked();
            if install {
                Some(Request::InstallUpdate(version))
            } else if check {
                Some(Request::CheckForUpdate)
            } else {
                open.then_some(Request::OpenReleasePage(Some(version)))
            }
        }
        UpdateStatus::Downloading(_, percent) => {
            let cancel = ui.button(texts::update_cancel(language)).clicked();
            ui.add(
                ProgressBar::new(f32::from(percent) / 100.0)
                    .desired_width(BAR_WIDTH)
                    .show_percentage(),
            );
            cancel.then_some(Request::CancelUpdate)
        }
        UpdateStatus::Verifying(_) => ui
            .button(texts::update_cancel(language))
            .clicked()
            .then_some(Request::CancelUpdate),
        // The question has its own buttons, and a started setup cannot be stopped from here.
        UpdateStatus::Confirm(_) | UpdateStatus::Installing => None,
        UpdateStatus::Idle
        | UpdateStatus::Checking
        | UpdateStatus::UpToDate
        | UpdateStatus::Failed(_) => {
            let label = texts::update_check_now(language);
            let check = ui
                .add_enabled(is_on && !status.is_busy(), Button::new(label))
                .clicked();
            let open = matches!(status, UpdateStatus::Failed(_))
                && status.offers_page()
                && ui.button(page).clicked();
            if check {
                Some(Request::CheckForUpdate)
            } else {
                open.then_some(Request::OpenReleasePage(None))
            }
        }
    }
}

/// Asks before Gesto is closed. Drawn on every page, because the user may have gone on.
pub fn question(ctx: &Context, shared: &mut Shared<'_>) {
    if !matches!(shared.update, UpdateStatus::Confirm(_)) {
        return;
    }
    let language = shared.language;
    let palette = shared.palette;
    let asked = dialog(ctx, palette, "update", 380.0, |ui| {
        let title = texts::update_restart_title(language);
        ui.label(semibold(title, 15.0).color(palette.text));
        note(ui, palette, texts::update_restart_text(language));
        ui.add_space(10.0);
        trailing(ui, |ui| {
            let agreed = main_button(ui, palette, true, texts::update_restart(language)).clicked();
            let declined = ui.button(texts::update_cancel(language)).clicked();
            (agreed, declined)
        })
    });
    let (agreed, declined) = asked.inner;
    if agreed {
        shared.requests.push(Request::ConfirmUpdate);
    } else if declined || asked.dismissed {
        shared.requests.push(Request::CancelUpdate);
    }
}
