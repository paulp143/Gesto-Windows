//! The list of websites on which gestures are off, a part of the page for blocked apps.

use eframe::egui::{Button, Key, RichText, TextEdit, Ui};
use gesto_core::SettingsChange;

use crate::app::Shared;
use crate::request::Request;
use crate::widgets::{icon_button, note, row, section, separator};
use crate::{glyph, texts};

/// Blocked websites.
#[derive(Debug, Default)]
pub struct SitesSection {
    /// What the user has entered.
    address: String,
    /// The entry was sent, and the next outcome belongs to it.
    is_waiting: bool,
    /// Why the last entry was refused.
    problem: Option<String>,
}

impl SitesSection {
    /// Draws the card.
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        self.take_outcome(shared);
        let language = shared.language;
        let palette = shared.palette;
        let sites = &shared.view.blocked_sites;
        let requests = &mut *shared.requests;
        section(ui, palette, glyph::WEBSITES, texts::sites(language), |ui| {
            note(ui, palette, texts::sites_hint(language));
            separator(ui, palette);
            if sites.is_empty() {
                note(ui, palette, texts::no_sites(language));
                separator(ui, palette);
            }
            for host in sites {
                row(ui, palette, host, None, |ui| {
                    let label = texts::remove_site(language);
                    if icon_button(ui, palette, glyph::DELETE, label).clicked() {
                        requests.push(Request::Change(SettingsChange::UnblockSite {
                            host: host.clone(),
                        }));
                    }
                });
                separator(ui, palette);
            }
            ui.horizontal(|ui| {
                let field = ui.add(
                    TextEdit::singleline(&mut self.address)
                        .id_salt("blocked website")
                        .hint_text(texts::site_example(language))
                        .desired_width(320.0),
                );
                if field.changed() {
                    self.problem = None;
                }
                let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let clicked = ui.add(Button::new(texts::add_site(language))).clicked();
                if entered || clicked {
                    self.is_waiting = true;
                    requests.push(Request::Change(SettingsChange::BlockSite {
                        address: self.address.clone(),
                    }));
                }
            });
            if let Some(problem) = &self.problem {
                ui.label(RichText::new(problem).size(12.5).color(palette.error));
            }
        });
    }

    /// Clears the field after a success, and keeps the entry with the reason after a failure.
    fn take_outcome(&mut self, shared: &mut Shared<'_>) {
        if !self.is_waiting {
            return;
        }
        let Some(outcome) = shared.outcome.take() else {
            return;
        };
        self.is_waiting = false;
        match outcome {
            Ok(()) => *self = Self::default(),
            Err(text) => self.problem = Some(text),
        }
    }
}
