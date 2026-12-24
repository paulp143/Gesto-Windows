//! Platform-independent core of Gesto for Windows: gesture recognition, profiles and the action model.
//!
//! This crate must not depend on Win32, perform I/O or access the network, so that it runs on every platform.

#![forbid(unsafe_code)]

mod action;
mod app_key;
mod bindings;
mod direction;
mod gesture;
mod global_defaults;
mod recognizer;
mod shortcut;

pub use action::{BoundAction, CustomAction, GestureAction, LauncherApp, SystemFunction};
pub use app_key::app_key;
pub use bindings::ActionBindings;
pub use direction::Direction;
pub use gesture::{Gesture, GesturePoint};
pub use global_defaults::{gesto_reference_bindings, gesto_reference_quit_confirmation};
pub use recognizer::{GestureRecognizer, RecognizerConfiguration};
pub use shortcut::{KeyCombination, ShortcutKey, ShortcutModifiers, SpecialKey};
