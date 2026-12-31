//! Checks signatures that OpenSSL made, the way the release does.

#![cfg(windows)]

use gesto_core::ReleaseVersion;
use gesto_update::signature::{PublicKey, is_genuine, sha256};

const SETUP: &[u8] = include_bytes!("vectors/setup.bin");
const SIGNATURE: &[u8] = include_bytes!("vectors/setup.sig");
const VERSION: ReleaseVersion = ReleaseVersion::new(1, 2, 3);

fn key() -> PublicKey {
    PublicKey::from_hex(include_str!("vectors/key.hex")).expect("the test key is valid")
}

#[test]
fn a_signature_from_openssl_is_genuine() {
    assert!(is_genuine(&key(), VERSION, SETUP, SIGNATURE));
}

#[test]
fn a_changed_file_is_not_genuine() {
    let mut changed = SETUP.to_vec();
    changed[0] ^= 1;

    assert!(!is_genuine(&key(), VERSION, &changed, SIGNATURE));
    assert!(!is_genuine(&key(), VERSION, &SETUP[1..], SIGNATURE));
    assert!(!is_genuine(&key(), VERSION, b"", SIGNATURE));
}

#[test]
fn a_genuine_file_does_not_pass_for_another_version() {
    let other = ReleaseVersion::new(1, 2, 4);

    assert!(!is_genuine(&key(), other, SETUP, SIGNATURE));
}

#[test]
fn a_changed_or_cut_signature_is_not_genuine() {
    let mut changed = SIGNATURE.to_vec();
    changed[40] ^= 1;

    assert!(!is_genuine(&key(), VERSION, SETUP, &changed));
    assert!(!is_genuine(&key(), VERSION, SETUP, &SIGNATURE[..63]));
    assert!(!is_genuine(&key(), VERSION, SETUP, &[0; 64]));
    assert!(!is_genuine(&key(), VERSION, SETUP, b""));
}

#[test]
fn the_key_of_the_releases_is_another_one_and_usable() {
    let shipped = PublicKey::shipped().expect("installer/update-key.hex is valid");

    assert!(!is_genuine(&shipped, VERSION, SETUP, SIGNATURE));
}

#[test]
fn a_key_has_the_uncompressed_form() {
    let good = include_str!("vectors/key.hex").trim();

    assert!(PublicKey::from_hex(good).is_some());
    assert!(PublicKey::from_hex(&good.to_uppercase()).is_some());
    assert!(PublicKey::from_hex("").is_none());
    assert!(PublicKey::from_hex(&good[2..]).is_none());
    assert!(PublicKey::from_hex(&good.replacen("04", "02", 1)).is_none());
    assert!(PublicKey::from_hex(&format!("{}zz", &good[..128])).is_none());
    assert!(PublicKey::from_hex(&"ä".repeat(65)).is_none());
}

#[test]
fn the_hash_is_the_known_one() {
    let hash = sha256(b"abc").expect("Windows can hash");

    assert_eq!(hash[..4], [0xBA, 0x78, 0x16, 0xBF]);
    assert_eq!(hash[28..], [0xF2, 0x00, 0x15, 0xAD]);
}
