use crate::cli::*;

#[cfg(feature = "cli")]
pub async fn handle_keys(output: OutputFormat, action: KeysAction) -> anyhow::Result<()> {
    let ks = rusty_mor_staked_inference_sdk::keystore::KeyStore::open()
        .map_err(|e| anyhow::anyhow!(e))?;

    match action {
        KeysAction::Create {
            name,
            group,
            notes,
            role,
        } => {
            let record = ks
                .create_key(&name, group.as_deref(), notes.as_deref(), &role)
                .map_err(|e| anyhow::anyhow!(e))?;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&record)?),
                OutputFormat::Text => {
                    println!("Created API key:");
                    println!("  Key:   {}", record.key);
                    println!("  Name:  {}", record.name);
                    println!("  Role:  {}", record.role);
                    if let Some(ref g) = record.group_name {
                        println!("  Group: {}", g);
                    }
                    println!();
                    println!("Give this key to your user. They authenticate with:");
                    println!("  Authorization: Bearer {}", record.key);
                }
            }
        }
        KeysAction::List { all, group } => {
            let keys = ks
                .list_keys(all, group.as_deref())
                .map_err(|e| anyhow::anyhow!(e))?;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&keys)?),
                OutputFormat::Text => {
                    if keys.is_empty() {
                        println!("No gateway API keys found.");
                        println!("Create one with: pistachio keys create <name>");
                    } else {
                        println!(
                            "{:<28} {:<16} {:<10} {:<16} CREATED",
                            "KEY", "NAME", "ROLE", "GROUP"
                        );
                        for k in &keys {
                            let masked = format!("{}...{}", &k.key[..8], &k.key[k.key.len() - 4..]);
                            let group = k.group_name.as_deref().unwrap_or("-");
                            let status = if k.revoked_at.is_some() {
                                " [REVOKED]"
                            } else {
                                ""
                            };
                            println!(
                                "{:<28} {:<16} {:<10} {:<16} {}{}",
                                masked,
                                k.name,
                                k.role,
                                group,
                                &k.created_at[..10],
                                status
                            );
                        }
                        println!("\n{} key(s)", keys.len());
                    }
                }
            }
        }
        KeysAction::Revoke { key } => {
            let record = ks.revoke_key(&key).map_err(|e| anyhow::anyhow!(e))?;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&record)?),
                OutputFormat::Text => {
                    println!("Revoked: {} ({})", record.name, &record.key[..8]);
                }
            }
        }
        KeysAction::Path => {
            println!("{}", ks.db_path().display());
        }
    }
    Ok(())
}

#[cfg(feature = "cli")]
pub async fn handle_groups(output: OutputFormat, action: GroupsAction) -> anyhow::Result<()> {
    let ks = rusty_mor_staked_inference_sdk::keystore::KeyStore::open()
        .map_err(|e| anyhow::anyhow!(e))?;

    match action {
        GroupsAction::Create { name, notes } => {
            let group = ks
                .create_group(&name, notes.as_deref())
                .map_err(|e| anyhow::anyhow!(e))?;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&group)?),
                OutputFormat::Text => {
                    println!("Created group: {} ({})", group.name, &group.id[..8]);
                }
            }
        }
        GroupsAction::List => {
            let groups = ks.list_groups().map_err(|e| anyhow::anyhow!(e))?;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&groups)?),
                OutputFormat::Text => {
                    if groups.is_empty() {
                        println!("No groups. Create one with: pistachio groups create <name>");
                    } else {
                        println!("{:<16} {:<6} {:<20} NOTES", "NAME", "KEYS", "CREATED");
                        for g in &groups {
                            let notes = g.notes.as_deref().unwrap_or("");
                            println!(
                                "{:<16} {:<6} {:<20} {}",
                                g.name,
                                g.key_count,
                                &g.created_at[..10],
                                notes
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
