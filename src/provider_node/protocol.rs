//! MOR-RPC provider-side cryptographic verification and ABI encoding.
//!
//! Matches both Pistachio's client (`src/morrpc/`) and the Morpheus/Lumerin Go
//! proxy-router wire format AND Base Diamond's Solidity `ecrecover` rules:
//! - Go-compatible JSON HTML escaping (`&`, `<`, `>`) before `keccak256`
//! - secp256k1 ECDSA signer address + 65-byte uncompressed public key recovery
//! - 128-byte Base Diamond `openSession` approval encoding
//! - 224-byte Base Diamond `closeSession` receipt encoding
//! - Ethereum `v = 27 / 28` signature normalization for Solidity `ecrecover`

use alloy::primitives::{Address, U256};
use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use serde::Serialize;
use sha3::{Digest, Keccak256};
use std::str::FromStr;

use crate::error::{Error, Result};
use crate::morrpc::{
    MorRpc, SessionPromptReqUnsigned, SessionReportReqUnsigned, SessionReqUnsigned,
};

/// Recovered identity from a signed MOR-RPC request.
#[derive(Debug, Clone)]
pub struct VerifiedSigner {
    /// Lowercase `0x...` Ethereum address.
    pub address: String,
    /// Uncompressed 65-byte secp256k1 public key (`0x04...`) usable for ECIES.
    pub pubkey_hex: String,
}

/// Go-compatible JSON serialization (`&`, `<`, `>` escaped) + Keccak-256 hash.
pub fn go_compat_hash(params: &impl Serialize) -> Result<[u8; 32]> {
    let raw = serde_json::to_string(params)?;
    let go_compat = raw
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e");
    Ok(Keccak256::digest(go_compat.as_bytes()).into())
}

/// Recover both the Ethereum address and 65-byte uncompressed public key from a
/// 32-byte digest and 65-byte recoverable ECDSA signature (`r || s || v`).
pub fn recover_signer_identity(hash: &[u8; 32], sig_hex: &str) -> Result<VerifiedSigner> {
    let sig_bytes = hex::decode(sig_hex.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("verify_sig", format!("Invalid signature hex: {}", e)))?;
    if sig_bytes.len() != 65 {
        return Err(Error::sdk(
            "verify_sig",
            format!("Expected 65-byte signature, got {}", sig_bytes.len()),
        ));
    }
    let v = sig_bytes[64];
    let recid_byte = if v >= 27 { v - 27 } else { v };
    let recovery_id = RecoveryId::try_from(recid_byte)
        .map_err(|e| Error::sdk("verify_sig", format!("Invalid recovery id {}: {}", v, e)))?;
    let sig = Signature::from_slice(&sig_bytes[..64])
        .map_err(|e| Error::sdk("verify_sig", format!("Invalid ECDSA signature: {}", e)))?;
    let vk = VerifyingKey::recover_from_prehash(hash, &sig, recovery_id)
        .map_err(|e| Error::sdk("verify_sig", format!("ECDSA recovery failed: {}", e)))?;

    let point = vk.to_encoded_point(false);
    let pubkey_bytes = point.as_bytes();
    let addr_hash = Keccak256::digest(&pubkey_bytes[1..]);
    Ok(VerifiedSigner {
        address: format!("0x{}", hex::encode(&addr_hash[12..])),
        pubkey_hex: format!("0x{}", hex::encode(pubkey_bytes)),
    })
}

/// Verify a `session.request` signature and check that the signer matches `user`.
pub fn verify_session_request(
    sig_hex: &str,
    user: &str,
    key: &str,
    spend: &str,
    timestamp: u64,
    bidid: &str,
) -> Result<VerifiedSigner> {
    let unsigned = SessionReqUnsigned {
        user: user.to_string(),
        key: key.to_string(),
        spend: spend.to_string(),
        timestamp,
        bidid: bidid.to_string(),
    };
    let hash = go_compat_hash(&unsigned)?;
    let recovered = recover_signer_identity(&hash, sig_hex)?;
    if recovered.address != user.to_ascii_lowercase() {
        return Err(Error::sdk(
            "invalid_signature",
            format!(
                "Failed to authenticate signature: recovered {} != user {}",
                recovered.address, user
            ),
        ));
    }
    Ok(recovered)
}

/// Verify a `session.prompt` signature and recover the caller's address + ECIES pubkey.
pub fn verify_session_prompt(
    sig_hex: &str,
    sessionid: &str,
    message: &str,
    timestamp: u64,
) -> Result<VerifiedSigner> {
    let unsigned = SessionPromptReqUnsigned {
        sessionid: sessionid.to_string(),
        message: message.to_string(),
        timestamp,
    };
    let hash = go_compat_hash(&unsigned)?;
    recover_signer_identity(&hash, sig_hex)
}

/// Verify a `session.report` signature and recover the caller's address + pubkey.
pub fn verify_session_report(
    sig_hex: &str,
    message: &str,
    timestamp: u64,
) -> Result<VerifiedSigner> {
    let unsigned = SessionReportReqUnsigned {
        message: message.to_string(),
        timestamp,
    };
    let hash = go_compat_hash(&unsigned)?;
    recover_signer_identity(&hash, sig_hex)
}

