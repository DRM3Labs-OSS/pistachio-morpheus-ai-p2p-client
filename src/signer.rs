//! Per-instance Ed25519 signer for provenance receipts.
//!
//! Only active when the `provenance` cargo feature is enabled (OFF by default).
//!
//! When enabled, this auto-generates a BIP39 mnemonic on first run, stores it in
//! ~/.pistachio/signer.mnemonic, and derives a keypair at path
//! "pistachio/inference". Each Pistachio install gets a unique signer identity.
//!
//! The public key is the instance's provenance identity. Consumers verify
//! receipts using this key.
//!
//! When the feature is off, [`public_key`] returns `None` and no signer is ever
//! created.

/// Get the signer's public key (prefixed format: "ed25519:hex").
/// Returns `None` when the `provenance` feature is disabled or the signer is
/// not initialized.
#[cfg(feature = "provenance")]
pub fn public_key() -> Option<String> {
    get_or_create_signer().map(|kp| kp.public_key().to_prefixed())
}

/// Returns `None` when the `provenance` feature is disabled.
#[cfg(not(feature = "provenance"))]
pub fn public_key() -> Option<String> {
    None
}

#[cfg(feature = "provenance")]
mod imp {
    use std::sync::OnceLock;

    static SIGNER: OnceLock<Option<drm3_provenance::Keypair>> = OnceLock::new();

    /// Get or create the per-instance signer keypair.
    /// Returns None if ~/.pistachio can't be created (shouldn't happen).
    pub fn get_or_create_signer() -> Option<drm3_provenance::Keypair> {
        SIGNER
            .get_or_init(|| match load_or_generate() {
                Ok(kp) => Some(kp),
                Err(e) => {
                    tracing::warn!("Provenance signer unavailable: {}", e);
                    None
                }
            })
            .clone()
    }

    fn load_or_generate() -> Result<drm3_provenance::Keypair, Box<dyn std::error::Error>> {
        let dir = dirs::home_dir()
            .ok_or("No home directory")?
            .join(".pistachio");
        std::fs::create_dir_all(&dir)?;

        let path = dir.join("signer.mnemonic");

        // Use CREATE_NEW to avoid TOCTOU race if two processes start simultaneously.
        // If the file already exists, CREATE_NEW fails and we read the existing one.
        let mnemonic = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                use std::io::Write;
                let m = drm3_provenance::Keyring::generate_mnemonic();
                file.write_all(m.as_bytes())?;
                drop(file);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
                }
                tracing::info!("Generated new provenance signer: {}", path.display());
                m
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                std::fs::read_to_string(&path)?.trim().to_string()
            }
            Err(e) => return Err(e.into()),
        };

        let keyring = drm3_provenance::Keyring::from_mnemonic(&mnemonic)?;
        let keypair = keyring.derive("pistachio/inference");

        tracing::info!(
            public_key = %keypair.public_key().to_prefixed(),
            "Provenance signer loaded"
        );

        Ok(keypair)
    }
}

#[cfg(feature = "provenance")]
pub use imp::get_or_create_signer;
