//! Blocking apps in the settings text, checked through the loader.

use super::*;
use crate::{FileState, Files, Loaded, Loader};

fn start(text: &str) -> (Loader, Loaded) {
    Loader::start(Files {
        settings: FileState::Text(text.to_owned()),
        profiles: Vec::new(),
    })
}

fn edit(text: &str, change: SettingsChange) -> Result<String, Refusal> {
    start(text)
        .0
        .edit(&FileState::Text(text.to_owned()), &change)
        .map(|rewrite| rewrite.text)
}

/// The listed apps in which the configuration switches gestures off.
fn blocked(text: &str) -> Vec<String> {
    let (loader, loaded) = start(text);
    let rules = loaded.configuration.block_rules;
    loader
        .view()
        .blocked_apps
        .into_iter()
        .map(|blocked| blocked.app)
        .filter(|app| rules.blocks_app(app))
        .collect()
}

fn block(app: &str, name: Option<&str>) -> SettingsChange {
    SettingsChange::BlockApp {
        app: app.to_owned(),
        name: name.map(str::to_owned),
    }
}

fn pause(app: &str, paused: bool) -> SettingsChange {
    SettingsChange::BlockedAppPaused {
        app: app.to_owned(),
        paused,
    }
}

fn unblock(app: &str) -> SettingsChange {
    SettingsChange::UnblockApp {
        app: app.to_owned(),
    }
}

#[test]
fn blocking_adds_an_entry_and_keeps_the_others() {
    let text = r#"{"disabledApps":[{"bundleIdentifier":"a.exe","note":1}]}"#;

    let text = edit(text, block("Game.EXE", Some("Game"))).expect("the app is blocked");

    assert_eq!(
        text,
        r#"{"disabledApps":[{"bundleIdentifier":"a.exe","note":1},{"bundleIdentifier":"game.exe","name":"Game"}]}"#
    );
    assert_eq!(blocked(&text), ["a.exe", "game.exe"]);
}

#[test]
fn blocking_without_a_name_or_with_a_blank_one_writes_none() {
    for name in [None, Some("  ")] {
        let text = edit("{}", block("game.exe", name)).expect("the app is blocked");
        assert!(!text.contains("name"), "{text}");
        assert_eq!(blocked(&text), ["game.exe"]);
    }
}

#[test]
fn pausing_and_resuming_gives_the_same_text_again() {
    let before = r#"{"disabledApps":[{"bundleIdentifier":"Game.exe","note":1}]}"#;

    let paused = edit(before, pause("game.exe", true)).expect("the entry is paused");
    assert!(blocked(&paused).is_empty());
    assert!(start(&paused).0.view().blocked_apps[0].paused);
    assert!(paused.contains(r#""note":1"#));

    let after = edit(&paused, pause("game.exe", false)).expect("the entry counts again");
    assert_eq!(after, before);
}

#[test]
fn blocking_a_paused_app_makes_its_entry_count_again() {
    let text = r#"{"disabledApps":[{"bundleIdentifier":"game.exe","paused":true}]}"#;

    let text = edit(text, block("game.exe", Some("Game"))).expect("the app is blocked");

    assert_eq!(
        text,
        r#"{"disabledApps":[{"bundleIdentifier":"game.exe"}]}"#
    );
    assert_eq!(blocked(&text), ["game.exe"]);
}

#[test]
fn blocking_a_blocked_app_changes_nothing() {
    let text = r#"{"disabledApps":[{"bundleIdentifier":"game.exe"}]}"#;

    assert_eq!(edit(text, block("GAME.exe", None)).as_deref(), Ok(text));
}

#[test]
fn unblocking_removes_every_entry_of_the_app() {
    let text = r#"{"disabledApps":[{"bundleIdentifier":"game.exe"},{"bundleIdentifier":"b.exe"},{"bundleIdentifier":"GAME.exe"}]}"#;

    let text = edit(text, unblock("Game.exe")).expect("the app is unblocked");

    assert_eq!(text, r#"{"disabledApps":[{"bundleIdentifier":"b.exe"}]}"#);
}

#[test]
fn an_unknown_app_is_neither_paused_nor_unblocked() {
    let text = r#"{"disabledApps":[{"bundleIdentifier":"b.exe"}]}"#;

    assert_eq!(edit(text, pause("game.exe", true)).as_deref(), Ok(text));
    assert_eq!(edit(text, unblock("game.exe")).as_deref(), Ok(text));
}

#[test]
fn an_app_without_a_usable_name_is_refused() {
    for app in ["", "  ", "a\u{7}.exe"] {
        assert_eq!(edit("{}", block(app, None)), Err(Refusal::InvalidApp));
    }
}

#[test]
fn a_field_of_the_wrong_type_is_replaced() {
    let text = edit(r#"{"disabledApps":5}"#, block("game.exe", None));

    assert_eq!(
        text.as_deref(),
        Ok(r#"{"disabledApps":[{"bundleIdentifier":"game.exe"}]}"#)
    );
}
