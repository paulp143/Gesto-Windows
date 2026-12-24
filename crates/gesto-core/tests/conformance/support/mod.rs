//! Access to the files of the Gesto reference repository.
//!
//! The files are read from a checkout outside this repository, named by `GESTO_REFERENCE_DIR`,
//! and are never copied here.

pub mod snapshot_text;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const REFERENCE_VARIABLE: &str = "GESTO_REFERENCE_DIR";

/// Recorded mouse paths with their expected recognition result.
pub const MOUSE_PATHS: &str = "GestoCore/Tests/GestoCoreTests/Fixtures";

/// One `[name]` block of a snapshot file.
#[derive(Debug, PartialEq)]
pub struct SnapshotSection {
    pub name: String,
    pub lines: Vec<String>,
}

/// Reads a text file, given relative to the root of the reference repository or as a path
/// returned by [`json_files`].
pub fn read(file: impl AsRef<Path>) -> String {
    let path = reference_root().join(file);
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// All JSON files below a folder of the reference repository, including subfolders, sorted by path.
pub fn json_files(relative: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_json_files(&reference_root().join(relative), &mut files);
    files.sort();
    files
}

/// The path of a file below a folder of the reference repository, with `/` on every platform.
pub fn relative_name(file: &Path, folder: &str) -> String {
    let below = file
        .strip_prefix(reference_root().join(folder))
        .unwrap_or_else(|error| panic!("{} is not below {folder}: {error}", file.display()));
    let parts: Vec<_> = below
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// Compares snapshot lines in order and shows both texts if they differ.
#[track_caller]
pub fn assert_lines(section: &str, expected: &[String], actual: &[String]) {
    let first_difference =
        (0..expected.len().max(actual.len())).find(|&line| expected.get(line) != actual.get(line));
    if let Some(line) = first_difference {
        panic!(
            "[{section}] differs from line {}\n--- expected\n{}\n--- actual\n{}",
            line + 1,
            expected.join("\n"),
            actual.join("\n")
        );
    }
}

/// Splits snapshot text into its sections. Blank lines and `#` comments carry no meaning.
///
/// Uses `str::lines`, so a checkout with CRLF line endings reads the same.
pub fn parse_snapshot(text: &str) -> Vec<SnapshotSection> {
    let mut sections: Vec<SnapshotSection> = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            sections.push(SnapshotSection {
                name: name.to_owned(),
                lines: Vec::new(),
            });
        } else {
            let section = sections
                .last_mut()
                .unwrap_or_else(|| panic!("snapshot line before the first section: {line}"));
            section.lines.push(line.to_owned());
        }
    }
    sections
}

/// A missing or wrong reference is a failure, never a skipped test.
fn reference_root() -> PathBuf {
    let root = env::var_os(REFERENCE_VARIABLE).map(PathBuf::from);
    match root {
        Some(root) if root.is_absolute() && root.is_dir() => root,
        other => panic!(
            "{REFERENCE_VARIABLE} must be the absolute path of the Gesto repository root at the \
             pinned tag, but is {other:?}. See the commands section in CLAUDE.md."
        ),
    }
}

fn collect_json_files(folder: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", folder.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", folder.display()))
            .path();
        if path.is_dir() {
            collect_json_files(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
}
