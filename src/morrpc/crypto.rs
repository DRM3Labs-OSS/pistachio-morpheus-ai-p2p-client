//! ECIES encryption/decryption for MOR RPC protocol.

use crate::error::{Error, Result};
use k256::ecdsa::SigningKey;

use super::MorRpc;

impl MorRpc {
    /// NIST SP 800-56 Concatenation KDF (as used by go-ethereum ecies)
    pub(crate) fn concat_kdf(z: &[u8], s1: &[u8], kd_len: usize) -> Vec<u8> {
        use sha2::{Digest as Sha2Digest, Sha256};

        let mut result = Vec::with_capacity(kd_len);
        let mut counter: u32 = 1;

        while result.len() < kd_len {
            let mut hasher = Sha256::new();
            hasher.update(counter.to_be_bytes());
            hasher.update(z);
            hasher.update(s1);
            result.extend_from_slice(&hasher.finalize());
            counter += 1;
        }

        result.truncate(kd_len);
        result
    }

    /// Decrypt ECIES-encrypted message from provider
    /// go-ethereum format: ephemeral_pubkey (65) || IV (16) || ciphertext || MAC (32)
    pub fn decrypt(&self, encrypted_hex: &str) -> Result<Vec<u8>> {
        use aes::cipher::{KeyIvInit, StreamCipher};
        use hmac::{Hmac, Mac};
        use sha2::{Digest as Sha2Digest, Sha256};

        type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;
        type HmacSha256 = Hmac<Sha256>;

        // Parse hex (strip 0x prefix if present)
        let encrypted = hex::decode(encrypted_hex.trim_start_matches("0x"))
            .map_err(|e| Error::sdk("decrypt", format!("Invalid hex: {}", e)))?;

        // Check if provider returned plain JSON instead of ECIES (error responses)
        if let Ok(text) = std::str::from_utf8(&encrypted) {
            let trimmed = text.trim();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                return Ok(encrypted);
            }
        }

        // Valid ECIES starts with 0x04 (uncompressed EC point)
        if encrypted.len() >= 65 && encrypted[0] != 0x04 {
            return Err(Error::sdk(
                "decrypt",
                format!(
                    "Provider returned non-ECIES data (prefix byte: 0x{:02x}, len: {}). Likely an error response.",
                    encrypted[0],
                    encrypted.len()
                ),
            ));
        }

        // Minimum size: 65 (pubkey) + 16 (IV) + 32 (MAC) + 1 (min ciphertext)
        if encrypted.len() < 65 + 16 + 32 + 1 {
            return Err(Error::sdk("decrypt", "Encrypted data too short"));
        }

        // Parse components
        let ephemeral_pubkey = k256::PublicKey::from_sec1_bytes(&encrypted[..65])
            .map_err(|e| Error::sdk("decrypt", format!("Invalid ephemeral pubkey: {}", e)))?;
        let iv = &encrypted[65..81];
        let ciphertext = &encrypted[81..encrypted.len() - 32];
        let msg_mac = &encrypted[encrypted.len() - 32..];

        // ECDH to derive shared secret (X coordinate only)
        let shared_secret = k256::ecdh::diffie_hellman(
            self.private_key.as_nonzero_scalar(),
            ephemeral_pubkey.as_affine(),
        );

        // NIST SP 800-56 Concatenation KDF (no s1 param)
        // Need 32 bytes: 16 for AES key + 16 for MAC key input
        let derived = Self::concat_kdf(shared_secret.raw_secret_bytes(), &[], 32);

        // Split derived key
        let enc_key: [u8; 16] = derived[..16].try_into().map_err(|_| {
            Error::sdk(
                "decrypt_key_derivation",
                "Failed to derive decryption key slice",
            )
        })?;
        let mac_key_seed: [u8; 16] = derived[16..32].try_into().map_err(|_| {
            Error::sdk(
                "decrypt_key_derivation",
                "Failed to derive decryption key slice",
            )
        })?;

        // MAC key = SHA-256(mac_key_seed)
        let mut mac_key_hasher = Sha256::new();
        mac_key_hasher.update(mac_key_seed);
        let mac_key = mac_key_hasher.finalize();

