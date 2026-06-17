//! Self-update routes for the local Pistachio CLI.
//!
//! These power the "Install & Restart" button in the React UI when the user
//! is NOT running inside the Tauri desktop app (Tauri has its own updater
//! plugin — see `desktop/src-tauri` and `ui/src/lib/tauriUpdater.ts`).
//!
//! Detection strategy:
//!   - exe path contains `/Contents/MacOS/` → `Tauri` (frontend should
//!     use Tauri's updater, never hit /install here)
//!   - canonical path contains `/Cellar/`   → `Brew` (spawn `brew upgrade`)
//!   - otherwise                            → `Direct` (offer manual curl
//!     command for now; binary self-swap is a follow-up)
//!
//! Routes mounted in `serve.rs`:
//!   GET  /admin/api/update/context  — what install method, what to do
//!   POST /admin/api/update/install  — perform the update (brew only today)

use axum::http::StatusCode;
use axum::Json;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InstallMethod {
    /// Bundled inside the Pistachio.app (Tauri). Frontend handles updates.
    Tauri,
    /// Installed via Homebrew. Server can spawn `brew upgrade`.
    Brew,
    /// Installed via curl install.sh or direct binary download. No
    /// in-server install path yet — UI shows the manual command.
    Direct,
    /// Couldn't determine.
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct UpdateContext {
    pub method: InstallMethod,
    pub binary_path: Option<String>,
    pub current_version: &'static str,
    /// Whether `POST /admin/api/update/install` will do anything useful.
    pub supports_in_app_install: bool,
    /// User-facing one-liner for manual install (always available as
    /// fallback). Tailored to the detected method.
    pub manual_command: String,
}

/// The GitHub `owner/repo` that publishes Pistachio release binaries.
///
/// TO FORK: change this one constant. Every release/update code path reads it,
/// so a fork can point at its own channel by editing this single line. This is
/// DRM3's release channel today and would move to a Morpheus-community channel
/// over time. See `docs/FORKING.md`.
pub const RELEASE_CHANNEL: &str = "drm3labs/drm3-releases";

const MANUAL_BUILD: &str = "cargo build --release  # then run ./target/release/pistachio";

fn detect_install_method() -> (InstallMethod, Option<PathBuf>) {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return (InstallMethod::Unknown, None),
    };
    let canonical = std::fs::canonicalize(&exe).unwrap_or_else(|_| exe.clone());
    let canon_str = canonical.to_string_lossy();

    // Tauri detection: only if the Tauri desktop binary is running (not the
    // CLI symlinked from the .app bundle). The desktop binary is named
    // "pistachio-desktop", the CLI is "pistachio".
    let exe_name = exe.file_name().unwrap_or_default().to_string_lossy();
    if exe_name.contains("pistachio-desktop") {
        return (InstallMethod::Tauri, Some(exe));
    }

    // Cask or formula installed via Homebrew
    if canon_str.contains("/Cellar/")
        || canon_str.contains("/Caskroom/")
        || canon_str.contains("/Applications/Pistachio.app/")
    {
        return (InstallMethod::Brew, Some(canonical));
    }

    (InstallMethod::Direct, Some(exe))
}

/// GET /admin/api/update/context
pub async fn get_context() -> Json<UpdateContext> {
    let (method, path) = detect_install_method();
    let supports_in_app_install = matches!(method, InstallMethod::Brew | InstallMethod::Direct);
    // OSS reality: distribution is build-from-source or a release-channel
    // binary. The Direct path can still self-swap a release binary in place.
    let manual_command = MANUAL_BUILD.to_string();
    Json(UpdateContext {
        method,
        binary_path: path.map(|p| p.to_string_lossy().to_string()),
        current_version: env!("CARGO_PKG_VERSION"),
        supports_in_app_install,
        manual_command,
    })
}

#[derive(Debug, Serialize)]
pub struct InstallResult {
    pub method: InstallMethod,
    pub stdout: String,
    pub stderr: String,
    /// True if the user must restart Pistachio for the new version to take effect.
    pub restart_required: bool,
}

/// POST /admin/api/update/install
///
/// For Brew installs: spawns `brew upgrade pistachio` and returns the output.
/// For everything else: returns 422 with the manual command in the body so
/// the UI can surface it directly.
pub async fn install_update() -> Result<Json<InstallResult>, (StatusCode, Json<serde_json::Value>)>
{
    let (method, _path) = detect_install_method();

    match method {
        InstallMethod::Brew => super::update_install::run_brew_upgrade()
            .await
            .map(Json)
            .map_err(|msg| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({
                        "error": msg,
                        "method": "brew",
                        "manual_command": MANUAL_BUILD,
                    })),
                )
            }),
        InstallMethod::Tauri => Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({
                "error": "This is the Pistachio desktop app — the Tauri updater handles installs. The UI should not call this endpoint in Tauri mode.",
                "method": "tauri",
            })),
        )),
        InstallMethod::Direct => super::update_install::run_direct_self_update(_path)
            .await
            .map(Json)
            .map_err(|msg| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({
                        "error": msg,
                        "method": "direct",
                        "manual_command": MANUAL_BUILD,
                    })),
                )
            }),
        InstallMethod::Unknown => Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({
                "error": "Could not detect install method. Use the manual command.",
                "method": method,
                "manual_command": MANUAL_BUILD,
            })),
        )),
    }
}
