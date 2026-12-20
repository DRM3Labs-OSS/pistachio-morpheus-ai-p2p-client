use super::types::*;

fn make_percent_targets(models: &[(&str, &str, f64)], mor: f64) -> Vec<PlanModelTarget> {
    models
        .iter()
        .enumerate()
        .map(|(i, (id, name, percent))| PlanModelTarget {
            model_id: id.to_string(),
            display_name: name.to_string(),
            target_sessions: 0,
            allocation_percent: Some(*percent),
            mor_per_session: mor,
            priority: i as u32 + 1,
            min_sessions: Some(1),
            provider: None,
            provider_endpoint: None,
        })
        .collect()
}

fn pmt(id: &str, name: &str, sessions: u32, mor: f64, priority: u32) -> PlanModelTarget {
    PlanModelTarget {
        model_id: id.into(),
        display_name: name.into(),
        target_sessions: sessions,
        allocation_percent: None,
        mor_per_session: mor,
        priority,
        min_sessions: None,
        provider: None,
        provider_endpoint: None,
    }
}

fn tpl(
    id: &str,
    name: &str,
    desc: &str,
    targets: Vec<PlanModelTarget>,
    mode: AllocationMode,
    group: &str,
) -> PlanTemplate {
    PlanTemplate {
        id: id.into(),
        name: name.into(),
        description: desc.into(),
        targets,
        mode,
        group: group.into(),
    }
}

pub(crate) fn stock_templates() -> Vec<PlanTemplate> {
    vec![
        tpl(
            "rob-mix",
            "Rob's Playbook",
            "Live-verified top Base mainnet stack: DeepSeek V4 Flash (50%, bartly.eth64.de — 105K ctx, 171 tok/s), GLM 5.3 Flash (30%, 119K ctx), and Qwen 3 Coder 30B (20%, 143K ctx) at 3 MOR/lane with continuous Auto-Staker rebalancing.",
            make_percent_targets(
                &[
                    ("deepseek-v4-flash", "DeepSeek V4 Flash", 50.0),
                    ("GLM 5.3 Flash", "GLM 5.3 Flash", 30.0),
                    ("Qwen 3 Coder 30B", "Qwen 3 Coder 30B", 20.0),
                ],
                3.0,
            ),
            AllocationMode::Percentage,
            "Playbook",
        ),
        tpl(
            "starter-deepseek",
            "DeepSeek V4 Flash Starter (2×3 MOR)",
            "Proven low-MOR entry: 2 concurrent lanes × 3 MOR (~1.5h/lane) on DeepSeek V4 Flash (bartly.eth64.de — #1 active MorScan provider, 0% errors across live soak tests). Ideal for 10–35 MOR wallets.",
            vec![pmt("deepseek-v4-flash", "DeepSeek V4 Flash", 2, 3.0, 1)],
            AllocationMode::Fixed,
            "Starter",
        ),
        tpl(
            "swarm-16x5",
            "Frontier Swarm (16×5 MOR)",
            "16 concurrent lanes at 5 MOR each across live-verified providers: DeepSeek V4 Flash ×8 (matches bartly.eth64.de's 8/8 clean HWM), GLM 5.3 Flash ×4, and Qwen 3 Coder 30B ×4 — built for parallel agents and 100K+ context.",
            vec![
                pmt("deepseek-v4-flash", "DeepSeek V4 Flash", 8, 5.0, 1),
                pmt("GLM 5.3 Flash", "GLM 5.3 Flash", 4, 5.0, 2),
                pmt("Qwen 3 Coder 30B", "Qwen 3 Coder 30B", 4, 5.0, 3),
            ],
            AllocationMode::Fixed,
            "Strategy",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_templates_stay_curated_with_robs_playbook_first() {
        let list = stock_templates();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, "rob-mix");
        assert_eq!(list[0].name, "Rob's Playbook");
        let models: Vec<&str> = list[0]
            .targets
            .iter()
            .map(|t| t.model_id.as_str())
            .collect();
        assert_eq!(
            models,
            vec!["deepseek-v4-flash", "GLM 5.3 Flash", "Qwen 3 Coder 30B"]
        );
    }
}
