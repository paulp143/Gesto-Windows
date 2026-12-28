//! Pausing in the middle of a stroke. A test program of its own, because the hook hands events to
//! the one static queue, which other tests that install the hook would disturb.

#![cfg(windows)]

use std::thread;

use gesto::daemon::INPUT;
use gesto::hook::MouseHook;
use gesto::input_queue::{MouseEvent, Phase, Verdict};
use gesto::modifiers::HeldModifiers;
use gesto_core::TriggerButton;

/// Only called while no hook is installed, so that this thread stands in for the hook thread.
fn offer(phase: Phase) -> Verdict {
    match phase {
        Phase::Down => INPUT.offer(
            MouseEvent::Press(TriggerButton::Right),
            0,
            0,
            HeldModifiers::default,
        ),
        Phase::Up => INPUT.offer(
            MouseEvent::Release(TriggerButton::Right),
            0,
            0,
            HeldModifiers::default,
        ),
        Phase::Move => INPUT.offer(MouseEvent::Move, 0, 0, HeldModifiers::default),
        Phase::Cancel => {
            INPUT.damage();
            Verdict::Pass
        }
    }
}

/// What recognition receives, without the movement of a real mouse.
fn received() -> Vec<Phase> {
    let mut phases = Vec::new();
    INPUT.drain(|event| phases.push(event.phase));
    phases.retain(|phase| *phase != Phase::Move);
    phases
}

#[test]
fn removing_the_hook_cancels_an_open_stroke_and_spares_the_next() {
    INPUT.attach(thread::current());
    assert_eq!(offer(Phase::Down), Verdict::Swallow);

    drop(MouseHook::install().expect("the hook installs"));

    assert_eq!(received(), [Phase::Down, Phase::Cancel]);
    assert_eq!(offer(Phase::Up), Verdict::Pass);

    drop(MouseHook::install().expect("the hook installs again"));

    assert_eq!(offer(Phase::Down), Verdict::Swallow);
    assert_eq!(offer(Phase::Up), Verdict::Swallow);
    assert_eq!(received(), [Phase::Down, Phase::Up]);
}
