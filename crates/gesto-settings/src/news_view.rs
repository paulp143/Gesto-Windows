//! What is new after an update. The texts are part of the program, so no network is needed.

use eframe::egui::{Context, RichText, ScrollArea};
use gesto::tray_menu::Language;
use gesto_core::{NotesGroupKind, NotesLanguage, NotesSection, ReleaseNotes, ReleaseVersion};

use crate::style::{Palette, semibold};
use crate::texts;
use crate::widgets::{dialog, main_button, trailing};

const GERMAN: &str = include_str!("../../../ReleaseNotes.md");
const ENGLISH: &str = include_str!("../../../ReleaseNotes.en.md");

const WIDTH: f32 = 480.0;
const HEIGHT: f32 = 340.0;

/// The open dialog.
pub struct NewsView {
    /// The newest version comes first.
    sections: Vec<NotesSection>,
}

impl NewsView {
    /// The notes after `seen` up to `running`. `None` if there are none.
    pub fn new(seen: ReleaseVersion, running: ReleaseVersion, language: Language) -> Option<Self> {
        let (text, language) = match language {
            Language::German => (GERMAN, NotesLanguage::German),
            Language::English => (ENGLISH, NotesLanguage::English),
        };
        // A test makes sure that both files are valid.
        let notes = ReleaseNotes::parse(text, language).ok()?;
        let sections = notes.between(seen, running).to_vec();
        (!sections.is_empty()).then_some(Self { sections })
    }

    /// Draws the dialog. `false` once the user closed it.
    pub fn show(&self, ctx: &Context, palette: &Palette, language: Language) -> bool {
        let shown = dialog(ctx, palette, "news", WIDTH, |ui| {
            ui.label(semibold(texts::news(language), 18.0).color(palette.text));
            ui.add_space(6.0);
            ScrollArea::vertical().max_height(HEIGHT).show(ui, |ui| {
                for section in &self.sections {
                    let version = format!("Gesto {}", section.version);
                    ui.label(semibold(version, 15.0).color(palette.highlight));
                    for group in &section.groups {
                        let title = match group.kind {
                            NotesGroupKind::New => texts::notes_new(language),
                            NotesGroupKind::Improved => texts::notes_improved(language),
                            NotesGroupKind::Fixed => texts::notes_fixed(language),
                        };
                        ui.label(semibold(title, 13.5).color(palette.text));
                        for item in &group.items {
                            let text = RichText::new(format!("• {item}")).size(13.5);
                            ui.label(text.color(palette.text));
                        }
                        ui.add_space(4.0);
                    }
                    ui.add_space(8.0);
                }
            });
            ui.add_space(10.0);
            trailing(ui, |ui| {
                main_button(ui, palette, true, texts::close(language)).clicked()
            })
        });
        !(shown.inner || shown.dismissed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_files_have_notes_after_an_update() {
        for language in [Language::German, Language::English] {
            let news = NewsView::new(
                ReleaseVersion::new(0, 0, 0),
                ReleaseVersion::new(0, 1, 0),
                language,
            )
            .expect("0.1.0 has notes");

            assert_eq!(news.sections.len(), 1);
        }
    }

    #[test]
    fn without_an_update_there_is_nothing_to_show() {
        let version = ReleaseVersion::new(0, 1, 0);

        assert!(NewsView::new(version, version, Language::English).is_none());
    }
}
