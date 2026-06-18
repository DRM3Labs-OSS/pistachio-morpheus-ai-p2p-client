use super::store::TemplateStore;
use crate::plan::{AllocationMode, PlanModelTarget, PlanTemplate};
use rusqlite::Connection;
use std::sync::Mutex;

fn test_store() -> TemplateStore {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
        .unwrap();
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS templates (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            mode TEXT NOT NULL DEFAULT 'fixed',
            grp TEXT NOT NULL DEFAULT '',
            is_stock INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS template_models (
            template_id TEXT NOT NULL,
            model_id TEXT NOT NULL,
            display_name TEXT NOT NULL,
            target_sessions INTEGER NOT NULL DEFAULT 1,
            allocation_percent REAL,
            mor_per_session REAL NOT NULL DEFAULT 20.0,
            priority INTEGER NOT NULL DEFAULT 0,
            min_sessions INTEGER,
            provider TEXT,
            provider_endpoint TEXT,
            PRIMARY KEY (template_id, model_id),
            FOREIGN KEY (template_id) REFERENCES templates(id) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS preferences (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );",
    )
    .unwrap();
    TemplateStore {
        conn: Mutex::new(conn),
        path,
    }
}

fn make_template(id: &str, name: &str, models: &[(&str, &str)]) -> PlanTemplate {
    PlanTemplate {
        id: id.to_string(),
        name: name.to_string(),
        description: format!("Test template: {name}"),
        group: "Test".to_string(),
        mode: AllocationMode::Fixed,
        targets: models
            .iter()
            .enumerate()
            .map(|(i, (mid, dname))| PlanModelTarget {
                model_id: mid.to_string(),
                display_name: dname.to_string(),
                target_sessions: 2,
                allocation_percent: None,
                mor_per_session: 20.0,
                priority: i as u32,
                min_sessions: None,
                provider: None,
                provider_endpoint: None,
            })
            .collect(),
    }
}

#[test]
fn test_save_and_get_template() {
    let store = test_store();
    let tpl = make_template("test-1", "Test One", &[("llama-3.3-70b", "Llama 3.3 70B")]);
    store.save_template(&tpl, false).unwrap();

    let loaded = store.get_template("test-1").unwrap().unwrap();
    assert_eq!(loaded.id, "test-1");
    assert_eq!(loaded.name, "Test One");
    assert_eq!(loaded.targets.len(), 1);
    assert_eq!(loaded.targets[0].model_id, "llama-3.3-70b");
    assert_eq!(loaded.targets[0].mor_per_session, 20.0);
}

#[test]
fn test_list_custom_templates() {
    let store = test_store();
    let t1 = make_template("custom-1", "Custom One", &[("glm-5", "GLM-5")]);
    let t2 = make_template("custom-2", "Custom Two", &[("kimi-k2.5", "Kimi K2.5")]);
    let stock = make_template("stock-1", "Stock One", &[("llama-3.3-70b", "Llama")]);

    store.save_template(&t1, false).unwrap();
    store.save_template(&t2, false).unwrap();
    store.save_template(&stock, true).unwrap();

    let custom = store.list_custom_templates().unwrap();
    assert_eq!(custom.len(), 2);
    assert!(custom.iter().all(|t| t.id != "stock-1"));
}

#[test]
fn test_delete_template() {
    let store = test_store();
    let tpl = make_template("del-me", "Delete Me", &[("glm-5", "GLM-5")]);
    store.save_template(&tpl, false).unwrap();
    assert!(store.get_template("del-me").unwrap().is_some());

    let deleted = store.delete_template("del-me").unwrap();
    assert!(deleted);
    assert!(store.get_template("del-me").unwrap().is_none());
}

#[test]
fn test_cannot_delete_stock_template() {
    let store = test_store();
    let tpl = make_template("stock-1", "Stock", &[("glm-5", "GLM-5")]);
    store.save_template(&tpl, true).unwrap();

    let deleted = store.delete_template("stock-1").unwrap();
    assert!(!deleted);
}

#[test]
fn test_delete_all() {
    let store = test_store();
    store
        .save_template(&make_template("a", "A", &[("glm-5", "GLM-5")]), false)
        .unwrap();
    store
        .save_template(&make_template("b", "B", &[("kimi-k2.5", "Kimi")]), true)
        .unwrap();
    store.set_pref("active_template", "a").unwrap();

    let count = store.delete_all().unwrap();
    assert_eq!(count, 2);
    assert!(store.list_custom_templates().unwrap().is_empty());
    assert!(store.get_pref("active_template").unwrap().is_none());
}

#[test]
fn test_reset_with_stock() {
    let store = test_store();
    store
        .save_template(
            &make_template("custom", "Custom", &[("glm-5", "GLM-5")]),
            false,
        )
        .unwrap();
    store.set_pref("active_template", "custom").unwrap();

    let stock = vec![
        make_template("starter", "Starter", &[("llama-3.3-70b", "Llama")]),
        make_template(
            "heavy",
            "Heavy",
            &[("glm-5", "GLM-5"), ("kimi-k2.5", "Kimi")],
        ),
    ];
    let count = store.reset_with_stock(&stock).unwrap();
    assert_eq!(count, 2);

    assert!(store.get_template("custom").unwrap().is_none());
    assert!(store.get_pref("active_template").unwrap().is_none());

    assert!(store.get_template("starter").unwrap().is_some());
    assert!(store.get_template("heavy").unwrap().is_some());
}

#[test]
fn test_preferences() {
    let store = test_store();

    store.set_pref("auto_restake", "true").unwrap();
    assert_eq!(
        store.get_pref("auto_restake").unwrap(),
        Some("true".to_string())
    );

    assert!(store.get_pref("nonexistent").unwrap().is_none());

    store.set_pref("auto_restake", "false").unwrap();
    assert_eq!(
        store.get_pref("auto_restake").unwrap(),
        Some("false".to_string())
    );

    store.set_pref("stake_on_startup", "true").unwrap();
    let all = store.all_prefs().unwrap();
    assert_eq!(all.len(), 2);
}

#[test]
fn test_multi_model_template() {
    let store = test_store();
    let tpl = make_template(
        "multi",
        "Multi Model",
        &[
            ("llama-3.3-70b", "Llama 3.3 70B"),
            ("glm-5", "GLM-5"),
            ("kimi-k2.5", "Kimi K2.5"),
        ],
    );
    store.save_template(&tpl, false).unwrap();

    let loaded = store.get_template("multi").unwrap().unwrap();
    assert_eq!(loaded.targets.len(), 3);
    assert_eq!(loaded.targets[0].model_id, "llama-3.3-70b");
    assert_eq!(loaded.targets[1].model_id, "glm-5");
    assert_eq!(loaded.targets[2].model_id, "kimi-k2.5");
}

#[test]
fn test_update_template_replaces_models() {
    let store = test_store();
    let v1 = make_template("evolve", "V1", &[("glm-5", "GLM-5")]);
    store.save_template(&v1, false).unwrap();

    let v2 = make_template(
        "evolve",
        "V2",
        &[("kimi-k2.5", "Kimi K2.5"), ("llama-3.3-70b", "Llama")],
    );
    store.save_template(&v2, false).unwrap();

    let loaded = store.get_template("evolve").unwrap().unwrap();
    assert_eq!(loaded.name, "V2");
    assert_eq!(loaded.targets.len(), 2);
    assert!(loaded.targets.iter().all(|t| t.model_id != "glm-5"));
}
