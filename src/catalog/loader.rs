//! Static-catalog loading: disk lookup with an embedded JSON fallback.

use std::collections::HashMap;

use super::Catalog;
use crate::catalog::schema::StaticModel;

/// For deserializing the embedded catalog JSON fallback.
#[derive(serde::Deserialize)]
struct CatalogFileEmbed {
    models: Vec<StaticModel>,
}

impl Catalog {
    /// Load static models from catalog JSON file at runtime.
    pub(super) fn load_static_defaults() -> HashMap<String, StaticModel> {
        // Try multiple catalog file locations
        let catalog_paths = [
            std::path::PathBuf::from("model-catalog/catalogs/morpheus-models.json"),
            std::path::PathBuf::from("../model-catalog/catalogs/morpheus-models.json"),
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|p| p.to_path_buf()))
                .map(|p| p.join("model-catalog/catalogs/morpheus-models.json"))
                .unwrap_or_default(),
        ];

        for path in &catalog_paths {
            if path.exists() {
                match Self::load_from_file(path) {
                    Ok(models) => {
                        tracing::info!("Loaded {} models from {}", models.len(), path.display());
                        return models;
                    }
                    Err(e) => {
                        tracing::warn!("Failed to load catalog from {}: {}", path.display(), e);
                    }
                }
            }
        }

        // No catalog file on disk — use embedded fallback compiled into the binary
        tracing::info!("No catalog file on disk, using embedded fallback");
        let embedded = include_str!("../../model-catalog/catalogs/morpheus-models.json");
        match serde_json::from_str::<CatalogFileEmbed>(embedded) {
            Ok(catalog) => {
                let mut map = HashMap::new();
                for model in catalog.models {
                    map.insert(model.id.clone(), model);
                }
                tracing::info!("Loaded {} models from embedded catalog", map.len());
                map
            }
            Err(e) => {
                tracing::warn!("Failed to parse embedded catalog: {}", e);
                HashMap::new()
            }
        }
    }

    /// Load models from a JSON catalog file.
    fn load_from_file(
        path: &std::path::Path,
    ) -> std::result::Result<HashMap<String, StaticModel>, String> {
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;

        #[derive(serde::Deserialize)]
        struct CatalogFile {
            models: Vec<StaticModel>,
        }

        let catalog: CatalogFile =
            serde_json::from_str(&content).map_err(|e| format!("Failed to parse JSON: {}", e))?;

        let mut models = HashMap::new();
        for model in catalog.models {
            models.insert(model.id.clone(), model);
        }

        Ok(models)
    }
}
