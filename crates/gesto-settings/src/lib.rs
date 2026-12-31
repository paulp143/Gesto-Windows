//! The settings window of Gesto. It is a program of its own, so that the background process stays
//! small, and it runs only while the window is open.

#![forbid(unsafe_code)]

#[cfg(windows)]
pub mod app;
pub mod draft;
#[cfg(windows)]
pub mod gesture_cards;
#[cfg(windows)]
pub mod gesture_editor;
pub mod glyph;
pub mod glyph_path;
pub mod icon_file;
pub mod motion;
#[cfg(windows)]
pub mod news_view;
#[cfg(windows)]
pub mod panes;
#[cfg(windows)]
pub mod practice_field;
#[cfg(windows)]
pub mod program_picker;
#[cfg(windows)]
pub mod recorder;
pub mod request;
pub mod search;
pub mod settle;
#[cfg(windows)]
pub mod store;
#[cfg(windows)]
pub mod style;
pub mod texts;
pub mod trigger_choice;
#[cfg(windows)]
pub mod tutorial_view;
pub mod update_status;
#[cfg(windows)]
pub mod widgets;
