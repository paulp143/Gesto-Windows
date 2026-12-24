//! Platform-independent core of Gesto for Windows: gesture recognition, profiles and the action model.
//!
//! This crate must not depend on Win32, perform I/O or access the network, so that it runs on every platform.

#![forbid(unsafe_code)]

mod app_key;
mod direction;
mod gesture;
mod recognizer;

pub use app_key::app_key;
pub use direction::Direction;
pub use gesture::{Gesture, GesturePoint};
pub use recognizer::{GestureRecognizer, RecognizerConfiguration};
