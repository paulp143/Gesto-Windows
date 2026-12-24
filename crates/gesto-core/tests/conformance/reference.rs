//! The reference repository is present and holds the data the other tests read.

use crate::support;

const MOUSE_PATHS: &str = "GestoCore/Tests/GestoCoreTests/Fixtures";

const JSON_FOLDERS: [&str; 4] = [
    "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures/profiles",
    "GestoCore/Tests/GestoCoreTests/ProfileFixtures",
    "Profiles",
    "GestoLinux/Resources/profiles",
];

const SNAPSHOTS: [&str; 2] = [
    "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures/profiles/expected.snapshot",
    "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures/default-bindings.snapshot",
];

#[test]
fn reference_holds_twenty_mouse_paths() {
    assert_eq!(support::json_files(MOUSE_PATHS).len(), 20);
}

#[test]
fn reference_folders_are_not_empty() {
    for folder in JSON_FOLDERS {
        assert!(
            !support::json_files(folder).is_empty(),
            "no JSON files in {folder}"
        );
    }
}

#[test]
fn reference_snapshots_have_sections_with_lines() {
    for snapshot in SNAPSHOTS {
        let sections = support::parse_snapshot(&support::read(snapshot));
        assert!(!sections.is_empty(), "no sections in {snapshot}");
        for section in sections {
            assert!(
                !section.lines.is_empty(),
                "empty section [{}] in {snapshot}",
                section.name
            );
        }
    }
}

#[test]
fn snapshot_parsing_ignores_comments_blank_lines_and_crlf() {
    let text = "# note\r\n[one]\r\nup\taction\tundo\r\n\r\n[two words]\r\nfirst\r\nsecond\r\n";

    let sections = support::parse_snapshot(text);

    assert_eq!(
        sections,
        [
            support::SnapshotSection {
                name: "one".to_owned(),
                lines: vec!["up\taction\tundo".to_owned()],
            },
            support::SnapshotSection {
                name: "two words".to_owned(),
                lines: vec!["first".to_owned(), "second".to_owned()],
            },
        ]
    );
}
