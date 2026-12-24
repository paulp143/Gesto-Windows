//! Ported from Gesto's profile decoder and function menu tests. The cases that use Gesto's
//! fixture files are in the conformance tests.

use crate::Direction::{Down, Left, Up};
use crate::{
    ActionBindings, ActionProfile, BoundAction, CustomAction, DecodedProfile, Direction,
    FunctionMenuEntry, Gesture, GestureAction, KeyCombination, ProfileError, ProfileErrorReason,
    ProfileSection, ShortcutKey, ShortcutModifiers, SpecialKey, decode_profile,
};

use ProfileErrorReason as Reason;

fn gesture<const N: usize>(directions: [Direction; N]) -> Gesture {
    Gesture::new(directions)
}

fn built_in(action: GestureAction) -> BoundAction {
    BoundAction::BuiltIn(action)
}

fn keys(key: ShortcutKey, names: &[&str]) -> KeyCombination {
    let modifiers = ShortcutModifiers {
        command: names.contains(&"command"),
        shift: names.contains(&"shift"),
        option: names.contains(&"option"),
        control: names.contains(&"control"),
    };
    KeyCombination::new(key, modifiers).unwrap()
}

fn custom(title: &str, keys: KeyCombination) -> BoundAction {
    BoundAction::Custom(CustomAction {
        title: title.to_owned(),
        keys,
    })
}

fn bindings<const N: usize>(entries: [(Gesture, BoundAction); N]) -> ActionBindings {
    ActionBindings::new(entries)
}

