//! OS Keychain storage for the staking wallet private key.
//!
//! On macOS, keys are stored inside the user's login Keychain via the native
//! `/usr/bin/security` tool under service `io.pistachio.wallet`, avoiding
//! plaintext private keys on disk in `~/.pistachio/config.toml`.
//! On non-macOS platforms, Pistachio falls back cleanly to `0600` config files.

#[cfg(target_os = "macos")]
const KEYCHAIN_SERVICE: &str = "io.pistachio.wallet";
#[cfg(target_os = "macos")]
const KEYCHAIN_ACCOUNT: &str = "pistachio-staking-wallet";

/// Returns `true` when native OS Keychain custody is available on this platform.
pub fn is_supported() -> bool {
    cfg!(target_os = "macos")
}

/// Store (or update) the staking wallet private key in the OS Keychain.
#[cfg(target_os = "macos")]
pub fn store_private_key(private_key: &str) -> Result<(), String> {
    let output = std::process::Command::new("/usr/bin/security")
        .args([
            "add-generic-password",
            "-U",
            "-a",
            KEYCHAIN_ACCOUNT,
            "-s",
            KEYCHAIN_SERVICE,
            "-l",
            "Pistachio Staking Wallet",
            "-w",
            private_key,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke macOS Keychain: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("macOS Keychain rejected key save: {}", stderr))
    }
}

#[cfg(not(target_os = "macos"))]
pub fn store_private_key(_private_key: &str) -> Result<(), String> {
    Err("Native OS Keychain storage is currently supported on macOS only.".to_string())
}

/// Load the staking wallet private key from the OS Keychain, if present.
#[cfg(target_os = "macos")]
pub fn load_private_key() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    let output = std::process::Command::new("/usr/bin/security")
        .args([
            "find-generic-password",
            "-a",
            KEYCHAIN_ACCOUNT,
            "-s",
            KEYCHAIN_SERVICE,
            "-w",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let key = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if key.is_empty() {
        None
    } else {
        Some(key)
    }
}

#[cfg(not(target_os = "macos"))]
pub fn load_private_key() -> Option<String> {
    None
}

/// Remove any saved staking key from the OS Keychain (no-op if absent).
#[cfg(target_os = "macos")]
pub fn delete_private_key() {
    let _ = std::process::Command::new("/usr/bin/security")
        .args([
            "delete-generic-password",
            "-a",
            KEYCHAIN_ACCOUNT,
            "-s",
            KEYCHAIN_SERVICE,
        ])
        .output();
}

#[cfg(not(target_os = "macos"))]
pub fn delete_private_key() {}
