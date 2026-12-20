//! Plan manager bootstrap for normal mode.

use crate::plan::PlanManager;
use crate::template_store::TemplateStore;
use crate::MorpheusClient;
use std::sync::Arc;
use tokio::sync::RwLock;

pub(super) async fn init_plan_manager(
    template_store: &Arc<TemplateStore>,
    plan_manager: &Arc<RwLock<PlanManager>>,
    client: &Arc<MorpheusClient>,
    is_plan_primary: bool,
    port: u16,
) {
    let saved_active_id = template_store.get_pref("active_template").ok().flatten();
    let active_id = saved_active_id
        .clone()
        .unwrap_or_else(|| "rob-mix".to_string());
    let active_template = template_store
        .get_template(&active_id)
        .ok()
        .flatten()
        .or_else(|| {
            template_store
                .list_stock_templates()
                .ok()
                .and_then(|v| v.into_iter().next())
        })
        .expect("At least one stock template must exist (run seed first)");

    let default_plan = crate::plan::StakePlan {
        id: format!("tpl-{}", active_template.id),
        name: active_template.name.clone(),
        targets: active_template.targets,
        mode: active_template.mode,
    };
    {
        let mut mgr = plan_manager.write().await;
        mgr.set_plan(default_plan.clone());
    }
    if saved_active_id.is_some() {
        println!(
            "  Plan: {} restored from last session ({} models) | primary={}",
            default_plan.name,
            default_plan.targets.len(),
            is_plan_primary
        );
    } else {
        println!(
            "Plan: {} loaded ({} models) | primary={}",
            default_plan.name,
            default_plan.targets.len(),
            is_plan_primary
        );
    }
    let plan_enabled = template_store
        .get_pref("plan_enabled")
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(false);
    client.session_manager.set_restake_enabled(plan_enabled);

    let auto_reclaim = template_store
        .get_pref("auto_reclaim")
        .ok()
        .flatten()
        .map(|v| v != "false")
        .unwrap_or(true);
    client.session_manager.set_auto_reclaim(auto_reclaim);
    if auto_reclaim {
        client.session_manager.set_reclaim_auto();
    }
    if is_plan_primary && plan_enabled {
        let boot_manager = Arc::clone(plan_manager);
        tokio::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            PlanManager::start(port, boot_manager);
            tracing::info!("Plan manager auto-started with saved template");
        });
    } else if is_plan_primary {
        println!("Plan: skipping auto-start (plan_enabled=false in preferences)");
    } else {
        println!("Plan: skipping tick loop (secondary machine, plan execution disabled)");
    }
}
