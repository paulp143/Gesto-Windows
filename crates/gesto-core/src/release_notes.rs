//! Reads the release notes. The format is that of Gesto: a title, a section for each version with
//! the newest first, groups in a fixed order, and plain items.

use crate::ReleaseVersion;

/// The language of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesLanguage {
    /// `ReleaseNotes.md`.
    German,
    /// `ReleaseNotes.en.md`.
    English,
}

/// What a group is about, in the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotesGroupKind {
    /// New features.
    New,
    /// Better than before.
    Improved,
    /// Mistakes that are gone.
    Fixed,
}

impl NotesGroupKind {
    fn from_heading(heading: &str, language: NotesLanguage) -> Option<Self> {
        let [new, improved, fixed] = match language {
            NotesLanguage::German => ["Neu", "Verbessert", "Behoben"],
            NotesLanguage::English => ["New", "Improved", "Fixed"],
        };
        if heading == new {
            Some(Self::New)
        } else if heading == improved {
            Some(Self::Improved)
        } else if heading == fixed {
            Some(Self::Fixed)
        } else {
            None
        }
    }
}

/// The items below one heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotesGroup {
    /// What they are about.
    pub kind: NotesGroupKind,
    /// The texts, at least one.
    pub items: Vec<String>,
}

/// The notes of one version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotesSection {
    /// The version.
    pub version: ReleaseVersion,
    /// Its groups, at least one.
    pub groups: Vec<NotesGroup>,
}

/// The notes of all versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseNotes {
    /// The newest version comes first.
    pub sections: Vec<NotesSection>,
}

impl ReleaseNotes {
    /// Reads a file. The error names the line.
    pub fn parse(text: &str, language: NotesLanguage) -> Result<Self, String> {
        let mut lines = (1_usize..)
            .zip(text.lines().map(str::trim_end))
            .filter(|(_, line)| !line.is_empty());
        if !lines.next().is_some_and(|(_, line)| line.starts_with("# ")) {
            return Err("the title is missing".to_owned());
        }
        let mut sections = Vec::new();
        for (number, line) in lines {
            add_line(&mut sections, line, language)
                .map_err(|error| format!("line {number}: {error}"))?;
        }
        let is_empty = |section: &NotesSection| {
            section.groups.is_empty() || section.groups.iter().any(|group| group.items.is_empty())
        };
        if sections.iter().any(is_empty) {
            return Err("a section or a group is empty".to_owned());
        }
        Ok(Self { sections })
    }

    /// The sections after `seen` up to `running`, the newest first.
    pub fn between(&self, seen: ReleaseVersion, running: ReleaseVersion) -> &[NotesSection] {
        let start = self
            .sections
            .partition_point(|section| section.version > running);
        let end = self
            .sections
            .partition_point(|section| section.version > seen);
        // After a downgrade the end lies before the start.
        self.sections.get(start..end).unwrap_or_default()
    }
}

fn add_line(
    sections: &mut Vec<NotesSection>,
    line: &str,
    language: NotesLanguage,
) -> Result<(), String> {
    if let Some(name) = line.strip_prefix("### ") {
        let section = sections.last_mut().ok_or("a group before any version")?;
        let kind = NotesGroupKind::from_heading(name, language)
            .ok_or_else(|| format!("unknown group {name}"))?;
        if section.groups.last().is_some_and(|last| last.kind >= kind) {
            return Err(format!("group {name} is repeated or out of order"));
        }
        section.groups.push(NotesGroup {
            kind,
            items: Vec::new(),
        });
    } else if let Some(heading) = line.strip_prefix("## ") {
        let version =
            ReleaseVersion::parse(heading).ok_or_else(|| format!("{heading} is not X.Y.Z"))?;
        if sections
            .last()
            .is_some_and(|above| above.version <= version)
        {
            return Err(format!("{heading} is not lower than the version above it"));
        }
        sections.push(NotesSection {
            version,
            groups: Vec::new(),
        });
    } else if let Some(item) = line.strip_prefix("- ") {
        // Gesto shows the text as it is, but GitHub hides `<text>` and turns `*text*` into italics.
        if ["*", "__", "`", "](", "<"]
            .iter()
            .any(|markup| item.contains(markup))
        {
            return Err("markup is not allowed".to_owned());
        }
        let section = sections.last_mut().ok_or("an item before any version")?;
        let group = section.groups.last_mut().ok_or("an item outside a group")?;
        group.items.push(item.to_owned());
    } else {
        return Err("unexpected line".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTES: &str = "# Title\n\n## 0.3.0\n\n### New\n- Three\n\n## 0.2.0\n\n### New\n- Two\n- More\n\n### Fixed\n- Bug\n\n## 0.1.0\n\n### New\n- One\n";

    fn notes() -> ReleaseNotes {
        ReleaseNotes::parse(NOTES, NotesLanguage::English).expect("the notes are valid")
    }

    fn between(seen: [u32; 3], running: [u32; 3]) -> Vec<String> {
        let version = |[major, minor, patch]: [u32; 3]| ReleaseVersion::new(major, minor, patch);
        notes()
            .between(version(seen), version(running))
            .iter()
            .map(|section| section.version.to_string())
            .collect()
    }

    #[test]
    fn the_texts_are_kept() {
        let notes = notes();

        assert_eq!(
            notes.sections.get(1),
            Some(&NotesSection {
                version: ReleaseVersion::new(0, 2, 0),
                groups: vec![
                    NotesGroup {
                        kind: NotesGroupKind::New,
                        items: vec!["Two".to_owned(), "More".to_owned()],
                    },
                    NotesGroup {
                        kind: NotesGroupKind::Fixed,
                        items: vec!["Bug".to_owned()],
                    },
                ],
            })
        );
    }

    #[test]
    fn all_versions_after_the_seen_one_are_new() {
        assert_eq!(between([0, 1, 0], [0, 3, 0]), ["0.3.0", "0.2.0"]);
        assert_eq!(between([0, 2, 0], [0, 3, 0]), ["0.3.0"]);
        // A version without a section of its own.
        assert_eq!(between([0, 1, 5], [0, 2, 7]), ["0.2.0"]);
    }

    #[test]
    fn nothing_is_new_without_an_update() {
        assert!(between([0, 3, 0], [0, 3, 0]).is_empty());
        assert!(between([0, 3, 0], [0, 1, 0]).is_empty());
    }

    #[test]
    fn the_headings_belong_to_the_language() {
        assert!(ReleaseNotes::parse(NOTES, NotesLanguage::German).is_err());
    }
}