        // Verify HMAC over IV + ciphertext (go-ethereum calls this "em").
        // go-ethereum ecies.go: messageTag() = HMAC(Km, em, s2) where em = IV || ciphertext.
        // s1 and s2 are nil in Morpheus (ecies.Encrypt(rand, pk, data, nil, nil)).
        let mut mac = HmacSha256::new_from_slice(&mac_key)
            .map_err(|_| Error::sdk("decrypt", "Invalid HMAC key length"))?;
        mac.update(iv);
        mac.update(ciphertext);
        mac.verify_slice(msg_mac)
            .map_err(|_| Error::sdk("decrypt", "HMAC verification failed"))?;

        // Decrypt using AES-128-CTR
        let mut plaintext = ciphertext.to_vec();
        let mut cipher = Aes128Ctr::new(&enc_key.into(), iv.into());
        cipher.apply_keystream(&mut plaintext);

        Ok(plaintext)
    }

    /// Encrypt message using ECIES with recipient's public key
    /// go-ethereum format: ephemeral_pubkey (65) || IV (16) || ciphertext || MAC (32)
    pub fn encrypt(&self, plaintext: &[u8], recipient_pubkey_hex: &str) -> Result<String> {
        use aes::cipher::{KeyIvInit, StreamCipher};
        use hmac::{Hmac, Mac};
        use rand::RngCore;
        use sha2::{Digest as Sha2Digest, Sha256};

        type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;
        type HmacSha256 = Hmac<Sha256>;

        // Parse recipient's public key
        let recipient_pubkey_bytes = hex::decode(recipient_pubkey_hex.trim_start_matches("0x"))
            .map_err(|e| Error::sdk("encrypt", format!("Invalid pubkey hex: {}", e)))?;
        let recipient_pubkey = k256::PublicKey::from_sec1_bytes(&recipient_pubkey_bytes)
            .map_err(|e| Error::sdk("encrypt", format!("Invalid recipient pubkey: {}", e)))?;

        // Generate ephemeral key pair
        let ephemeral_secret = k256::SecretKey::random(&mut rand::thread_rng());
        let ephemeral_signing = SigningKey::from(&ephemeral_secret);
        let ephemeral_pubkey = ephemeral_signing.verifying_key();
        let ephemeral_pubkey_bytes = ephemeral_pubkey.to_encoded_point(false);

        // ECDH to derive shared secret
        let shared_secret = k256::ecdh::diffie_hellman(
            ephemeral_secret.to_nonzero_scalar(),
            recipient_pubkey.as_affine(),
        );

        // NIST SP 800-56 Concatenation KDF (no s1 param)
        let derived = Self::concat_kdf(shared_secret.raw_secret_bytes(), &[], 32);

        // Split derived key
        let enc_key: [u8; 16] = derived[..16].try_into().map_err(|_| {
            Error::sdk(
                "encrypt_key_derivation",
                "Failed to derive encryption key slice",
            )
        })?;
        let mac_key_seed: [u8; 16] = derived[16..32].try_into().map_err(|_| {
            Error::sdk(
                "encrypt_key_derivation",
                "Failed to derive encryption key slice",
            )
        })?;

        // MAC key = SHA-256(mac_key_seed)
        let mut mac_key_hasher = Sha256::new();
        mac_key_hasher.update(mac_key_seed);
        let mac_key = mac_key_hasher.finalize();

        // Generate random IV
        let mut iv = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut iv);

        // Encrypt using AES-128-CTR
        let mut ciphertext = plaintext.to_vec();
        let mut cipher = Aes128Ctr::new(&enc_key.into(), (&iv).into());
        cipher.apply_keystream(&mut ciphertext);

        // Compute HMAC over IV + ciphertext
        let mut mac = HmacSha256::new_from_slice(&mac_key)
            .map_err(|_| Error::sdk("encrypt", "Invalid HMAC key length"))?;
        mac.update(&iv);
        mac.update(&ciphertext);
        let mac_result = mac.finalize().into_bytes();

        // Assemble: ephemeral_pubkey (65) || IV (16) || ciphertext || MAC (32)
        let mut result = Vec::with_capacity(65 + 16 + ciphertext.len() + 32);
        result.extend_from_slice(ephemeral_pubkey_bytes.as_bytes());
        result.extend_from_slice(&iv);
        result.extend_from_slice(&ciphertext);
        result.extend_from_slice(&mac_result);

        // No 0x prefix - just raw hex
        Ok(hex::encode(result))
    }
}
