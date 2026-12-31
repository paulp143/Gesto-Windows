//! Starts the finished program. On a fresh machine the update check is off, so nothing here uses
//! the network.

#![cfg(windows)]

use std::io::Read;
use std::process::{Command, Stdio};

/// What the program says to `arguments` while its input stays open.
fn answer_to(arguments: &[&str]) -> (String, bool) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_gesto-update"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the program starts");
    // Closing it would end the program.
    let input = child.stdin.take();
    let mut said = String::new();
    child
        .stdout
        .take()
        .expect("the output is a pipe")
        .read_to_string(&mut said)
        .expect("the output is text");
    let status = child.wait().expect("the program ends");
    drop(input);
    (said, status.success())
}

#[test]
fn an_installation_does_nothing_while_the_check_is_off() {
    assert_eq!(
        answer_to(&["install", "999.0.0"]),
        ("result off\n".to_owned(), true)
    );
}

#[test]
fn unknown_arguments_are_refused() {
    for arguments in [&[][..], &["install"], &["install", "x"], &["remove"]] {
        assert_eq!(
            answer_to(arguments),
            (String::new(), false),
            "{arguments:?}"
        );
    }
}
