//! Building blocks of the Gesto background process.

pub mod input_queue;
#[cfg(windows)]
pub mod keyboard;
#[cfg(windows)]
pub mod mouse;
#[cfg(windows)]
mod send_input;
