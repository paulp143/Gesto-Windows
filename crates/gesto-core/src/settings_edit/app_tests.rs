// crates/gesto-core/src/settings_edit/app_tests.rs, vollständig
//! Changing the gestures of single apps in the settings text, checked through the loader.

use super::support::gesture;
use super::{NewAction, Refusal, Scope, SettingsChange};
use crate::Direction::{self, Down, Left, Right, Up};
use crate::{
    ActionChoice, BoundAction, FileState, Files, GestureAction, Loaded, Loader, bundled_catalog,
};

/// A profile file of the user for an app that Gesto brings no profile for.
const TOOL: &str = r#"{"formatVersion":1,"bundleIdentifier":"tool.exe","bindings":[{"gesture":["down","up"],"title":"Build","shortcut":{"key":"b","modifiers":["control"]}}]}"#;

fn start(text: &str) -> (Loader, Loaded) {
    Loader::start(Files {
        settings: FileState::Text(text.to_owned()),
        profiles: vec![("tool.json".to_owned(), FileState::Text(TOOL.to_owned()))],
    })
}

fn edit(text: &str, change: SettingsChange) -> Result<String, Refusal> {
    start(text)
        .0
        .edit(&FileState::Text(text.to_owned()), &change)
        .map(|rewrite| rewrite.text)
}

fn saved(text: &str, change: SettingsChange) -> String {
    edit(text, change).expect("the change is accepted")
}

/// What a gesture does in an app after loading `text`: the title of a shortcut or the name of a
/// built-in action.
fn action(text: &str, app: &str, directions: &[Direction]) -> Option<String> {
    let (_, loaded) = start(text);
    let catalog = loaded.configuration.engine.catalog;
    catalog
        .bindings_for(Some(app))
        .get(&gesture(directions))
        .map(|action| match action {
            BoundAction::BuiltIn(action) => action.name().to_owned(),
            BoundAction::Custom(custom) => custom.title.clone(),
            other => format!("{other:?}"),
        })
}

fn bind(app: &str, directions: &[Direction], choice: ActionChoice) -> SettingsChange {
    SettingsChange::Bind {
        scope: Scope::App(app.to_owned()),
        replaces: None,
        gesture: gesture(directions),
        action: NewAction::Existing(choice),
    }
}

fn unbind(app: &str, directions: &[Direction]) -> SettingsChange {
    SettingsChange::Unbind {
        scope: Scope::App(app.to_owned()),
        gesture: gesture(directions),
    }
}

fn add(app: &str, name: Option<&str>) -> SettingsChange {
    SettingsChange::AddApp {
        app: app.to_owned(),
        name: name.map(str::to_owned),
    }
}

fn enable(app: &str, enabled: bool) -> SettingsChange {
    SettingsChange::AppEnabled {
        app: app.to_owned(),
        enabled,
    }
}

fn reset(app: &str) -> SettingsChange {
    SettingsChange::ResetApp {
        app: app.to_owned(),
    }
}

const UNDO: ActionChoice = ActionChoice::BuiltIn(GestureAction::Undo);

#[test]
fn a_gesture_of_an_app_goes_before_the_global_one_until_it_is_deleted() {
    let text = saved("{}", add("Notepad.exe", Some("Editor")));
    assert_eq!(
        text,
        r#"{"appProfiles": [{"bindingOverrides":[],"bundleIdentifier":"notepad.exe","name":"Editor"}]}"#
    );

    let bound = saved(&text, bind("notepad.exe", &[Left], UNDO));
    assert_eq!(
        action(&bound, "notepad.exe", &[Left]).as_deref(),
        Some("undo")
    );
    assert_eq!(
        action(&bound, "other.exe", &[Left]).as_deref(),
        Some("back")
    );

    let unbound = saved(&bound, unbind("notepad.exe", &[Left]));
    assert_eq!(
        action(&unbound, "notepad.exe", &[Left]).as_deref(),
        Some("back")
    );
    assert_eq!(unbound, text);
}

#[test]
fn deleting_a_gesture_of_a_bundled_profile_brings_the_global_one_back() {
    let previous = action("{}", "chrome.exe", &[Up, Left]);
    assert_eq!(previous.as_deref(), Some("Previous Tab"));

    let text = saved("{}", unbind("chrome.exe", &[Up, Left]));

    assert_eq!(
        action(&text, "chrome.exe", &[Up, Left]).as_deref(),
        Some("undo")
    );
    assert_eq!(
        action(&text, "chrome.exe", &[Left, Up]).as_deref(),
        Some("Reload")
    );
    assert_eq!(
        edit(&text, unbind("chrome.exe", &[Up, Left])),
        Err(Refusal::GestureGone)
    );
}

#[test]
fn a_changed_gesture_moves_in_this_app_only() {
    let text = saved(
        "{}",
        SettingsChange::Bind {
            scope: Scope::App("chrome.exe".to_owned()),
            replaces: Some(gesture(&[Left, Up])),
            gesture: gesture(&[Down, Up]),
            action: NewAction::Existing(ActionChoice::ProfileShortcut("Reload".to_owned())),
        },
    );

    assert_eq!(action(&text, "chrome.exe", &[Left, Up]), None);
    assert_eq!(
        action(&text, "chrome.exe", &[Down, Up]).as_deref(),
        Some("Reload")
    );
    assert_eq!(
        action(&text, "msedge.exe", &[Left, Up]).as_deref(),
        Some("Reload")
    );
}

