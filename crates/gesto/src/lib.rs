//! Building blocks of the Gesto background process.

#[cfg(windows)]
pub mod accent_color;
pub mod action_texts;
#[cfg(windows)]
pub mod address_bar;
#[cfg(windows)]
pub mod autostart;
#[cfg(windows)]
pub mod clipboard;
#[cfg(windows)]
pub mod daemon;
#[cfg(windows)]
pub mod display;
#[cfg(windows)]
pub mod elevation;
#[cfg(windows)]
pub mod file_dialog;
#[cfg(windows)]
pub mod folder_watch;
#[cfg(windows)]
pub mod foreground;
#[cfg(windows)]
pub mod foreground_watch;
#[cfg(windows)]
pub mod gesto_process;
#[cfg(windows)]
pub mod hook;
#[cfg(windows)]
pub mod hud_canvas;
pub mod hud_layout;
#[cfg(windows)]
pub mod hud_overlay;
pub mod hud_text;
pub mod input_queue;
#[cfg(windows)]
pub mod installation;
#[cfg(windows)]
pub mod keyboard;
#[cfg(windows)]
pub mod layered_window;
#[cfg(windows)]
pub mod message_box;
pub mod modifiers;
#[cfg(windows)]
pub mod mouse;
#[cfg(windows)]
pub mod open_programs;
#[cfg(windows)]
pub mod page_request;
pub mod pause;
#[cfg(windows)]
pub mod practice;
#[cfg(windows)]
pub mod private_file;
pub mod retry;
#[cfg(windows)]
mod send_input;
#[cfg(windows)]
pub mod settings_folder;
#[cfg(windows)]
pub mod settings_process;
#[cfg(windows)]
pub mod settings_watch;
#[cfg(windows)]
pub mod single_instance;
pub mod site_gate;
#[cfg(windows)]
pub mod site_watch;
pub mod start_check;
pub mod start_page;
#[cfg(windows)]
pub mod surface;
#[cfg(windows)]
pub mod theme;
#[cfg(windows)]
pub mod trail_canvas;
#[cfg(windows)]
pub mod trail_mailbox;
#[cfg(windows)]
pub mod trail_overlay;
#[cfg(windows)]
pub mod tray;
pub mod tray_menu;
#[cfg(windows)]
pub mod ui_language;
pub mod update_helper;
#[cfg(windows)]
pub mod web_page;