/// Validate request timestamp (accepts either milliseconds or seconds) against
/// current wall clock with `max_skew_secs`.
pub fn verify_timestamp_skew(timestamp: u64, max_skew_secs: u64) -> Result<()> {
    if max_skew_secs == 0 {
        return Ok(());
    }
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Clients send ms (>= 10^12), older/custom clients may send seconds.
    let ts_secs = if timestamp > 10_000_000_000 {
        timestamp / 1000
    } else {
        timestamp
    };
    let diff = now_secs.abs_diff(ts_secs);
    if diff > max_skew_secs {
        return Err(Error::sdk(
            "timestamp_expired",
            format!(
                "Request timestamp skew {}s exceeds allowed {}s",
                diff, max_skew_secs
            ),
        ));
    }
    Ok(())
}

/// Compute Base Diamond's EIP-191 digest for `openSession` approval and
/// `closeSession` closeout receipt verification:
/// `keccak256("\x19Ethereum Signed Message:\n32" || keccak256(abi_bytes))`
/// (matching OpenZeppelin `MessageHashUtils.toEthSignedMessageHash(keccak256(data))`).
pub fn eth_signed_message_hash(abi_bytes: &[u8]) -> [u8; 32] {
    let inner_hash: [u8; 32] = Keccak256::digest(abi_bytes).into();
    let mut hasher = Keccak256::new();
    hasher.update(b"\x19Ethereum Signed Message:\n32");
    hasher.update(inner_hash);
    hasher.finalize().into()
}

/// Sign raw ABI-encoded bytes for Base Diamond Solidity `ecrecover` (`v = 27/28`)
/// using `EIP-191(keccak256(abi_bytes))` as verified against live Base mainnet
/// `openSession` and `closeSession` transactions.
pub fn sign_abi_for_chain(rpc: &MorRpc, abi_bytes: &[u8]) -> Result<String> {
    let inner_hash: [u8; 32] = Keccak256::digest(abi_bytes).into();
    let mut eth_prefixed = Vec::with_capacity(28 + 32);
    eth_prefixed.extend_from_slice(b"\x19Ethereum Signed Message:\n32");
    eth_prefixed.extend_from_slice(&inner_hash);
    let sig_hex = rpc.sign_raw(&eth_prefixed)?;
    let mut sig = hex::decode(sig_hex.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("sign", format!("Internal sig decode: {}", e)))?;
    if sig.len() == 65 && sig[64] < 27 {
        sig[64] += 27;
    }
    Ok(format!("0x{}", hex::encode(sig)))
}

/// Encode 128-byte Base Diamond `openSession` approval:
/// `abi.encode(bytes32 bidId, uint256 chainId, address user, uint128 timestampMs)`
pub fn encode_session_approval(
    bid_id_hex: &str,
    chain_id: u64,
    user_addr: &str,
    timestamp_ms: u64,
) -> Result<Vec<u8>> {
    let bid_bytes = hex::decode(bid_id_hex.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("encode_approval", format!("Invalid bidId hex: {}", e)))?;
    if bid_bytes.len() != 32 {
        return Err(Error::sdk(
            "encode_approval",
            format!("Expected 32-byte bidId, got {}", bid_bytes.len()),
        ));
    }
    let user = Address::from_str(user_addr)
        .map_err(|e| Error::sdk("encode_approval", format!("Invalid user address: {}", e)))?;

    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(&bid_bytes);
    out.extend_from_slice(&U256::from(chain_id).to_be_bytes::<32>());
    out.extend_from_slice(&[0u8; 12]);
    out.extend_from_slice(user.as_slice());
    out.extend_from_slice(&U256::from(timestamp_ms).to_be_bytes::<32>());
    Ok(out)
}

/// Encode 224-byte Base Diamond `closeSession` receipt:
/// `abi.encode(bytes32 sessionId, uint256 chainId, uint128 timestampMs,
///             uint32 tpsScaled1000, uint32 ttftMs, uint32 inputTokens, uint32 outputTokens)`
pub fn encode_close_report(
    session_id_hex: &str,
    chain_id: u64,
    timestamp_ms: u64,
    tps_scaled_1000: u32,
    ttft_ms: u32,
    input_tokens: u32,
    output_tokens: u32,
) -> Result<Vec<u8>> {
    let sid_bytes = hex::decode(session_id_hex.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("encode_report", format!("Invalid sessionId hex: {}", e)))?;
    if sid_bytes.len() != 32 {
        return Err(Error::sdk(
            "encode_report",
            format!("Expected 32-byte sessionId, got {}", sid_bytes.len()),
        ));
    }
    let mut out = Vec::with_capacity(224);
    out.extend_from_slice(&sid_bytes);
    out.extend_from_slice(&U256::from(chain_id).to_be_bytes::<32>());
    out.extend_from_slice(&U256::from(timestamp_ms).to_be_bytes::<32>());
    out.extend_from_slice(&U256::from(tps_scaled_1000).to_be_bytes::<32>());
    out.extend_from_slice(&U256::from(ttft_ms).to_be_bytes::<32>());
    out.extend_from_slice(&U256::from(input_tokens).to_be_bytes::<32>());
    out.extend_from_slice(&U256::from(output_tokens).to_be_bytes::<32>());
    Ok(out)
}
