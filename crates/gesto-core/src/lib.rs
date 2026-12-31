//! Platform-independent core of Gesto for Windows: gesture recognition, profiles and the action model.
//!
//! This crate must not depend on Win32, perform I/O or access the network, so that it runs on every platform.

#![forbid(unsafe_code)]

mod action;
mod app_key;
mod binding_layers;
mod bindings;
mod block_rules;
mod blocked_site;
mod bundled;
mod direction;
mod engine;
mod function_menu;
mod gesture;
mod global_defaults;
mod hud;
mod json_text;
mod load_report;
mod loader;
mod pixel_rect;
mod profile;
mod profile_catalog;
mod recognizer;
mod release_feed;
mod release_notes;
mod release_version;
mod settings;
mod settings_edit;
mod settings_view;
mod shortcut;
mod start_set;
mod startup;
mod stroke_tracker;
mod stroke_trail;
mod trail_arrow;
mod trail_look;
mod trail_planner;
mod trigger;
mod tutorial;
mod update;
mod update_message;

pub use action::{BoundAction, CustomAction, GestureAction, LauncherApp, SystemFunction};
pub use app_key::app_key;
pub use bindings::ActionBindings;
pub use block_rules::{Address, BlockRules, Browser};
pub use blocked_site::{BlockedSite, SiteProblem};
pub use bundled::bundled_catalog;
pub use direction::Direction;
pub use engine::{Engine, EngineConfiguration, Outcome, Platform, PlatformError};
pub use function_menu::FunctionMenuEntry;
pub use gesture::{Gesture, GesturePoint};
pub use global_defaults::{gesto_reference_bindings, gesto_reference_quit_confirmation};
pub use hud::{GestureBinding, HudContent, HudUpdate};
pub use load_report::{LoadReport, Problem};
pub use loader::{Configuration, FileState, Files, Loaded, Loader, Rewrite};
pub use pixel_rect::PixelRect;
pub use profile::{
    ActionProfile, DecodedProfile, ProfileError, ProfileErrorReason, ProfileSection, decode_profile,
};
pub use profile_catalog::ProfileCatalog;
pub use recognizer::{GestureRecognizer, RecognizerConfiguration};
pub use release_notes::{NotesGroup, NotesGroupKind, NotesLanguage, NotesSection, ReleaseNotes};
pub use release_version::ReleaseVersion;
pub use settings::{DEFAULT_DIRECTION_TOLERANCE, DIRECTION_TOLERANCE_RANGE};
pub use settings_edit::{NewAction, Refusal, Scope, SettingsChange};
pub use settings_view::{
    ActionChoice, AppView, BlockedApp, GestureRow, RowState, SettingsView, UserShortcut,
};
pub use shortcut::{KeyCombination, ShortcutKey, ShortcutModifiers, ShortcutProblem, SpecialKey};
pub use start_set::{WindowsEffect, start_set, windows_effect, windows_shortcut};
pub use startup::{Startup, Welcome, seen_version, startup};
pub use stroke_tracker::{PointerEvent, StrokeOutcome, StrokeProgress, StrokeTracker};
pub use stroke_trail::StrokeTrail;
pub use trail_arrow::{Heading, TrailArrow};
pub use trail_look::{Rgb, TrailColor, TrailLook};
pub use trail_planner::{TrailFrame, TrailPlanner};
pub use trigger::{Trigger, TriggerButton, TriggerModifiers};
pub use tutorial::{Attempt, Exercise, Tutorial, TutorialStep};
pub use update::{
    HttpAnswer, LATEST_RELEASE_PAGE, UpdateEvent, UpdateFailure, UpdateFlow, UpdateGoal,
    UpdateRequest, UpdateResult, UpdateStep, should_announce, signed_text,
};
pub use update_message::{CONFIRM, UpdateMessage};
