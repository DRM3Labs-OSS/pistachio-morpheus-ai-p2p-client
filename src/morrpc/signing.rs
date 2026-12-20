//! MOR RPC signing — struct definition, key ops, and core signing methods.

use crate::error::{Error, Result};
use k256::ecdsa::{signature::hazmat::PrehashSigner, SigningKey};
use serde::Serialize;
use sha3::{Digest, Keccak256};
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::Zeroize;

/// MOR RPC client for direct provider communication
pub struct MorRpc {
    pub(crate) private_key: SigningKey,
}

impl MorRpc {
    /// Create new MOR RPC client from private key hex
    pub fn new(private_key_hex: &str) -> Result<Self> {
        let mut key_bytes = hex::decode(private_key_hex.trim_start_matches("0x"))
            .map_err(|e| Error::sdk("invalid_key", format!("Invalid private key: {}", e)))?;

        let signing_key = SigningKey::from_bytes((&key_bytes[..]).into()).map_err(|e| {
            key_bytes.zeroize();
            Error::sdk("invalid_key", format!("Invalid private key: {}", e))
        })?;

        key_bytes.zeroize(); // Scrub intermediate key material from memory

        Ok(Self {
            private_key: signing_key,
        })
    }

    /// A fresh random key for this process only, for browse mode: no wallet is configured, so nothing this key
    /// signs may be attributable to a key anyone else can rebuild. (It replaced the scalar 1, whose address and
    /// signatures every copy of the binary shared.)
    pub fn ephemeral() -> Self {
        Self {
            private_key: SigningKey::random(&mut rand::rngs::OsRng),
        }
    }

    /// Get uncompressed public key (65 bytes) as hex
    /// Go's crypto.FromECDSAPub returns uncompressed format: 0x04 || X || Y
    pub fn public_key_hex(&self) -> String {
        let pubkey = self.private_key.verifying_key();
        let point = pubkey.to_encoded_point(false); // uncompressed (65 bytes)
        format!("0x{}", hex::encode(point.as_bytes()))
    }

    /// Get wallet address (derived from public key)
    pub fn address(&self) -> String {
        let pubkey = self.private_key.verifying_key();
        let point = pubkey.to_encoded_point(false);
        // Skip the 0x04 prefix (1 byte), hash the remaining 64 bytes
        let pubkey_bytes = &point.as_bytes()[1..];
        let hash = Keccak256::digest(pubkey_bytes);
        // Take last 20 bytes of hash
        format!("0x{}", hex::encode(&hash[12..]))
    }

    /// Sign raw bytes using Keccak256 + ECDSA with recovery
    /// Returns 65-byte signature as hex: r[32] || s[32] || v[1]
    pub fn sign_raw(&self, data: &[u8]) -> Result<String> {
        // Keccak256 hash
        let hash: [u8; 32] = Keccak256::digest(data).into();

        // ECDSA sign with recovery ID
        let (signature, recid) = self
            .private_key
            .sign_prehash(&hash)
            .map_err(|e| Error::sdk("sign", format!("Signing failed: {}", e)))?;

        // Build 65-byte signature: r || s || v
        let mut sig_bytes = [0u8; 65];
        sig_bytes[..64].copy_from_slice(&signature.to_bytes());
        sig_bytes[64] = recid.to_byte();

        Ok(format!("0x{}", hex::encode(sig_bytes)))
    }

