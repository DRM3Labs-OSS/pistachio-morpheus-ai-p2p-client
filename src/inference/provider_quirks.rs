//! Provider-specific model name quirks.
//!
//! Different providers register bids on-chain with model names that may or
//! may not match their backend's model catalog. Quirks are keyed by
//! (provider_address, on_chain_name) so a fix for one provider never
//! breaks another that maps the same name correctly.

use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone)]
pub struct ModelQuirk {
    pub provider: &'static str,
    pub on_chain_name: &'static str,
    pub send_as: &'static str,
    pub reason: &'static str,
    pub discovered: &'static str,
}

static QUIRKS: LazyLock<Vec<ModelQuirk>> = LazyLock::new(|| {
    vec![
        ModelQuirk {
            provider: "0x5a42cb63f5e994ae01c38e4b515b954ecd092d08",
            on_chain_name: "qwen35-9b",
            send_as: "qwen3-5-9b",
            reason: "Provider maps qwen35 to qwen-3-5 (wrong dashes). Backend expects qwen3-5.",
            discovered: "2026-05-06",
        },
        ModelQuirk {
            provider: "0x5a42cb63f5e994ae01c38e4b515b954ecd092d08",
            on_chain_name: "qwen35-9b:web",
            send_as: "qwen3-5-9b",
            reason: "Same dash issue as qwen35-9b base.",
            discovered: "2026-05-06",
        },
        ModelQuirk {
            provider: "0x5a42cb63f5e994ae01c38e4b515b954ecd092d08",
            on_chain_name: "qwen35-35b-a3b",
            send_as: "qwen3-5-35b-a3b",
            reason: "Provider maps qwen35 to qwen-3-5 (wrong dashes). Backend expects qwen3-5.",
            discovered: "2026-05-06",
        },
        ModelQuirk {
            provider: "0x5a42cb63f5e994ae01c38e4b515b954ecd092d08",
            on_chain_name: "qwen35-35b-a3b:web",
            send_as: "qwen3-5-35b-a3b",
            reason: "Same dash issue as qwen35-35b-a3b base.",
            discovered: "2026-05-06",
        },
        // Provider 0xb399 has the same qwen35 dash issue
        ModelQuirk {
            provider: "0xb399e0009784bf0eb871e946643c92dc1055e362",
            on_chain_name: "qwen35-9b",
            send_as: "qwen3-5-9b",
            reason: "Provider maps qwen35 to qwen-3-5 (wrong dashes). Backend expects qwen3-5.",
            discovered: "2026-05-06",
        },
        ModelQuirk {
            provider: "0xb399e0009784bf0eb871e946643c92dc1055e362",
            on_chain_name: "qwen35-9b:web",
            send_as: "qwen3-5-9b",
            reason: "Same dash issue as qwen35-9b base.",
            discovered: "2026-05-06",
        },
        ModelQuirk {
            provider: "0xb399e0009784bf0eb871e946643c92dc1055e362",
            on_chain_name: "qwen35-35b-a3b",
            send_as: "qwen3-5-35b-a3b",
            reason: "Provider maps qwen35 to qwen-3-5 (wrong dashes). Backend expects qwen3-5.",
            discovered: "2026-05-06",
        },
        ModelQuirk {
            provider: "0xb399e0009784bf0eb871e946643c92dc1055e362",
            on_chain_name: "qwen35-35b-a3b:web",
            send_as: "qwen3-5-35b-a3b",
            reason: "Same dash issue as qwen35-35b-a3b base.",
            discovered: "2026-05-06",
        },
        // qwen3-235b: NOT FIXABLE from our side. Provider's LiteLLM maps
        // qwen3-235b → qwen3-235b-a22b-thinking-2007 which Venice doesn't
        // carry. No quirk can fix this — provider needs to update their
        // LiteLLM model config. Marked as broken so canary skips it.
    ]
});

/// Models known to be broken on all providers. Used by canary to skip
/// staking MOR on models that will always fail.
pub const BROKEN_MODELS: &[&str] = &["qwen3-235b", "qwen3-235b:web"];

/// Key: (lowercase provider address, on_chain model name) → send_as
static REMAP: LazyLock<HashMap<(&'static str, &'static str), &'static str>> = LazyLock::new(|| {
    QUIRKS
        .iter()
        .map(|q| ((q.provider, q.on_chain_name), q.send_as))
        .collect()
});

/// Remap a model name if there's a known quirk for this specific provider.
/// Returns the corrected name, or the original if no quirk applies.
pub fn fix_model_name(model: &str, provider: &str) -> String {
    let provider_lc = provider.to_lowercase();
    REMAP
        .get(&(provider_lc.as_str(), model))
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            // Fall back to checking without the full address match — the
            // static keys are &'static str so we need an owned lookup.
            for q in QUIRKS.iter() {
                if q.on_chain_name == model && q.provider == provider_lc {
                    return q.send_as.to_string();
                }
            }
            model.to_string()
        })
}

/// Get the quirk for a model on a specific provider, if any.
pub fn get_quirk(model: &str, provider: &str) -> Option<&'static ModelQuirk> {
    let provider_lc = provider.to_lowercase();
    QUIRKS
        .iter()
        .find(|q| q.on_chain_name == model && q.provider == provider_lc)
}

/// Get all known quirks (for API/UI exposure).
pub fn all_quirks() -> &'static [ModelQuirk] {
    &QUIRKS
}
