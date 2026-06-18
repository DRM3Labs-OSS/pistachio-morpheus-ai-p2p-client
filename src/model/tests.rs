use super::*;

#[tokio::test]
async fn test_resolver_exact_match() {
    let resolver = ModelResolver::new();
    resolver.add_mapping("qwen3-235b:web", "0x972f711716").await;

    assert_eq!(
        resolver.resolve_to_id("qwen3-235b:web").await,
        "0x972f711716"
    );
}

#[tokio::test]
async fn test_resolver_suffix_fallback() {
    let resolver = ModelResolver::new();
    resolver.add_mapping("qwen3-235b:web", "0x972f711716").await;

    // Request without suffix should find :web variant
    assert_eq!(resolver.resolve_to_id("qwen3-235b").await, "0x972f711716");
}

#[tokio::test]
async fn test_resolver_auto_base_mapping() {
    let resolver = ModelResolver::new();
    resolver.add_mapping("llama-3.3-70b:web", "0xabc123").await;

    // Base name should be auto-mapped
    assert_eq!(resolver.resolve_to_id("llama-3.3-70b").await, "0xabc123");
}

#[test]
fn test_strip_suffix() {
    assert_eq!(strip_capability_suffix("qwen3-235b:web"), "qwen3-235b");
    assert_eq!(strip_capability_suffix("model:uncensored"), "model");
    assert_eq!(strip_capability_suffix("model"), "model");
}
