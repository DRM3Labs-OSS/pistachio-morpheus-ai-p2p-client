//! Free helpers for Morpheus model name handling.

use sha3::{Digest, Keccak256};

use super::CAPABILITY_SUFFIXES;

/// Compute keccak256 hash of a string.
pub fn keccak256(input: &str) -> [u8; 32] {
    let mut hasher = Keccak256::new();
    hasher.update(input.as_bytes());
    hasher.finalize().into()
}

/// Strip capability suffix from model name if present.
pub fn strip_capability_suffix(name: &str) -> &str {
    for suffix in CAPABILITY_SUFFIXES {
        if let Some(base) = name.strip_suffix(suffix) {
            return base;
        }
    }
    name
}

/// Get capability suffix from model name if present.
pub fn get_capability_suffix(name: &str) -> Option<&'static str> {
    CAPABILITY_SUFFIXES
        .iter()
        .find(|&suffix| name.ends_with(suffix))
        .map(|v| v as _)
}
