//! Tests for the base-RPC bridge (pool construction, failover, env override).

    use super::super::pool::*;
    use super::*;

    #[test]
    fn test_rpc_pool_creation() {
        std::env::remove_var("BASE_RPC_URLS");
        let pool = RpcPool::new(Some("https://alchemy.example.com".to_string()));
        assert!(pool.len() > 1);
        assert_eq!(pool.current_url(), "https://alchemy.example.com");
    }

    #[test]
    fn test_failover() {
        let pool = RpcPool::with_urls(vec![
            "https://rpc1.test".into(),
            "https://rpc2.test".into(),
            "https://rpc3.test".into(),
        ]);

        assert_eq!(pool.current_url(), "https://rpc1.test");
        for _ in 0..3 {
            pool.mark_failure();
        }
        assert_eq!(pool.current_url(), "https://rpc2.test");
    }

    #[test]
    fn test_success_resets_failures() {
        let pool = RpcPool::with_urls(vec!["https://rpc1.test".into(), "https://rpc2.test".into()]);
        pool.mark_failure();
        pool.mark_success();
        let status = pool.status();
        assert_eq!(status[0].failures, 0);
        assert_eq!(pool.current_url(), "https://rpc1.test");
    }

    #[test]
    fn parse_env_override_prefers_base_rpc_urls() {
        std::env::remove_var("BASE_RPC_URLS");
        std::env::remove_var("MORPHEUS_RPC_URL");
        std::env::remove_var("PISTACHIO_RPC_URL");
        assert!(parse_env_override().is_none());

        std::env::set_var("BASE_RPC_URLS", "https://a.example , https://b.example ,  ");
        let urls = parse_env_override().expect("parse");
        assert_eq!(urls, vec!["https://a.example", "https://b.example"]);
        std::env::remove_var("BASE_RPC_URLS");
    }

    #[test]
    fn config_default_with_override_includes_user_endpoint_first() {
        std::env::remove_var("BASE_RPC_URLS");
        let cfg = config_default_with_override(Some("https://alchemy.example"));
        let urls: Vec<_> = cfg.endpoints.iter().map(|e| e.url.clone()).collect();
        assert_eq!(urls[0], "https://alchemy.example");
        assert_eq!(cfg.endpoints.len(), DEFAULT_RPC_ENDPOINTS.len() + 1);
    }

    #[test]
    fn config_default_with_override_deduplicates_user_endpoint() {
        let existing = DEFAULT_RPC_ENDPOINTS[0];
        let cfg = config_default_with_override(Some(existing));
        assert_eq!(cfg.endpoints.len(), DEFAULT_RPC_ENDPOINTS.len());
    }
