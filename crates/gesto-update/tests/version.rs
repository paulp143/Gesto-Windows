//! The version information that `build.rs` embeds. Only Windows programs carry resources.

#![cfg(windows)]

use gesto::open_programs::program_at;

/// Without version information the name would be that of the file.
#[test]
fn the_program_describes_itself() {
    let path = std::env::current_exe().expect("the running program is known");

    let program = program_at(&path).expect("the program is there");

    assert_eq!(program.name, "Gesto Update");
}