    /// Get current timestamp in milliseconds
    pub(crate) fn timestamp_ms() -> Result<u64> {
        Ok(SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::sdk("timestamp", "System clock went backwards"))?
            .as_millis() as u64)
    }

    /// Generate signature for params (keccak256 + ECDSA with recovery ID)
    /// Returns 65-byte signature: r (32) || s (32) || v (1)
    pub(crate) fn sign(&self, params: &impl Serialize) -> Result<String> {
        // Serialize to JSON then escape &, <, > to &, <, >
        // to match Go's json.Marshal which escapes these by default for
        // HTML safety. Without this, prompts containing these characters
        // produce different bytes than Go's re-serialization, causing the
        // provider's signature verification to fail on large payloads.
        let raw = serde_json::to_string(params)?;
        let go_compat = raw
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e");
        let json = go_compat.as_bytes();
        tracing::info!("Signing JSON ({} bytes)", json.len());

        if std::env::var("PISTACHIO_DUMP_SIGNING_BYTES").is_ok() {
            let ts = Self::timestamp_ms().unwrap_or(0);
            let sign_path = format!("/tmp/pistachio_sign_{}.json", ts);
            let _ = std::fs::write(&sign_path, json);
            tracing::warn!(
                "DUMP: signing bytes ({} bytes) -> {}",
                json.len(),
                sign_path
            );
        }

        // Keccak256 hash
        let mut hasher = Keccak256::new();
        hasher.update(&json);
        let hash: [u8; 32] = hasher.finalize().into();

        // ECDSA sign with recovery ID
        let (signature, recid) = self
            .private_key
            .sign_prehash(&hash)
            .map_err(|e| Error::sdk("sign", format!("Signing failed: {}", e)))?;

        // Build 65-byte signature: r || s || v
        let mut sig_bytes = [0u8; 65];
        sig_bytes[..64].copy_from_slice(&signature.to_bytes());
        sig_bytes[64] = recid.to_byte();

        // Return as hex
        Ok(format!("0x{}", hex::encode(sig_bytes)))
    }

    /// Convert a public key (hex, 65 bytes uncompressed) to Ethereum address
    pub(crate) fn pubkey_to_address(pubkey_hex: &str) -> Result<String> {
        let pubkey_bytes = hex::decode(pubkey_hex.trim_start_matches("0x"))
            .map_err(|e| Error::sdk("pubkey_parse", format!("Invalid pubkey hex: {}", e)))?;

        if pubkey_bytes.len() != 65 {
            return Err(Error::sdk(
                "pubkey_parse",
                format!(
                    "Expected 65-byte uncompressed pubkey, got {} bytes",
                    pubkey_bytes.len()
                ),
            ));
        }

        // Skip the 0x04 prefix, hash the remaining 64 bytes
        let hash = Keccak256::digest(&pubkey_bytes[1..]);
        // Take last 20 bytes of hash
        Ok(format!("0x{}", hex::encode(&hash[12..])))
    }

    /// Recover signer address from a 32-byte hash and 65-byte signature (r, s, v)
    pub fn recover_signer(hash: &[u8; 32], signature: &[u8]) -> Result<String> {
        use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};

        if signature.len() != 65 {
            return Err(Error::sdk(
                "recover",
                format!("Expected 65-byte signature, got {} bytes", signature.len()),
            ));
        }

        // Parse r, s, v
        let r_s = &signature[..64];
        let v = signature[64];

        // Recovery ID: Ethereum uses 27/28 or 0/1
        let recid = if v >= 27 { v - 27 } else { v };
        let recovery_id = RecoveryId::try_from(recid)
            .map_err(|e| Error::sdk("recover", format!("Invalid recovery id {}: {}", v, e)))?;

        // Parse signature
        let sig = Signature::from_slice(r_s)
            .map_err(|e| Error::sdk("recover", format!("Invalid signature: {}", e)))?;

        // Recover public key
        let recovered_key = VerifyingKey::recover_from_prehash(hash, &sig, recovery_id)
            .map_err(|e| Error::sdk("recover", format!("Recovery failed: {}", e)))?;

        // Convert to address
        let point = recovered_key.to_encoded_point(false);
        let pubkey_bytes = point.as_bytes();
        let hash = Keccak256::digest(&pubkey_bytes[1..]);
        Ok(format!("0x{}", hex::encode(&hash[12..])))
    }
}

#[cfg(test)]
mod ephemeral_tests {
    use super::MorRpc;

    #[test]
    fn browse_keys_differ_and_are_never_the_scalar_one() {
        let one = MorRpc::new("0x0000000000000000000000000000000000000000000000000000000000000001")
            .unwrap();
        let a = MorRpc::ephemeral();
        let b = MorRpc::ephemeral();
        assert_ne!(a.address(), b.address());
        assert_ne!(a.address(), one.address());
        assert!(a.sign_raw(b"browse").is_ok());
    }
}
