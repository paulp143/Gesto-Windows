//! Blocking websites in the settings text, checked through the loader.

use super::support::{edited, saved};
use super::*;
use crate::{FileState, Files, Loader};

fn block(address: &str) -> SettingsChange {
    SettingsChange::BlockSite {
        address: address.to_owned(),
    }
}

fn unblock(host: &str) -> SettingsChange {
    SettingsChange::UnblockSite {
        host: host.to_owned(),
    }
}

/// The websites that are blocked after loading `text`.
fn blocked(text: &str) -> Vec<String> {
    let files = Files {
        settings: FileState::Text(text.to_owned()),
        profiles: Vec::new(),
    };
    Loader::start(files).0.view().blocked_sites
}

#[test]
fn blocking_adds_the_host_and_keeps_the_others() {
    let text = r#"{"future":1,"disabledSites":["a.com"]}"#;

    let text = saved(text, block("https://www.Figma.com:443/files?a=b"));

    assert_eq!(
        text,
        r#"{"future":1,"disabledSites":["a.com","figma.com"]}"#
    );
    assert_eq!(blocked(&text), ["a.com", "figma.com"]);
}

#[test]
fn the_first_website_starts_the_list() {
    assert_eq!(blocked(&saved("{}", block("figma.com"))), ["figma.com"]);
    assert_eq!(
        blocked(&saved(r#"{"disabledSites":5}"#, block("figma.com"))),
        ["figma.com"]
    );
}

#[test]
fn blocking_a_blocked_website_changes_nothing() {
    for text in [
        r#"{"disabledSites":["figma.com"]}"#,
        r#"{"disabledSites":[{"host":"www.figma.com"}]}"#,
    ] {
        assert_eq!(saved(text, block("https://figma.com/")), text);
    }
}

#[test]
fn a_link_from_another_system_does_not_stand_for_its_website() {
    let text = r#"{"disabledSites":[{"host":"figma.com","path":"/files"}]}"#;

    let text = saved(text, block("figma.com"));

    assert_eq!(blocked(&text), ["figma.com"]);
    assert!(text.contains(r#""path":"/files""#));
}

#[test]
fn unblocking_removes_every_entry_of_the_website() {
    let text = r#"{"disabledSites":["figma.com","b.com",{"host":"www.figma.com"}]}"#;

    assert_eq!(
        saved(text, unblock("figma.com")),
        r#"{"disabledSites":["b.com"]}"#
    );
}

#[test]
fn unblocking_an_unknown_website_changes_nothing() {
    let text = r#"{"disabledSites":["b.com"]}"#;

    assert_eq!(saved(text, unblock("figma.com")), text);
}

#[test]
fn what_is_no_website_is_refused() {
    for (address, problem) in [
        ("  ", SiteProblem::Empty),
        ("ftp://figma.com", SiteProblem::UnsupportedScheme),
        ("figma com", SiteProblem::NotAnAddress),
    ] {
        assert_eq!(
            edited("{}", block(address)),
            Err(Refusal::InvalidSite(problem))
        );
    }
}

#[test]
fn links_and_paused_websites_stay_in_the_file() {
    let text = r#"{"disabledSites":["figma.com",{"host":"figma.com","path":"/files"},{"host":"figma.com","paused":true}]}"#;

    assert_eq!(
        saved(text, unblock("figma.com")),
        r#"{"disabledSites":[{"host":"figma.com","path":"/files"},{"host":"figma.com","paused":true}]}"#
    );

    let paused = r#"{"disabledSites":[{"host":"figma.com","paused":true}]}"#;
    let after = saved(paused, block("figma.com"));
    assert_eq!(
        after,
        r#"{"disabledSites":[{"host":"figma.com","paused":true},"figma.com"]}"#
    );
    assert_eq!(blocked(&after), ["figma.com"]);
}
