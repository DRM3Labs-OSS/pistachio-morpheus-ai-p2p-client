//! Pins the intent that `StaticModel` rejects runtime fields.
//!
//! Shipped in v0.11.19: `StaticModel` declares `#[serde(deny_unknown_fields)]`
//! and `mor-gateway.json` carries only static metadata. This test guards
//! against regression.
//!
//! Rationale: a silent no-op on catalog edits (v0.11.17 added `testResults`
//! to the JSON with no struct change and it compiled and ran green) is the
//! real bug. This test guards the loud-failure behavior.

use rusty_mor_staked_inference_sdk::StaticModel;

/// Snippet of `mor-gateway.json` exactly as it ships today — `status` and
/// `lanes` included alongside the declared struct fields.
const QWEN3_235B_SNIPPET: &str = r#"{
  "id": "qwen3-235b",
  "displayName": "Qwen 3 235B",
  "status": "healthy",
  "lanes": 22,
  "note": "Large reasoning model.",
  "lastVerified": "2026-03-06T13:00:00Z",
  "contextWindow": 128000,
  "maxOutput": 8192,
  "capabilities": ["structured_output", "reasoning"],
  "modes": ["chat"],
  "contextTier": "massive",
  "speedTier": "quality"
}"#;

#[test]
fn static_model_rejects_runtime_field_status() {
    let result: Result<StaticModel, _> = serde_json::from_str(QWEN3_235B_SNIPPET);
    let err = result.expect_err(
        "StaticModel must reject unknown runtime fields (status/lanes). \
         If this passes, serde is silently dropping fields again.",
    );
    let msg = err.to_string();
    assert!(
        msg.contains("unknown field `status`") || msg.contains("unknown field `lanes`"),
        "Expected serde to name the unknown runtime field. Got: {msg}"
    );
}
