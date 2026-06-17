//! Update install backends: direct binary self-swap and Homebrew upgrade.

use std::path::PathBuf;
use std::time::Duration;

use super::update::{InstallMethod, InstallResult, RELEASE_CHANNEL};

/// Self-update for curl-installed binaries.
///
/// Steps:
///   1. Resolve latest tag from the release channel (`RELEASE_CHANNEL`)
///      GitHub releases.
///   2. Pick the asset matching the current OS+arch.
///   3. Download to `<binary_path>.new`, fsync.
///   4. Verify SHA-256 against the published `.sha256` file.
///   5. Atomically rename `.new` over the current binary path.
///   6. Return — the caller is expected to restart `pistachio serve`. We
///      cannot relaunch from inside the running process cleanly because
///      Axum holds open sockets and an in-process exec would orphan them.
///
/// macOS gotcha: we don't carry an Apple Developer cert, so the new
/// binary will trigger Gatekeeper if launched via Finder. Curl-install
/// users are running `pistachio serve` from a terminal, where `xattr -d
/// com.apple.quarantine` isn't applied because the file came over plain
/// HTTP not a browser download. So no quarantine bit gets set. Documented
/// here so future-me knows why we don't strip xattrs.
pub(super) async fn run_direct_self_update(binary_path: Option<PathBuf>) -> Result<InstallResult, String> {
    let path = binary_path.ok_or_else(|| "could not resolve current binary path".to_string())?;

    let (os, arch) = detect_platform()?;
    let asset_name = format!("pistachio-{os}-{arch}");

    let client = reqwest::Client::builder()
        .user_agent("pistachio-self-update")
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("http client build failed: {e}"))?;

    // Resolve latest tag from the release channel's GitHub releases.
    let releases: serde_json::Value = client
        .get(format!(
            "https://api.github.com/repos/{RELEASE_CHANNEL}/releases?per_page=10"
        ))
        .send()
        .await
        .map_err(|e| format!("releases fetch failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("releases parse failed: {e}"))?;
    let latest_tag = releases
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .filter_map(|r| r.get("tag_name").and_then(|t| t.as_str()))
                .find(|t| t.starts_with("pistachio-v"))
                .map(String::from)
        })
        .ok_or_else(|| "no pistachio-v* release found".to_string())?;

    let base =
        format!("https://github.com/{RELEASE_CHANNEL}/releases/download/{latest_tag}");
    let bin_url = format!("{base}/{asset_name}");
    let sha_url = format!("{base}/{asset_name}.sha256");

    // Fetch expected sha256 first — small, cheap, lets us bail before
    // burning bandwidth on the binary if the asset is missing.
    let sha_text = client
        .get(&sha_url)
        .send()
        .await
        .map_err(|e| format!("sha256 fetch failed: {e}"))?
        .text()
        .await
        .map_err(|e| format!("sha256 read failed: {e}"))?;
    let expected_sha = sha_text
        .split_whitespace()
        .next()
        .ok_or_else(|| "sha256 file empty".to_string())?
        .to_lowercase();

    // Download binary to a sibling temp file. Same filesystem so the
    // final rename is atomic and crash-safe.
    let bytes = client
        .get(&bin_url)
        .send()
        .await
        .map_err(|e| format!("binary fetch failed: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("binary read failed: {e}"))?;

    use sha2::{Digest, Sha256};
    let actual_sha = format!("{:x}", Sha256::digest(&bytes));
    if actual_sha != expected_sha {
        return Err(format!(
            "sha256 mismatch (expected {expected_sha}, got {actual_sha}) — refusing to install"
        ));
    }

    let new_path = path.with_extension("new");
    std::fs::write(&new_path, &bytes).map_err(|e| format!("write tmp failed: {e}"))?;

    // chmod +x so the replacement is executable before the rename.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&new_path)
            .map_err(|e| format!("stat tmp failed: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&new_path, perms).map_err(|e| format!("chmod tmp failed: {e}"))?;
    }

    // Atomic swap. macOS + Linux both support overwriting a running
    // executable via rename — the kernel keeps the old inode alive for
    // the running process; the new inode wins for any fresh exec.
    std::fs::rename(&new_path, &path).map_err(|e| format!("rename failed: {e}"))?;

    Ok(InstallResult {
        method: InstallMethod::Direct,
        stdout: format!(
            "Installed {asset_name} from {latest_tag}.\nVerified sha256: {expected_sha}.\nRestart 'pistachio serve' to run the new version."
        ),
        stderr: String::new(),
        restart_required: true,
    })
}

/// Map (env::consts::OS, env::consts::ARCH) onto the asset naming the
/// release uses: pistachio-{darwin|linux}-{arm64|amd64}.
pub(super) fn detect_platform() -> Result<(&'static str, &'static str), String> {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        "linux" => "linux",
        other => return Err(format!("unsupported OS for self-update: {other}")),
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => return Err(format!("unsupported arch for self-update: {other}")),
    };
    Ok((os, arch))
}

pub(super) async fn run_brew_upgrade() -> Result<InstallResult, String> {
    // Some shells configure brew via environment files we don't get here.
    // Use absolute paths so we don't depend on PATH ordering.
    let candidates = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew", "brew"];
    let brew = candidates
        .iter()
        .find(|p| std::path::Path::new(p).exists() || **p == "brew")
        .copied()
        .ok_or_else(|| "brew not found on this system".to_string())?;

    // Cap the upgrade so a hung brew doesn't pin a server worker forever.
    // 5 minutes is generous for a single formula upgrade.
    let output = tokio::time::timeout(
        Duration::from_secs(300),
        tokio::process::Command::new(brew)
            .args(["upgrade", "--cask", "pistachio-desktop"])
            .output(),
    )
    .await
    .map_err(|_| "brew upgrade timed out after 5 minutes".to_string())?
    .map_err(|e| format!("failed to spawn brew: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        return Err(format!(
            "brew upgrade exited with status {}: {}",
            output.status,
            stderr.trim()
        ));
    }

    Ok(InstallResult {
        method: InstallMethod::Brew,
        stdout,
        stderr,
        restart_required: true,
    })
}
