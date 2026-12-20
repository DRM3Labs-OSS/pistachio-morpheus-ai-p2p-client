use super::*;
use crate::session::{Session, SessionManager};

#[tokio::test]
async fn releases_free_the_pool_only_after_successful_removal() {
    let mut store =
        ClaimStore::from_connection(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
    let manager = Arc::new(SessionManager::new());
    store.sessions = Some(manager.clone());
    let mut session: Session = serde_json::from_value(serde_json::json!({
        "id":"test-session-123", "model_id":"m","provider":"p","bid_id":"b",
        "expires_at":123,"stake_amount":"1","price_per_second":"1"
    }))
    .unwrap();
    session.in_use = true;
    for mode in 0..4 {
        manager
            .pool_mut()
            .await
            .sessions
            .insert("m".into(), vec![session.clone()]);
        let claim = store
            .claim(&session.id, "m", "owner", 123, 60)
            .await
            .unwrap();
        assert!(!serde_json::to_string(&claim).unwrap().contains("owner"));
        let id = &claim.claim_id;
        assert!(!store.release(id, "other").await.unwrap());
        assert!(manager.pool().await.sessions["m"][0].in_use);
        match mode {
            0 => assert!(store.release(id, "owner").await.unwrap()),
            1 => assert!(store.force_release(id).await.unwrap()),
            2 => {
                store
                    .db()
                    .lock()
                    .await
                    .execute("UPDATE session_claims SET last_used_at=0", [])
                    .unwrap();
                assert_eq!(store.release_idle().await.unwrap(), 1);
            }
            _ => assert_eq!(store.release_expired_sessions(&[]).await.unwrap(), 1),
        }
        assert!(!manager.pool().await.sessions["m"][0].in_use);
        let events = store.events(20, None).await.unwrap();
        assert!(!events.is_empty());
        assert!(!serde_json::to_string(&events).unwrap().contains("owner"));
    }
}
