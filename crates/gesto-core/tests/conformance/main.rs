//! Conformance of `gesto-core` with the Gesto reference repository.
//!
//! All integration tests share this one crate, so helpers in `support` are compiled once and every
//! one of them must be used by some test.

mod bindings_snapshot;
mod profile_fixtures;
mod profile_snapshot;
mod recognizer_fixtures;
mod reference;
mod settings_fixtures;
mod support;
mod trail_fixtures;
