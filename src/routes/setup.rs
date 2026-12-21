//! Setup routes — first-run configuration from the UI.
//! Allows setting the private key without a terminal.

use axum::http::StatusCode;
use axum::Json;

/// POST /admin/api/setup/generate-wallet — generate a fresh secp256k1 staking
/// wallet locally using the OS CSPRNG. Returns the address and private key ONCE
/// so the user can back up their key before confirming & saving via
/// `POST /admin/api/setup/private-key`.
pub async fn generate_wallet() -> Json<serde_json::Value> {
    let signing_key = k256::ecdsa::SigningKey::random(&mut rand::rngs::OsRng);
    let key_bytes = signing_key.to_bytes();
    let private_key = format!("0x{}", hex::encode(key_bytes));
    let address = derive_address(&private_key).unwrap_or_default();
    Json(serde_json::json!({
        "address": address,
        "privateKey": private_key,
        "keychainSupported": crate::wallet_keychain::is_supported(),
    }))
}

/// POST /admin/api/setup/private-key — save wallet private key to macOS Keychain
/// (when `storage: "keychain"`) or `~/.pistachio/config.toml` (`0600`).
pub async fn set_private_key(
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let storage_mode = body
        .get("storage")
        .and_then(|v| v.as_str())
        .unwrap_or("config");
    let key = body
        .get("key")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    // Validate key format — private key is 32 bytes = 64 hex chars
    let key_clean = key.strip_prefix("0x").unwrap_or(&key);
    if key_clean.len() == 40 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "That looks like a wallet address (40 chars), not a private key. Your private key is 64 hex characters. Export it from MetaMask: Settings → Security → Export Private Key."
            })),
        ));
    }
    if key_clean.len() != 64 || hex::decode(key_clean).is_err() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Invalid private key. Expected 64 hex characters, got {}. Export from MetaMask: Settings → Security → Export Private Key.", key_clean.len())
            })),
        ));
    }

    let key_with_prefix = if key.starts_with("0x") {
        key.clone()
    } else {
        format!("0x{}", key)
    };

    // Derive wallet address from the key
    let wallet_address = match derive_address(&key_with_prefix) {
        Some(addr) => addr,
        None => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": "Could not derive wallet address from key."
                })),
            ));
        }
    };

    // Persist either in OS Keychain (macOS) or local 0600 config.toml
    let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let config_dir = home.join(".pistachio");
    let config_path = config_dir.join("config.toml");

    if let Err(e) = std::fs::create_dir_all(&config_dir) {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(
                serde_json::json!({ "error": format!("Failed to create config directory: {}", e) }),
            ),
        ));
    }

    let (stored_in, config_content) =
        if storage_mode == "keychain" && crate::wallet_keychain::is_supported() {
            if let Err(e) = crate::wallet_keychain::store_private_key(&key_with_prefix) {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": e })),
                ));
            }
            (
                "keychain",
                format!(
                    "key_storage = \"keychain\"\nwallet_address = \"{}\"\n",
                    wallet_address
                ),
            )
        } else {
            ("config", format!("private_key = \"{}\"\n", key_with_prefix))
        };

    if let Err(e) = std::fs::write(&config_path, &config_content) {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Failed to write config: {}", e) })),
        ));
    }

    // Set restrictive permissions (Unix only)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&config_path, std::fs::Permissions::from_mode(0o600));
    }

    tracing::info!(
        "Private key saved (storage={}, config={}), wallet: {}",
        stored_in,
        config_path.display(),
        wallet_address
    );

    Ok(Json(serde_json::json!({
        "success": true,
        "wallet": wallet_address,
        "storage": stored_in,
        "configPath": config_path.display().to_string(),
        "message": "Private key saved. Restart Pistachio to connect."
    })))
}

/// Derive Ethereum address from a hex private key.
/// POST /admin/api/setup/clear-wallet — delete config file and reset to setup mode
pub async fn clear_wallet() -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)>
{
    let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let config_path = home.join(".pistachio").join("config.toml");

    crate::wallet_keychain::delete_private_key();

    if config_path.exists() {
        if let Err(e) = std::fs::remove_file(&config_path) {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Failed to delete config: {}", e) })),
            ));
        }
    }

    tracing::info!(
        "Wallet cleared — config deleted at {}",
        config_path.display()
    );

    Ok(Json(serde_json::json!({
        "success": true,
        "message": "Wallet cleared. Restart Pistachio to return to setup."
    })))
}

/// POST /admin/api/setup/reload — restart the server process.
/// Used after setting a private key or claiming a pass so the server
/// re-initializes from scratch with the new config.
///
/// Exits the process (the user restarts manually or the shell script loops).
/// The port auto-recovery in serve::run() handles any stale port bindings on
/// restart.
pub async fn reload() -> Json<serde_json::Value> {
    tracing::info!("Reload requested. Relaunching process.");
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let exe = std::env::current_exe().unwrap_or_default();
        let args: Vec<String> = std::env::args().skip(1).collect();
        tracing::info!("Relaunching: {:?} {:?}", exe, args);
        match std::process::Command::new(&exe).args(&args).spawn() {
            Ok(_) => {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                std::process::exit(0);
            }
            Err(e) => {
                tracing::error!("Failed to relaunch: {e}. Exiting — user must reopen manually.");
                std::process::exit(0);
            }
        }
    });
    Json(serde_json::json!({
        "success": true,
        "message": "Restarting..."
    }))
}

/// GET /admin/api/setup/diagnostic — version, wallet, status for troubleshooting
pub async fn diagnostic() -> Json<serde_json::Value> {
    let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let config_path = home.join(".pistachio").join("config.toml");
    let has_config = config_path.exists();

    // Read wallet address from config (don't expose the private key)
    let wallet = if has_config {
        std::fs::read_to_string(&config_path)
            .ok()
            .and_then(|contents| {
                // Simple parse — find private_key = "0x..." line
                for line in contents.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("private_key") {
                        if let Some(key) = trimmed.split('"').nth(1) {
                            return derive_address(key);
                        }
                    }
                }
                None
            })
    } else {
        None
    };

    Json(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "configPath": config_path.display().to_string(),
        "hasConfig": has_config,
        "wallet": wallet,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    }))
}

/// Derive Ethereum address from a hex private key.
fn derive_address(key_hex: &str) -> Option<String> {
    let key_bytes = hex::decode(key_hex.strip_prefix("0x").unwrap_or(key_hex)).ok()?;
    if key_bytes.len() != 32 {
        return None;
    }

    // Use k256 to derive the public key, then keccak256 the uncompressed point
    use k256::ecdsa::SigningKey;

    let signing_key = SigningKey::from_bytes((&key_bytes[..]).into()).ok()?;
    let verifying_key = signing_key.verifying_key();
    let public_key = verifying_key.to_encoded_point(false);
    let pub_bytes = &public_key.as_bytes()[1..]; // skip the 0x04 prefix

    // keccak256 of the public key bytes, take last 20 bytes
    use sha3::{Digest, Keccak256};
    let hash = Keccak256::digest(pub_bytes);
    let addr_bytes = &hash[12..];
    Some(format!("0x{}", hex::encode(addr_bytes)))
}