/// A file with these members of the `bindings` array and these further top-level members.
fn file(entries: &str, rest: &str) -> String {
    format!(r#"{{"formatVersion": 1, "bundleIdentifier": "com.x", "bindings": [{entries}]{rest}}}"#)
}

fn decode(entries: &str) -> DecodedProfile {
    decode_profile(&file(entries, ""))
}

fn decode_menu(menu: &str) -> DecodedProfile {
    decode_profile(&file("", &format!(r#", "menu": {menu}"#)))
}

fn profile(decoded: &DecodedProfile) -> &ActionProfile {
    decoded.profile.as_ref().expect("the file was rejected")
}

fn menu(decoded: &DecodedProfile) -> Option<&[FunctionMenuEntry]> {
    profile(decoded).menu.as_deref()
}

fn entry_error(entry_index: usize, reason: Reason) -> ProfileError {
    ProfileError {
        section: ProfileSection::Bindings,
        entry_index: Some(entry_index),
        reason,
    }
}

fn menu_error(entry_index: usize, reason: Reason) -> ProfileError {
    ProfileError {
        section: ProfileSection::Menu,
        entry_index: Some(entry_index),
        reason,
    }
}

fn file_error(reason: Reason) -> ProfileError {
    ProfileError {
        section: ProfileSection::Bindings,
        entry_index: None,
        reason,
    }
}

fn assert_rejected(json: &str, reason: Reason) {
    let decoded = decode_profile(json);

    assert_eq!(decoded.profile, None, "{json}");
    assert_eq!(decoded.errors, [file_error(reason)], "{json}");
}

/// The single error of a file with one entry, which must not have been accepted.
fn assert_entry_rejected(entry: &str, reason: Reason) {
    let decoded = decode(entry);

    assert_eq!(decoded.errors, [entry_error(0, reason)], "{entry}");
    assert_eq!(profile(&decoded).bindings, bindings([]), "{entry}");
    assert_eq!(profile(&decoded).templates, bindings([]), "{entry}");
}

fn assert_menu_entry_rejected(entry: &str, reason: Reason) {
    let decoded = decode_menu(&format!("[{entry}]"));

    assert_eq!(decoded.errors, [menu_error(0, reason)], "{entry}");
    // Only invalid entries: the menu counts as missing.
    assert_eq!(menu(&decoded), None, "{entry}");
}

/// A valid menu entry with this title, given as JSON string content.
fn menu_item(title: &str) -> String {
    format!(r#"{{"title": "{title}", "shortcut": {{"key": "a", "modifiers": ["command"]}}}}"#)
}

fn menu_titles(decoded: &DecodedProfile) -> Vec<&str> {
    menu(decoded)
        .expect("no menu")
        .iter()
        .map(|entry| entry.title.as_str())
        .collect()
}

fn sanitized(title: &str) -> String {
    let decoded = decode_menu(&format!("[{}]", menu_item(title)));
    assert_eq!(decoded.errors, []);
    menu_titles(&decoded)[0].to_owned()
}

#[test]
fn text_that_is_no_json_object_rejects_the_file() {
    for json in ["", "{", "[]", "1", "null", r#"{"formatVersion": 1e999}"#] {
        assert_rejected(json, Reason::InvalidJson);
    }
}

/// A valid file that nests `levels` objects and arrays, the top-level object included.
fn nested_to(levels: usize) -> String {
    let arrays = levels - 1;
    let value = format!("{}{}", "[".repeat(arrays), "]".repeat(arrays));
    file("", &format!(r#", "unknown": {value}"#))
}

#[test]
fn json_may_be_nested_127_levels_deep() {
    let decoded = decode_profile(&nested_to(127));

    assert_eq!(decoded.errors, []);
    assert!(decoded.profile.is_some());
}

#[test]
fn json_nested_128_levels_deep_is_rejected() {
    assert_rejected(&nested_to(128), Reason::InvalidJson);
}

#[test]
fn deeply_nested_json_is_rejected_without_a_panic() {
    let json = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));

    assert_rejected(&json, Reason::InvalidJson);
}

#[test]
fn byte_order_mark_is_accepted() {
    let decoded = decode_profile(&format!("\u{FEFF}{}", file("", "")));

    assert_eq!(decoded.errors, []);
    assert!(decoded.profile.is_some());
}

#[test]
fn format_version_must_be_the_number_one() {
    for version in ["true", "\"1\"", "2", "null", "1.5"] {
        let json = format!(r#"{{"formatVersion": {version}, "bundleIdentifier": "x"}}"#);
        assert_rejected(&json, Reason::UnsupportedFormatVersion);
    }
    assert_rejected("{}", Reason::UnsupportedFormatVersion);
    let json = r#"{"formatVersion": 1.0, "bundleIdentifier": "x", "bindings": []}"#;
    assert_eq!(decode_profile(json).errors, []);
}

#[test]
fn bundle_identifier_is_required_and_checked_before_bindings() {
    for member in [
        "",
        r#", "bundleIdentifier": 1"#,
        r#", "bundleIdentifier": "  ""#,
    ] {
        let json = format!(r#"{{"formatVersion": 1{member}}}"#);
        assert_rejected(&json, Reason::MissingBundleIdentifier);
    }
}

#[test]
fn bindings_must_be_an_array() {
    for member in ["", r#", "bindings": {}"#, r#", "bindings": null"#] {
        let json = format!(r#"{{"formatVersion": 1, "bundleIdentifier": "x"{member}}}"#);
        assert_rejected(&json, Reason::MissingBindings);
    }
}

#[test]
fn every_built_in_action_name_decodes() {
    for &action in GestureAction::ALL {
        let decoded = decode(&format!(
            r#"{{"gesture": ["down", "up"], "action": "{}"}}"#,
            action.name()
        ));

        assert_eq!(decoded.errors, []);
        assert_eq!(
            profile(&decoded).bindings.get(&gesture([Down, Up])),
            Some(&built_in(action))
        );
    }
}

#[test]
fn bundle_identifier_and_title_are_trimmed() {
    let json = r#"{"formatVersion": 1, "bundleIdentifier": "  com.x  ", "bindings": [
        {"gesture": ["down"], "title": " Reload ", "shortcut": {"key": "r", "modifiers": ["command"]}}]}"#;
    let decoded = decode_profile(json);

    assert_eq!(profile(&decoded).bundle_identifier, "com.x");
    assert_eq!(
        profile(&decoded).bindings.get(&gesture([Down])),
        Some(&custom(
            "Reload",
            keys(ShortcutKey::Character('r'), &["command"])
        ))
    );
}

#[test]
fn gesture_problems_are_reported_in_schema_order() {
    let wrong_type = Reason::WrongType {
        field: "gesture",
        expected: "an array of direction names",
    };
    for (entry, reason) in [
        (r#"{"action": "undo"}"#, Reason::MissingField("gesture")),
        (r#"{"gesture": null}"#, wrong_type.clone()),
        (r#"{"gesture": ["upp", 1]}"#, wrong_type),
        (r#"{"gesture": []}"#, Reason::EmptyGesture),
        (
            r#"{"gesture": ["up", "up", "x"]}"#,
            Reason::UnknownDirection("x".to_owned()),
        ),
        (
            r#"{"gesture": ["left", "up", "up"]}"#,
            Reason::RepeatedDirection(Up),
        ),
        (
            r#"{"gesture": ["up","down","up","down","up","down","up","down","up"]}"#,
            Reason::GestureTooLong {
                count: 9,
                maximum: 8,
            },
        ),
    ] {
        assert_entry_rejected(entry, reason);
    }
}

#[test]
fn eight_directions_are_accepted() {
    let decoded = decode(
        r#"{"gesture": ["up","down","up","down","up","down","up","down"], "action": "undo"}"#,
    );

    assert_eq!(decoded.errors, []);
}

#[test]
fn action_fields_are_judged_by_key_presence() {
    let action_type = Reason::WrongType {
        field: "action",
        expected: "a string",
    };
    for (members, reason) in [
        ("", Reason::MissingAction),
        (
            r#", "action": "undo", "shortcut": null"#,
            Reason::ConflictingAction,
        ),
        (
            r#", "action": null, "shortcut": {}"#,
            Reason::ConflictingAction,
        ),
        (r#", "action": null"#, action_type.clone()),
        (r#", "action": 5"#, action_type),
        (
            r#", "action": "Undo", "title": "X""#,
            Reason::UnknownAction("Undo".to_owned()),
        ),
        (
            r#", "action": "undo", "title": "X""#,
            Reason::UnexpectedTitle,
        ),
        (
            r#", "action": "undo", "title": null"#,
            Reason::UnexpectedTitle,
        ),
    ] {
        let entry = format!(r#"{{"gesture": ["down"]{members}}}"#);
        assert_entry_rejected(&entry, reason);
    }
}

#[test]
fn shortcut_problems_are_reported_in_schema_order() {
    let wrong = |field, expected| Reason::WrongType { field, expected };
    let modifiers_type = wrong("shortcut.modifiers", "an array of modifier names");
    for (shortcut, reason) in [
        ("null", wrong("shortcut", "an object")),
        (r#""cmd+r""#, wrong("shortcut", "an object")),
        ("{}", Reason::MissingField("shortcut.key")),
        (r#"{"key": null}"#, wrong("shortcut.key", "a string")),
        (
            r#"{"key": "Return"}"#,
            Reason::UnsupportedKey("Return".to_owned()),
        ),
        (
            r#"{"key": "r"}"#,
            Reason::MissingField("shortcut.modifiers"),
        ),
        (
            r#"{"key": "r", "modifiers": "command"}"#,
            modifiers_type.clone(),
        ),
        (r#"{"key": "r", "modifiers": [1, "cmd"]}"#, modifiers_type),
        (
            r#"{"key": "r", "modifiers": ["cmd", 1]}"#,
            Reason::UnknownModifier("cmd".to_owned()),
        ),
        (
            r#"{"key": "space", "modifiers": ["shift"]}"#,
            Reason::MissingCommandModifier,
        ),
    ] {
        // The shortcut is judged before the title, which is absent here.
        let entry = format!(r#"{{"gesture": ["down"], "shortcut": {shortcut}}}"#);
        assert_entry_rejected(&entry, reason);
    }
}

#[test]
fn custom_entries_reject_bad_titles() {
    let wrong_type = Reason::WrongType {
        field: "title",
        expected: "a string",
    };
    for (member, reason) in [
        ("", Reason::MissingTitle),
        (r#", "title": """#, Reason::MissingTitle),
        (r#", "title": "   ""#, Reason::MissingTitle),
        (r#", "title": null"#, wrong_type.clone()),
        (r#", "title": 5"#, wrong_type.clone()),
        (r#", "title": ["Reload"]"#, wrong_type),
    ] {
        let entry = format!(
            r#"{{"gesture": ["down"], "shortcut": {{"key": "r", "modifiers": ["command"]}}{member}}}"#
        );
        assert_entry_rejected(&entry, reason);
    }
}

#[test]
fn special_keys_decode() {
    for (name, modifiers, key) in [
        (
            "leftArrow",
            &["command", "option"][..],
            SpecialKey::LeftArrow,
        ),
        ("escape", &[], SpecialKey::Escape),
    ] {
        let list: Vec<_> = modifiers.iter().map(|m| format!("\"{m}\"")).collect();
        let decoded = decode(&format!(
            r#"{{"gesture": ["down"], "title": "T", "shortcut": {{"key": "{name}", "modifiers": [{}]}}}}"#,
            list.join(",")
        ));

        assert_eq!(decoded.errors, []);
        assert_eq!(
            profile(&decoded).bindings.get(&gesture([Down])),
            Some(&custom("T", keys(ShortcutKey::Special(key), modifiers)))
        );
    }
}

#[test]
fn disabled_entry_becomes_a_template() {
    let decoded = decode(r#"{"gesture": ["left", "down"], "action": "undo", "enabled": false}"#);

    assert_eq!(decoded.errors, []);
    assert_eq!(profile(&decoded).bindings, bindings([]));
    assert_eq!(
        profile(&decoded).templates,
        bindings([(gesture([Left, Down]), built_in(GestureAction::Undo))])
    );
}

#[test]
fn enabled_and_absent_entries_are_active() {
    let decoded = decode(
        r#"{"gesture": ["down"], "action": "undo", "enabled": true},
           {"gesture": ["up"], "action": "redo"}"#,
    );

    assert_eq!(decoded.errors, []);
    assert_eq!(
        profile(&decoded).bindings,
        bindings([
            (gesture([Down]), built_in(GestureAction::Undo)),
            (gesture([Up]), built_in(GestureAction::Redo)),
        ])
    );
    assert_eq!(profile(&decoded).templates, bindings([]));
}

#[test]
fn enabled_must_be_a_boolean() {
    for value in ["\"no\"", "1", "null", "[]"] {
        let entry = format!(r#"{{"gesture": ["down"], "action": "undo", "enabled": {value}}}"#);
        assert_entry_rejected(
            &entry,
            Reason::WrongType {
                field: "enabled",
                expected: "a boolean",
            },
        );
    }
}

#[test]
fn first_valid_entry_keeps_its_gesture() {
    let decoded = decode(
        r#"{"gesture": ["down"], "action": "nothing"},
           {"gesture": ["down"], "action": "undo", "enabled": false},
           {"gesture": ["down"], "action": "redo"},
           {"gesture": ["up"], "action": "back"},
           {"gesture": ["up"], "action": "forward", "enabled": false}"#,
    );
    let duplicate = |directions: Gesture, first_entry_index| Reason::DuplicateGesture {
        gesture: directions,
        first_entry_index,
    };

    assert_eq!(
        decoded.errors,
        [
            entry_error(0, Reason::UnknownAction("nothing".to_owned())),
            entry_error(2, duplicate(gesture([Down]), 1)),
            entry_error(4, duplicate(gesture([Up]), 3)),
        ]
    );
    assert_eq!(
        profile(&decoded).templates,
        bindings([(gesture([Down]), built_in(GestureAction::Undo))])
    );
    assert_eq!(
        profile(&decoded).bindings,
        bindings([(gesture([Up]), built_in(GestureAction::Back))])
    );
}

#[test]
fn absent_and_null_menu_give_no_menu() {
    for decoded in [decode(""), decode_menu("null")] {
        assert_eq!(menu(&decoded), None);
        assert_eq!(decoded.errors, []);
    }
}

#[test]
fn menu_that_is_no_array_is_reported_without_rejecting_the_file() {
    let decoded = decode_menu("{}");

    assert_eq!(menu(&decoded), None);
    assert_eq!(
        decoded.errors,
        [ProfileError {
            section: ProfileSection::Menu,
            entry_index: None,
            reason: Reason::WrongType {
                field: "menu",
                expected: "an array of objects",
            },
        }]
    );
}

#[test]
fn empty_array_switches_the_menu_off() {
    let decoded = decode_menu("[]");

    assert_eq!(menu(&decoded), Some(&[][..]));
    assert_eq!(decoded.errors, []);
}

#[test]
fn menu_icons_are_symbol_names() {
    let long = "a".repeat(64);
    for (icon, expected) in [
        (r#"" star ""#, Some("star")),
        (r#""a.b_1""#, Some("a.b_1")),
        (&format!("\"{long}\""), Some(long.as_str())),
        (&format!("\"{long}a\""), None),
        (r#""  ""#, None),
        (r#""é.star""#, None),
        (r#""my icon""#, None),
        ("null", None),
    ] {
        let decoded = decode_menu(&format!(
            r#"[{{"title": "A", "icon": {icon}, "shortcut": {{"key": "a", "modifiers": ["command"]}}}}]"#
        ));

        assert_eq!(decoded.errors, [], "{icon}");
        assert_eq!(
            menu(&decoded).unwrap()[0].icon.as_deref(),
            expected,
            "{icon}"
        );
    }
}

#[test]
fn menu_entry_problems_are_reported_in_schema_order() {
    let wrong = |field, expected| Reason::WrongType { field, expected };
    for (entry, reason) in [
        (r#""x""#, Reason::InvalidEntry),
        (r#"{"icon": 3}"#, Reason::MissingField("title")),
        (r#"{"title": null}"#, wrong("title", "a string")),
        (r#"{"title": 1}"#, wrong("title", "a string")),
        (r#"{"title": "   ", "icon": 3}"#, Reason::MissingTitle),
        (r#"{"title": "A", "icon": 3}"#, wrong("icon", "a string")),
        (r#"{"title": "A"}"#, Reason::MissingField("shortcut")),
        (
            r#"{"title": "A", "shortcut": "cmd+n"}"#,
            wrong("shortcut", "an object"),
        ),
        (
            r#"{"title": "A", "shortcut": {"key": "f13"}}"#,
            Reason::UnsupportedKey("f13".to_owned()),
        ),
        (
            r#"{"title": "A", "shortcut": {"key": "a", "modifiers": ["hyper"]}}"#,
            Reason::UnknownModifier("hyper".to_owned()),
        ),
        (
            r#"{"title": "A", "shortcut": {"key": "a", "modifiers": []}}"#,
            Reason::MissingCommandModifier,
        ),
    ] {
        assert_menu_entry_rejected(entry, reason);
    }
}

#[test]
fn menu_keeps_order_duplicates_and_ignores_unknown_keys() {
    let second =
        r#"{"title": "B", "comment": "x", "shortcut": {"key": "b", "modifiers": ["command"]}}"#;
    let decoded = decode_menu(&format!(
        "[{}, {second}, {}]",
        menu_item("A"),
        menu_item("A")
    ));

    assert_eq!(decoded.errors, []);
    assert_eq!(menu_titles(&decoded), ["A", "B", "A"]);
    assert_eq!(
        menu(&decoded).unwrap()[1].keys,
        keys(ShortcutKey::Character('b'), &["command"])
    );
}

#[test]
fn menu_is_capped_at_twenty_entries_with_one_error() {
    let entries: Vec<_> = (0..22).map(|n| menu_item(&format!("E{n}"))).collect();
    let decoded = decode_menu(&format!("[{}]", entries.join(",")));

    assert_eq!(menu_titles(&decoded).len(), 20);
    assert_eq!(
        decoded.errors,
        [menu_error(20, Reason::TooManyMenuEntries { maximum: 20 })]
    );
}

#[test]
fn menu_limit_counts_entries_of_the_file() {
    let mut entries = vec!["1".to_owned()];
    entries.extend((0..20).map(|n| menu_item(&format!("E{n}"))));
    let decoded = decode_menu(&format!("[{}]", entries.join(",")));

    assert_eq!(menu_titles(&decoded).len(), 19);
    assert_eq!(
        decoded.errors,
        [
            menu_error(0, Reason::InvalidEntry),
            menu_error(20, Reason::TooManyMenuEntries { maximum: 20 }),
        ]
    );
}

#[test]
fn menu_does_not_change_the_bindings_and_its_errors_come_last() {
    let entry = r#"{"gesture": []}"#;
    let decoded = decode_profile(&file(entry, r#", "menu": [1]"#));

    assert_eq!(
        decoded.errors,
        [
            entry_error(0, Reason::EmptyGesture),
            menu_error(0, Reason::InvalidEntry),
        ]
    );
}

#[test]
fn rejected_file_does_not_report_its_menu() {
    let json = r#"{"formatVersion": 1, "bundleIdentifier": "x", "menu": [1]}"#;

    assert_rejected(json, Reason::MissingBindings);
}

#[test]
fn title_is_cut_after_100_scalars() {
    assert_eq!(sanitized(&"W".repeat(150)), "W".repeat(100));
}

#[test]
fn title_cut_counts_scalars_and_not_grapheme_clusters() {
    // 100 grapheme clusters of two scalars each: Gesto would keep all of them.
    assert_eq!(sanitized(&"e\u{301}".repeat(100)), "e\u{301}".repeat(50));
}

#[test]
fn only_256_kept_scalars_of_a_title_are_read() {
    // Leading spaces count toward the limit although trimming removes them.
    let title = format!("{}{}AB", "\u{202E}".repeat(10), " ".repeat(255));

    assert_eq!(sanitized(&title), "A");
}

#[test]
fn control_and_format_characters_are_removed_from_titles() {
    assert_eq!(sanitized(r"A\u0000B\u202EC\tD"), "ABC D");
    assert_eq!(sanitized("a\u{00AD}b\u{200B}c\u{FEFF}d\u{E0041}e"), "abcde");
}

#[test]
fn breaks_and_separators_in_titles_become_spaces() {
    assert_eq!(sanitized(r"a\nb\rc"), "a b c");
    assert_eq!(sanitized("a\u{2028}b\u{2029}c"), "a b c");
}

#[test]
fn zero_width_joiners_are_kept() {
    let title = "👨\u{200D}👩 a\u{200C}b";

    assert_eq!(sanitized(title), title);
}

#[test]
fn title_of_removed_characters_only_is_missing() {
    assert_menu_entry_rejected(&menu_item("\u{202E}\u{2028}"), Reason::MissingTitle);
}

#[test]
fn zero_width_space_is_trimmed_from_the_bundle_identifier() {
    let json = r#"{"formatVersion": 1, "bundleIdentifier": "chrome.exe\u200B", "bindings": []}"#;
    let decoded = decode_profile(json);

    assert_eq!(profile(&decoded).bundle_identifier, "chrome.exe");
}

#[test]
fn bundle_identifier_of_only_a_zero_width_space_is_missing() {
    let json = r#"{"formatVersion": 1, "bundleIdentifier": "\u200B", "bindings": []}"#;

    assert_rejected(json, Reason::MissingBundleIdentifier);
}

#[test]
fn title_of_only_a_zero_width_space_is_missing() {
    assert_entry_rejected(
        r#"{"gesture": ["down"], "title": "\u200B", "shortcut": {"key": "r", "modifiers": ["command"]}}"#,
        Reason::MissingTitle,
    );
}

#[test]
fn zero_width_space_is_trimmed_from_the_icon() {
    let decoded = decode_menu(
        r#"[{"title": "A", "icon": "star\u200B", "shortcut": {"key": "a", "modifiers": ["command"]}}]"#,
    );

    assert_eq!(menu(&decoded).unwrap()[0].icon.as_deref(), Some("star"));
}

// The next two tests pin accepted deviations from Gesto, see `decode_profile`.

#[test]
fn trailing_comma_rejects_the_file() {
    let json = r#"{"formatVersion": 1, "bundleIdentifier": "x", "bindings": [],}"#;

    assert_rejected(json, Reason::InvalidJson);
}

#[test]
fn last_of_duplicate_keys_wins() {
    let json = r#"{"formatVersion": 1, "bundleIdentifier": "first", "bundleIdentifier": "last", "bindings": []}"#;

    assert_eq!(profile(&decode_profile(json)).bundle_identifier, "last");
}