#[test]
fn shortcuts_of_the_profile_can_be_bound_even_if_they_are_templates() {
    let stop = ActionChoice::ProfileShortcut("Stop Loading".to_owned());
    let text = saved("{}", bind("chrome.exe", &[Down, Left], stop));
    assert_eq!(
        action(&text, "chrome.exe", &[Down, Left]).as_deref(),
        Some("Stop Loading")
    );

    let unknown = ActionChoice::ProfileShortcut("Fly".to_owned());
    assert_eq!(
        edit("{}", bind("chrome.exe", &[Down, Left], unknown)),
        Err(Refusal::ActionUnavailable)
    );
}

#[test]
fn only_the_gestures_of_the_app_itself_are_taken() {
    let Err(Refusal::GestureTaken {
        action: Some(BoundAction::Custom(taken)),
    }) = edit("{}", bind("chrome.exe", &[Up, Left], UNDO))
    else {
        panic!("the gesture is taken");
    };
    assert_eq!(taken.title, "Previous Tab");
    // Bound globally, but not in the profile.
    assert!(edit("{}", bind("chrome.exe", &[Left], UNDO)).is_ok());
}

#[test]
fn a_profile_that_is_off_refuses_changes_until_it_is_on_again() {
    let off = saved("{}", enable("chrome.exe", false));
    assert_eq!(
        action(&off, "chrome.exe", &[Up, Left]).as_deref(),
        Some("undo")
    );
    for change in [
        bind("chrome.exe", &[Down, Up], UNDO),
        unbind("chrome.exe", &[Up, Left]),
    ] {
        assert_eq!(edit(&off, change), Err(Refusal::AppSwitchedOff));
    }

    let on = saved(&off, enable("CHROME.exe", true));
    let previous = action(&on, "chrome.exe", &[Up, Left]);
    assert_eq!(previous.as_deref(), Some("Previous Tab"));
    assert_eq!(edit("{}", enable("chrome.exe", true)).as_deref(), Ok("{}"));
}

#[test]
fn switching_off_keeps_the_changes_and_foreign_fields() {
    let text = r#"{"appProfiles":[{"bundleIdentifier":"Chrome.exe","note":1,"bindingOverrides":[{"gesture":["left"],"action":"undo"}]}]}"#;

    let off = saved(text, enable("chrome.exe", false));
    assert!(off.contains(r#""note":1"#));
    assert_eq!(action(&off, "chrome.exe", &[Left]).as_deref(), Some("back"));

    assert_eq!(saved(&off, enable("chrome.exe", true)), text);
}

#[test]
fn adding_an_app_again_restores_a_deleted_profile() {
    let text =
        r#"{"appProfiles":[{"bundleIdentifier":"chrome.exe","deleted":true,"isEnabled":false}]}"#;
    assert_eq!(action(text, "chrome.exe", &[Left, Up]), None);

    let text = saved(text, add("chrome.exe", None));

    assert_eq!(
        text,
        r#"{"appProfiles":[{"bundleIdentifier":"chrome.exe"}]}"#
    );
    assert_eq!(
        action(&text, "chrome.exe", &[Left, Up]).as_deref(),
        Some("Reload")
    );
}

#[test]
fn adding_an_app_that_is_there_changes_nothing() {
    assert_eq!(edit("{}", add("chrome.exe", None)).as_deref(), Ok("{}"));
    assert_eq!(edit("{}", add("tool.exe", None)).as_deref(), Ok("{}"));
    let text = r#"{"appProfiles":[{"bundleIdentifier":"notepad.exe"}]}"#;
    assert_eq!(
        edit(text, add("Notepad.exe", Some("x"))).as_deref(),
        Ok(text)
    );
    assert_eq!(edit(text, add(" ", None)), Err(Refusal::InvalidApp));
}

#[test]
fn resetting_removes_everything_about_the_app() {
    let text = r#"{"appProfiles":[{"bundleIdentifier":"chrome.exe","isEnabled":false},{"bundleIdentifier":"a.exe"},{"bundleIdentifier":"CHROME.exe"}]}"#;

    let text = saved(text, reset("chrome.exe"));

    assert_eq!(text, r#"{"appProfiles":[{"bundleIdentifier":"a.exe"}]}"#);
    let (_, loaded) = Loader::start(Files {
        settings: FileState::Text(saved(&text, reset("a.exe"))),
        profiles: Vec::new(),
    });
    assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
}

#[test]
fn a_profile_file_of_the_user_is_the_base_of_changes() {
    assert_eq!(
        action("{}", "tool.exe", &[Down, Up]).as_deref(),
        Some("Build")
    );

    let build = ActionChoice::ProfileShortcut("Build".to_owned());
    let text = saved("{}", bind("tool.exe", &[Right, Up], build));
    assert_eq!(
        action(&text, "tool.exe", &[Right, Up]).as_deref(),
        Some("Build")
    );

    let text = saved(&text, unbind("tool.exe", &[Down, Up]));
    assert_eq!(action(&text, "tool.exe", &[Down, Up]), None);
}

/// A change without an effect must not leave an entry for the app behind.
#[test]
fn an_app_gets_an_entry_only_for_a_real_change() {
    let same = SettingsChange::Bind {
        scope: Scope::App("chrome.exe".to_owned()),
        replaces: Some(gesture(&[Left, Up])),
        gesture: gesture(&[Left, Up]),
        action: NewAction::Existing(ActionChoice::ProfileShortcut("Reload".to_owned())),
    };

    assert_eq!(edit("{}", same).as_deref(), Ok("{}"));
}
