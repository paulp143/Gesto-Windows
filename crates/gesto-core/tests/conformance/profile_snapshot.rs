//! Every profile file of the reference is read the way Gesto reads it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gesto_core::{ActionProfile, decode_profile};
use serde_json::Value;

use crate::support::{self, SnapshotSection, snapshot_text};

const COMPATIBILITY: &str = "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures";

/// Platform name in the snapshot and folder of the profiles Gesto bundles for it.
const BUNDLED: [(&str, &str); 2] = [
    ("macos", "Profiles"),
    ("linux", "GestoLinux/Resources/profiles"),
];

#[test]
fn historical_profiles_keep_their_meaning() {
    let files: BTreeMap<String, PathBuf> =
        support::json_files(&format!("{COMPATIBILITY}/profiles"))
            .into_iter()
            .map(|file| (support::relative_name(&file, COMPATIBILITY), file))
            .collect();

    let sections = support::parse_snapshot(&support::read(format!(
        "{COMPATIBILITY}/profiles/expected.snapshot"
    )));

    assert_eq!(sections.len(), 14);
    assert_profiles_match(&sections, &files);
}

#[test]
fn bundled_profiles_match_the_snapshot() {
    let mut files = BTreeMap::new();
    for (platform, folder) in BUNDLED {
        for file in support::json_files(folder) {
            let name = support::relative_name(&file, folder);
            files.insert(format!("profile {platform} {name}"), file);
        }
    }

    let sections: Vec<_> = support::parse_snapshot(&support::read(format!(
        "{COMPATIBILITY}/default-bindings.snapshot"
    )))
    .into_iter()
    .filter(|section| section.name.starts_with("profile "))
    .collect();

    assert_eq!(sections.len(), 11);
    assert_profiles_match(&sections, &files);
}

/// Sections and files correspond one to one, and every file renders as its section.
fn assert_profiles_match(sections: &[SnapshotSection], files: &BTreeMap<String, PathBuf>) {
    let mut section_names: Vec<_> = sections.iter().map(|section| &section.name).collect();
    section_names.sort();
    assert_eq!(section_names, files.keys().collect::<Vec<_>>());

    for section in sections {
        let profile = decode_completely(&files[&section.name]);
        support::assert_lines(
            &section.name,
            &section.lines,
            &snapshot_text::profile_lines(&profile),
        );
    }
}

/// Decodes a file without any error and without losing an entry.
fn decode_completely(file: &PathBuf) -> ActionProfile {
    let shown = file.display();
    let text = support::read(file);
    let decoded = decode_profile(&text);
    assert_eq!(decoded.errors, [], "{shown}");
    let profile = decoded
        .profile
        .unwrap_or_else(|| panic!("{shown} was rejected"));

    let json: Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{shown}: {error}"));
    let written = json["bindings"].as_array().map(Vec::len);
    let accepted = profile.bindings.iter().count() + profile.templates.iter().count();
    assert_eq!(
        Some(accepted),
        written,
        "{shown}: some entries were dropped"
    );
    profile
}
