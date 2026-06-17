use crate::cli::*;
use std::io;

#[cfg(feature = "cli")]
pub async fn handle_config(action: ConfigAction) -> anyhow::Result<()> {
    let path = config_file_path();

    match action {
        ConfigAction::Path => {
            println!("{}", path.display());
        }
        ConfigAction::Show => {
            if path.exists() {
                let contents = std::fs::read_to_string(&path)?;
                println!("# {}", path.display());
                println!();
                for line in contents.lines() {
                    if line.starts_with("private_key") || line.starts_with("api_key") {
                        let key = line.split('=').next().unwrap_or(line).trim();
                        println!("{} = \"****\"", key);
                    } else {
                        println!("{}", line);
                    }
                }
            } else {
                println!("No config file found.");
                println!("Create one with: pistachio config set private-key");
                println!();
                println!("Config path: {}", path.display());
            }
        }
        ConfigAction::Set { key, value } => {
            let mut table = load_config_file().unwrap_or_default();

            let toml_key = key.replace('-', "_");
            let valid_keys = ["private_key", "api_key", "port", "cache_url", "rpc_url"];
            if !valid_keys.contains(&toml_key.as_str()) {
                eprintln!("Unknown config key: {}", key);
                eprintln!("Valid keys: {}", valid_keys.join(", "));
                std::process::exit(1);
            }

            let val = if let Some(v) = value {
                v
            } else {
                let is_sensitive = toml_key == "private_key" || toml_key == "api_key";
                let prompt = match toml_key.as_str() {
                    "private_key" => "Enter your staking wallet private key (hex with 0x prefix): ",
                    "api_key" => "Enter your DRM3 SDK API key: ",
                    _ => "Enter value: ",
                };
                eprint!("{}", prompt);
                let mut input = String::new();
                io::stdin().read_line(&mut input)?;
                let input = input.trim().to_string();
                if input.is_empty() {
                    eprintln!("No value provided.");
                    std::process::exit(1);
                }
                if is_sensitive {
                    eprintln!("Value set (not echoed).");
                }
                input
            };

            if toml_key == "private_key" {
                let raw = val.trim();
                // Auto-prepend 0x if user pastes raw 64-char hex
                let key_owned;
                let key = if !raw.starts_with("0x")
                    && raw.len() == 64
                    && raw.chars().all(|c| c.is_ascii_hexdigit())
                {
                    key_owned = format!("0x{}", raw);
                    &key_owned
                } else {
                    raw
                };
                let is_valid = key.starts_with("0x")
                    && key.len() == 66
                    && key[2..].chars().all(|c| c.is_ascii_hexdigit());

                if !is_valid {
                    eprintln!();
                    eprintln!("  Invalid staking wallet key.");
                    eprintln!();
                    if !key.starts_with("0x") {
                        eprintln!(
                            "  Staking wallet keys start with 0x. You entered something else."
                        );
                    } else if key.len() == 42 {
                        eprintln!(
                            "  That looks like a wallet ADDRESS (public), not a private key."
                        );
                        eprintln!("  A staking wallet key is 66 characters: 0x + 64 hex digits.");
                        eprintln!("  Your address is 42 characters — that's the public side.");
                    } else if key.len() != 66 {
                        eprintln!(
                            "  A staking wallet key is exactly 66 characters: 0x + 64 hex digits."
                        );
                        eprintln!("  Yours is {} characters.", key.len());
                    } else {
                        eprintln!("  Contains non-hex characters. Only 0-9 and a-f after 0x.");
                    }
                    eprintln!();
                    eprintln!("  Where to get a staking wallet key:");
                    eprintln!("  - MetaMask: Settings > Security & Privacy > Reveal Private Key");
                    eprintln!("  - Or generate: cast wallet new");
                    eprintln!();
                    std::process::exit(1);
                }
            }

            // Use the normalized key (with 0x) for private_key, original val otherwise
            let write_val = if toml_key == "private_key" {
                let raw = val.trim();
                if !raw.starts_with("0x")
                    && raw.len() == 64
                    && raw.chars().all(|c| c.is_ascii_hexdigit())
                {
                    format!("0x{}", raw)
                } else {
                    val.clone()
                }
            } else {
                val.clone()
            };
            table.insert(toml_key.clone(), toml::Value::String(write_val));

            let dir = path.parent().unwrap();
            std::fs::create_dir_all(dir)?;
            let contents = table.to_string();
            std::fs::write(&path, &contents)?;

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
            }

            println!("Set {} in {}", toml_key, path.display());
        }
        ConfigAction::Reset => {
            if path.exists() {
                std::fs::remove_file(&path)?;
                println!("Removed {}", path.display());
            } else {
                println!("No config file to remove.");
            }
        }
    }
    Ok(())
}
