//! The settings window of Gesto. It is a program of its own, so that the background process stays
//! small, and it runs only while the window is open.

#![forbid(unsafe_code)]

#[cfg(windows)]
pub mod app;
pub mod draft;
pub mod glyph;
pub mod icon_file;
#[cfg(windows)]
pub mod panes;
pub mod ready;
pub mod request;
#[cfg(windows)]
pub mod sample;
pub mod search;
pub mod settle;
#[cfg(windows)]
pub mod style;
pub mod texts;
pub mod trigger_choice;
#[cfg(windows)]
pub mod widgets;
