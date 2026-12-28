//! Every settings file Gesto ever wrote is read as an object, so none of them is rejected whole.

use gesto_core::{FileState, Files, Loader};

use crate::support;

const SETTINGS: &str = "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures/settings";

#[test]
fn every_settings_fixture_is_read_as_an_object() {
    let files = support::json_files(SETTINGS);
    assert_eq!(
        files.len(),
        11,
        "the reference holds eleven settings fixtures"
    );

    for file in files {
        let text = support::read(&file);
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::Text(text),
                profiles: Vec::new(),
            })
            .expect("a first load gives a configuration");

        for problem in loaded.report.problems() {
            assert_ne!(problem.place, "top level", "{}", file.display());
        }
    }
}
