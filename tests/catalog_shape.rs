//! Loads the on-disk `model-catalog/catalogs/morpheus-models.json` through the
//! same code path Pistachio uses at startup and asserts the required static
//! fields are populated. Also asserts runtime fields (`status`, `lanes`,
//! `testResults`, `lastVerified`) are not surfaced in the struct's Debug
//! representation.
//!
//! Shipped in v0.11.19: runtime fields are stripped from the JSON and
//! `StaticModel` declares `deny_unknown_fields`. This test guards against
//! regression.

use pistachio::Catalog;

#[test]
fn catalog_loads_required_static_fields() {
    let catalog = Catalog::new();
    let statics: Vec<_> = catalog.static_models();
    assert!(
        !statics.is_empty(),
        "Catalog loaded zero models — load path is broken"
    );

    for m in &statics {
        assert!(!m.id.is_empty(), "model has empty id");
        assert!(
            !m.display_name.is_empty(),
            "model {} has empty display_name",
            m.id
        );
        assert!(
            m.context_length > 0,
            "model {} has zero context_length",
            m.id
        );
        assert!(m.max_output > 0, "model {} has zero max_output", m.id);
        assert!(
            !m.capabilities.is_empty(),
            "model {} declares no capabilities",
            m.id
        );
    }
}

#[test]
fn catalog_debug_has_no_runtime_fields() {
    // Guard against someone re-adding runtime fields to StaticModel via
    // `#[serde(skip_deserializing)]` or similar compromise. The JSON values
    // must never reach the struct — period.
    let catalog = Catalog::new();
    let statics = catalog.static_models();
    let debug_blob = format!("{:?}", statics);

    // Runtime-only tokens that must not appear as StaticModel field names.
    // Match on the field label as serde would render it (snake_case in Debug).
    for forbidden in ["status:", "lanes:", "last_verified:", "test_results:"] {
        assert!(
            !debug_blob.contains(forbidden),
            "StaticModel Debug surface contains runtime field `{forbidden}`. \
             Runtime data belongs on ProbedModel / /admin/api/models, not in static metadata."
        );
    }
}

#[test]
fn catalog_json_has_no_runtime_fields() {
    // Raw file-level assertion: the JSON on disk must not declare runtime fields. (morpheus-models.json)
    // With `deny_unknown_fields` (Step 2) these would fail to parse anyway, but
    // we want the red signal to come from the JSON itself so Step 3 can only
    // land by stripping the fields.
    let paths = [
        std::path::PathBuf::from("model-catalog/catalogs/morpheus-models.json"),
        std::path::PathBuf::from("../model-catalog/catalogs/morpheus-models.json"),
    ];
    let source = paths
        .iter()
        .find(|p| p.exists())
        .map(|p| std::fs::read_to_string(p).expect("read catalog json"))
        .expect("morpheus-models.json not found in expected locations");

    for forbidden in [
        "\"status\":",
        "\"lanes\":",
        "\"lastVerified\":",
        "\"testResults\":",
    ] {
        assert!(
            !source.contains(forbidden),
            "morpheus-models.json still declares runtime field {forbidden}. \
             Runtime data is surfaced by /admin/api/models at runtime, not baked into static metadata."
        );
    }
}
