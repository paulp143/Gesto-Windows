//! Checks the release notes. Both files must hold the same versions, groups and numbers of items,
//! and the version of this workspace needs a section. The format is that of Gesto.

use std::fs;
use std::path::Path;

type Version = [u32; 3];

/// The headings of the groups in their order, in German and in English.
const GROUPS: [[&str; 2]; 3] = [
    ["Neu", "New"],
    ["Verbessert", "Improved"],
    ["Behoben", "Fixed"],
];
const GERMAN: usize = 0;
const ENGLISH: usize = 1;

/// One version with its groups: the index into [`GROUPS`] and the number of items.
#[derive(Debug, PartialEq, Eq)]
struct Section {
    version: Version,
    groups: Vec<(usize, usize)>,
}

fn check(german: &str, english: &str, version: &str) -> Result<(), String> {
    let wanted = parse_version(version).ok_or_else(|| format!("{version} is not X.Y.Z"))?;
    let german = sections(german, GERMAN).map_err(|error| format!("ReleaseNotes.md: {error}"))?;
    let english =
        sections(english, ENGLISH).map_err(|error| format!("ReleaseNotes.en.md: {error}"))?;
    for (notes, file) in [
        (&german, "ReleaseNotes.md"),
        (&english, "ReleaseNotes.en.md"),
    ] {
        if !notes.iter().any(|section| section.version == wanted) {
            return Err(format!("{file}: no section ## {version}"));
        }
    }
    if german != english {
        return Err("the files differ in versions, groups or numbers of items".to_owned());
    }
    Ok(())
}

fn sections(text: &str, language: usize) -> Result<Vec<Section>, String> {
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
    let is_empty = |section: &Section| {
        section.groups.is_empty() || section.groups.iter().any(|(_, items)| *items == 0)
    };
    if sections.iter().any(is_empty) {
        return Err("a section or a group is empty".to_owned());
    }
    Ok(sections)
}

fn add_line(sections: &mut Vec<Section>, line: &str, language: usize) -> Result<(), String> {
    if let Some(name) = line.strip_prefix("### ") {
        let section = sections.last_mut().ok_or("a group before any version")?;
        let group = GROUPS
            .iter()
            .position(|names| names[language] == name)
            .ok_or_else(|| format!("unknown group {name}"))?;
        if section
            .groups
            .last()
            .is_some_and(|(last, _)| *last >= group)
        {
            return Err(format!("group {name} is repeated or out of order"));
        }
        section.groups.push((group, 0));
    } else if let Some(heading) = line.strip_prefix("## ") {
        let version = parse_version(heading).ok_or_else(|| format!("{heading} is not X.Y.Z"))?;
        if sections
            .last()
            .is_some_and(|above| above.version <= version)
        {
            return Err(format!("{heading} is not lower than the version above it"));
        }
        sections.push(Section {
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
        let (_, items) = section.groups.last_mut().ok_or("an item outside a group")?;
        *items += 1;
    } else {
        return Err("unexpected line".to_owned());
    }
    Ok(())
}

fn parse_version(text: &str) -> Option<Version> {
    let mut version = [0; 3];
    let mut parts = text.split('.');
    for number in &mut version {
        let part = parts.next()?;
        *number = part.parse().ok()?;
        // Neither a sign nor a leading zero.
        if number.to_string() != part {
            return None;
        }
    }
    parts.next().is_none().then_some(version)
}

const GERMAN_NOTES: &str = "# Titel\n\n## 0.2.0\n\n### Neu\n- Eins\n- Zwei\n\n### Behoben\n- Drei\n\n## 0.1.0\n\n### Neu\n- Vier\n";
const ENGLISH_NOTES: &str = "# Title\n\n## 0.2.0\n\n### New\n- One\n- Two\n\n### Fixed\n- Three\n\n## 0.1.0\n\n### New\n- Four\n";

/// The error for these German notes next to valid English ones.
fn german_error(german: &str) -> String {
    check(german, ENGLISH_NOTES, "0.1.0").expect_err("the notes are not valid")
}

#[test]
fn the_release_notes_are_valid_for_this_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |name: &str| {
        fs::read_to_string(root.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
    };

    let result = check(
        &read("ReleaseNotes.md"),
        &read("ReleaseNotes.en.md"),
        env!("CARGO_PKG_VERSION"),
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn files_with_the_same_structure_are_valid() {
    assert_eq!(check(GERMAN_NOTES, ENGLISH_NOTES, "0.2.0"), Ok(()));
    assert_eq!(check(GERMAN_NOTES, ENGLISH_NOTES, "0.1.0"), Ok(()));
}

#[test]
fn the_version_needs_a_section() {
    let error = check(GERMAN_NOTES, ENGLISH_NOTES, "0.3.0").expect_err("there is no section");

    assert_eq!(error, "ReleaseNotes.md: no section ## 0.3.0");
}

#[test]
fn the_version_needs_a_section_in_both_files() {
    let english = ENGLISH_NOTES.replace("## 0.2.0", "## 0.3.0");

    let error = check(GERMAN_NOTES, &english, "0.2.0").expect_err("there is no section");

    assert_eq!(error, "ReleaseNotes.en.md: no section ## 0.2.0");
}

#[test]
fn different_groups_or_numbers_of_items_are_refused() {
    for german in [
        GERMAN_NOTES.replace("### Behoben", "### Verbessert"),
        GERMAN_NOTES.replace("- Zwei\n", ""),
        GERMAN_NOTES.replace("## 0.2.0", "## 0.3.0"),
    ] {
        assert_eq!(
            german_error(&german),
            "the files differ in versions, groups or numbers of items"
        );
    }
}

#[test]
fn a_problem_names_its_line() {
    for (old, new, problem) in [
        ("### Behoben", "### Fixed", "line 9: unknown group Fixed"),
        (
            "### Behoben",
            "### Neu",
            "line 9: group Neu is repeated or out of order",
        ),
        ("## 0.1.0", "## v0.1.0", "line 12: v0.1.0 is not X.Y.Z"),
        (
            "## 0.1.0",
            "## 0.2.0",
            "line 12: 0.2.0 is not lower than the version above it",
        ),
        ("- Eins", "- **Eins**", "line 6: markup is not allowed"),
        ("- Eins", "Eins", "line 6: unexpected line"),
    ] {
        let german = GERMAN_NOTES.replacen(old, new, 1);

        assert_eq!(
            german_error(&german),
            format!("ReleaseNotes.md: {problem}"),
            "{new}"
        );
    }
}

#[test]
fn title_and_items_are_required() {
    assert_eq!(
        german_error(&GERMAN_NOTES.replace("# Titel\n", "")),
        "ReleaseNotes.md: the title is missing"
    );
    assert_eq!(
        german_error(&GERMAN_NOTES.replace("- Drei\n", "")),
        "ReleaseNotes.md: a section or a group is empty"
    );
    assert_eq!(
        german_error(&GERMAN_NOTES.replace("### Neu\n- Vier\n", "")),
        "ReleaseNotes.md: a section or a group is empty"
    );
}
