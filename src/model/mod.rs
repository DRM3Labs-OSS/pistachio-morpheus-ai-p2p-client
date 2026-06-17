//! Model name resolution for Morpheus.
//!
//! # Morpheus Model Naming Convention
//!
//! Models in Morpheus use capability suffixes to indicate features:
//!
//! - `:web` - Tool capable (web search, web scraping, citations)
//! - `:uncensored` - Uncensored variant
//! - `:fast` - Speed-optimized variant
//! - `:large` - Full-size variant
//!
//! ## Examples
//!
//! - `qwen3-235b:web` - Qwen 3 235B with web/tool capabilities
//! - `llama-3.3-70b:web` - Llama 3.3 70B with web capabilities
//! - `mistral-31-24b` - Base Mistral (no suffix = no special capabilities)
//!
//! ## Resolution Flow
//!
//! When a user requests `qwen3-235b`:
//! 1. Try exact match in model mappings
//! 2. Try with `:web` suffix (most common capability)
//! 3. Try stripping suffix if present (for reverse lookups)
//! 4. Fall back to keccak256 hash of name
//!
//! The model ID on blockchain is a bytes32 hash, NOT the hash of the name.
//! The mapping name -> model_id is loaded from session data at startup.

use std::collections::HashMap;
use tokio::sync::RwLock;

mod helpers;

pub use helpers::{get_capability_suffix, keccak256, strip_capability_suffix};

/// Known capability suffixes in order of preference
pub const CAPABILITY_SUFFIXES: &[&str] = &[":web", ":uncensored", ":fast", ":large"];

/// Model resolver with bidirectional name <-> ID mappings.
pub struct ModelResolver {
    /// name -> hex model ID (e.g., "qwen3-235b:web" -> "0x972f711716...")
    name_to_id: RwLock<HashMap<String, String>>,
    /// hex model ID -> display name (e.g., "0x972f711716..." -> "qwen3-235b:web")
    id_to_name: RwLock<HashMap<String, String>>,
}

impl ModelResolver {
    /// Create empty resolver.
    pub fn new() -> Self {
        Self {
            name_to_id: RwLock::new(HashMap::new()),
            id_to_name: RwLock::new(HashMap::new()),
        }
    }

    /// Add a bidirectional mapping.
    pub async fn add_mapping(&self, name: &str, model_id: &str) {
        let mut n2i = self.name_to_id.write().await;
        let mut i2n = self.id_to_name.write().await;

        // Normalize model_id to lowercase
        let model_id = model_id.to_lowercase();

        // Add both directions
        n2i.insert(name.to_string(), model_id.clone());
        i2n.insert(model_id.clone(), name.to_string());

        // Also add base name mapping if this has a suffix
        // e.g., "qwen3-235b:web" -> also map "qwen3-235b" to same ID
        for suffix in CAPABILITY_SUFFIXES {
            if name.ends_with(suffix) {
                let base = name.strip_suffix(suffix).unwrap();
                // Only add if base name isn't already mapped to something else
                if !n2i.contains_key(base) {
                    n2i.insert(base.to_string(), model_id.clone());
                    tracing::debug!(
                        "Auto-mapped base name '{}' -> {} (from '{}')",
                        base,
                        &model_id[..12.min(model_id.len())],
                        name
                    );
                }
                break;
            }
        }
    }

    /// Resolve a model name to hex model ID.
    ///
    /// Tries:
    /// 1. Exact match
    /// 2. With capability suffixes (`:web`, `:uncensored`, etc.)
    /// 3. Without suffix (if input has one)
    /// 4. Keccak256 hash as fallback
    pub async fn resolve_to_id(&self, name: &str) -> String {
        let n2i = self.name_to_id.read().await;

        // 1. Exact match
        if let Some(id) = n2i.get(name) {
            return id.clone();
        }

        // 2. Try adding capability suffixes
        for suffix in CAPABILITY_SUFFIXES {
            if !name.ends_with(suffix) {
                let with_suffix = format!("{}{}", name, suffix);
                if let Some(id) = n2i.get(&with_suffix) {
                    tracing::debug!(
                        "Resolved '{}' via suffix '{}' -> {}",
                        name,
                        suffix,
                        &id[..12.min(id.len())]
                    );
                    return id.clone();
                }
            }
        }

        // 3. Try stripping suffix
        for suffix in CAPABILITY_SUFFIXES {
            if let Some(base) = name.strip_suffix(suffix) {
                if let Some(id) = n2i.get(base) {
                    tracing::debug!(
                        "Resolved '{}' via base name '{}' -> {}",
                        name,
                        base,
                        &id[..12.min(id.len())]
                    );
                    return id.clone();
                }
            }
        }

        // 4. Fallback: compute keccak256 hash
        // This is a last resort - ideally we should always have mappings
        tracing::warn!(
            "No mapping for '{}', using keccak256 hash (may not match blockchain)",
            name
        );
        let hash = keccak256(name);
        format!("0x{}", hex::encode(hash))
    }

    /// Resolve a hex model ID to human-readable name.
    pub async fn resolve_to_name(&self, model_id: &str) -> String {
        let i2n = self.id_to_name.read().await;
        let model_id_lower = model_id.to_lowercase();

        i2n.get(&model_id_lower).cloned().unwrap_or_else(|| {
            // Return truncated ID if no name found
            if model_id.len() > 16 {
                format!("{}...", &model_id[..16])
            } else {
                model_id.to_string()
            }
        })
    }

    /// Get all known model names.
    pub async fn known_names(&self) -> Vec<String> {
        self.name_to_id.read().await.keys().cloned().collect()
    }

    /// Get all known model IDs.
    pub async fn known_ids(&self) -> Vec<String> {
        self.id_to_name.read().await.keys().cloned().collect()
    }

    /// Check if a model name or ID is known.
    pub async fn is_known(&self, name_or_id: &str) -> bool {
        let n2i = self.name_to_id.read().await;
        let i2n = self.id_to_name.read().await;
        n2i.contains_key(name_or_id) || i2n.contains_key(&name_or_id.to_lowercase())
    }

    /// Clear all mappings.
    pub async fn clear(&self) {
        self.name_to_id.write().await.clear();
        self.id_to_name.write().await.clear();
    }

    /// Get mapping count.
    pub async fn len(&self) -> usize {
        self.name_to_id.read().await.len()
    }

    /// Check if empty.
    pub async fn is_empty(&self) -> bool {
        self.len().await == 0
    }
}

impl Default for ModelResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
