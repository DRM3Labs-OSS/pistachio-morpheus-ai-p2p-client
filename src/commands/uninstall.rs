use std::io;

/// Uninstall Pistachio: remove binary, config dir, and cached data.
pub async fn handle_uninstall(keep_keys: bool) -> anyhow::Result<()> {
    let home =
        dirs::home_dir().ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))?;
    let pistachio_dir = home.join(".pistachio");
    let legacy_dir = home.join(".mor");

    // Detect Homebrew install
    let brew_installed = std::process::Command::new("brew")
        .args(["list", "pistachio"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    // Show what will be removed
    println!("Pistachio Uninstall");
    println!("===================");
    println!();

    if brew_installed {
        println!("  Binary:  installed via Homebrew (will run `brew uninstall pistachio`)");
    } else {
        let binary = std::env::current_exe().unwrap_or_default();
        println!("  Binary:  {}", binary.display());
    }

    if pistachio_dir.exists() {
        println!("  Config:  {}", pistachio_dir.display());
        if keep_keys {
            println!("           (keeping: config.toml, signer.mnemonic, keys.db)");
        }
    }
    if legacy_dir.exists() {
        println!("  Legacy:  {}", legacy_dir.display());
    }

    println!();
    eprint!("Proceed with uninstall? [y/N] ");
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    if !input.trim().eq_ignore_ascii_case("y") {
        println!("Cancelled.");
        return Ok(());
    }

    println!();

    // 1. Remove data directory (or selective files)
    if pistachio_dir.exists() {
        if keep_keys {
            // Remove everything except wallet/key files
            let keep_files = ["config.toml", "signer.mnemonic", "keys.db"];
            for entry in std::fs::read_dir(&pistachio_dir)? {
                let entry = entry?;
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if !keep_files.iter().any(|&k| name_str == k) {
                    let path = entry.path();
                    if path.is_file() {
                        std::fs::remove_file(&path)?;
                        println!("  Removed {}", path.display());
                    }
                }
            }
            println!(
                "  Kept wallet config and keys in {}",
                pistachio_dir.display()
            );
        } else {
            std::fs::remove_dir_all(&pistachio_dir)?;
            println!("  Removed {}", pistachio_dir.display());
        }
    }

    // 2. Remove legacy ~/.mor/ if present
    if legacy_dir.exists() {
        std::fs::remove_dir_all(&legacy_dir)?;
        println!("  Removed {}", legacy_dir.display());
    }

    // 3. Remove binary
    if brew_installed {
        println!("  Running: brew uninstall pistachio");
        let status = std::process::Command::new("brew")
            .args(["uninstall", "pistachio"])
            .status()?;
        if !status.success() {
            eprintln!(
                "  Warning: brew uninstall failed. Remove manually: brew uninstall pistachio"
            );
        }
    } else {
        let binary = std::env::current_exe()?;
        // Don't delete the binary while it's running — print instructions instead
        println!("  Remove the binary manually:");
        println!("    rm {}", binary.display());
    }

    println!();
    println!("Pistachio uninstalled.");
    if keep_keys {
        println!(
            "Your wallet keys are preserved in {}",
            pistachio_dir.display()
        );
        println!("To remove them too: rm -rf {}", pistachio_dir.display());
    }

    Ok(())
}
