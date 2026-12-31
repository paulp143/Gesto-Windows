//! Checks that a setup file comes from the releases of Gesto. Windows does the arithmetic.

use std::ptr;

use gesto_core::{ReleaseVersion, signed_text};
use windows::Win32::Foundation::STATUS_SUCCESS;
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PUBLIC_P256_MAGIC,
    BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptDestroyKey, BCryptHash,
    BCryptImportKeyPair, BCryptVerifySignature,
};

/// The public key of the releases, which scripts/release checks before it signs.
const SHIPPED: &str = include_str!("../../../installer/update-key.hex");
/// Length of one coordinate of a point on the curve P-256.
const COORDINATE: usize = 32;
/// Length of a signature: the numbers r and s.
const SIGNATURE_LENGTH: usize = 2 * COORDINATE;

/// A public key for ECDSA on the curve P-256: the coordinates X and Y.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey([u8; 2 * COORDINATE]);

impl PublicKey {
    /// Reads `04`, X and Y as 130 hexadecimal digits. Blanks around them do not matter.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().as_bytes();
        let digits = digits.strip_prefix(b"04")?;
        if digits.len() != 4 * COORDINATE {
            return None;
        }
        let mut key = [0; 2 * COORDINATE];
        for (byte, pair) in key.iter_mut().zip(digits.as_chunks::<2>().0) {
            let high = char::from(pair[0]).to_digit(16)?;
            let low = char::from(pair[1]).to_digit(16)?;
            *byte = u8::try_from(high * 16 + low).ok()?;
        }
        Some(Self(key))
    }

    /// The key that this Gesto trusts.
    pub fn shipped() -> Option<Self> {
        Self::from_hex(SHIPPED)
    }

    /// The key in the form that Windows imports: kind, length of a coordinate, X and Y.
    fn blob(&self) -> Vec<u8> {
        let mut blob = BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes().to_vec();
        blob.extend_from_slice(&(COORDINATE as u32).to_le_bytes());
        blob.extend_from_slice(&self.0);
        blob
    }
}

/// The SHA-256 hash of `data`. `None` if Windows cannot compute it.
pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    // SAFETY: The handle is a constant of Windows, and both slices are live during the call.
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) };
    (status == STATUS_SUCCESS).then_some(hash)
}

/// Whether `signature` was made with the private part of `key` for the file `setup` of exactly
/// `version`. Any failure counts as no.
pub fn is_genuine(
    key: &PublicKey,
    version: ReleaseVersion,
    setup: &[u8],
    signature: &[u8],
) -> bool {
    if signature.len() != SIGNATURE_LENGTH {
        return false;
    }
    sha256(setup)
        .and_then(|hash| sha256(signed_text(version, &hash).as_bytes()))
        .is_some_and(|hash| verify(key, &hash, signature))
}

fn verify(key: &PublicKey, hash: &[u8; 32], signature: &[u8]) -> bool {
    let mut handle = BCRYPT_KEY_HANDLE(ptr::null_mut());
    // SAFETY: The algorithm handle is a constant of Windows, the blob is live during the call, and
    // `handle` receives a key that is destroyed below.
    let imported = unsafe {
        BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            &mut handle,
            &key.blob(),
            0,
        )
    };
    if imported != STATUS_SUCCESS {
        return false;
    }
    // SAFETY: The key was just imported. ECDSA needs no padding information, and both slices are
    // live during the call.
    let status = unsafe { BCryptVerifySignature(handle, None, hash, signature, BCRYPT_FLAGS(0)) };
    // SAFETY: The key was imported above and is not used afterwards.
    let _ = unsafe { BCryptDestroyKey(handle) };
    status == STATUS_SUCCESS
}
