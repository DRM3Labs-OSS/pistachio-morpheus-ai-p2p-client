//! Config file helpers: load `~/.pistachio/config.toml` and bridge to env.

/// Load config from ~/.pistachio/config.toml, merging with env vars.
/// Config file values are overridden by env vars when both are set.
#[cfg(feature = "cli")]
pub fn load_config_file() -> Option<toml::Table> {
    // Try ~/.pistachio/config.toml first (current), fall back to ~/.mor/config.toml (legacy)
    let pistachio_path = dirs::home_dir()?.join(".pistachio").join("config.toml");
    let mor_path = dirs::home_dir()?.join(".mor").join("config.toml");
    let config_path = if pistachio_path.exists() {
        pistachio_path
    } else {
        mor_path
    };
    let contents = std::fs::read_to_string(&config_path).ok()?;
    contents.parse::<toml::Table>().ok()
}

/// Apply config file values as environment variables (if not already set).
/// This lets the existing Config::from_env() pick them up seamlessly.
#[cfg(feature = "cli")]
pub fn apply_config_file() {
    if let Some(table) = load_config_file() {
        let mappings = [
            ("private_key", "PISTACHIO_PRIVATE_KEY"),
            ("api_key", "PISTACHIO_API_KEY"),
            ("port", "PISTACHIO_PORT"),
            ("cache_url", "DRM3_CACHE_URL"),
            ("rpc_url", "BASE_RPC_URLS"),
        ];
        for (toml_key, env_key) in mappings {
            if std::env::var(env_key).is_err() {
                if let Some(val) = table.get(toml_key).and_then(|v| v.as_str()) {
                    std::env::set_var(env_key, val);
                }
            }
        }
    }
}

/// Get the config file path.
#[cfg(feature = "cli")]
pub fn config_file_path() -> std::path::PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    let new_path = home.join(".pistachio").join("config.toml");
    let old_path = home.join(".mor").join("config.toml");
    // Migrate from ~/.mor/ to ~/.pistachio/ if old exists and new doesn't
    if !new_path.exists() && old_path.exists() {
        if let Some(parent) = new_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(&old_path, &new_path);
        eprintln!(
            "Migrated config: {} → {}",
            old_path.display(),
            new_path.display()
        );
    }
    new_path
}
