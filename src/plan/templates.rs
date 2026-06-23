use super::types::*;

fn make_targets(models: &[(&str, &str)], sessions: u32, mor: f64) -> Vec<PlanModelTarget> {
    models
        .iter()
        .enumerate()
        .map(|(i, (id, name))| PlanModelTarget {
            model_id: id.to_string(),
            display_name: name.to_string(),
            target_sessions: sessions,
            allocation_percent: None,
            mor_per_session: mor,
            priority: i as u32 + 1,
            min_sessions: None,
            provider: None,
            provider_endpoint: None,
        })
        .collect()
}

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

fn pmt_pct(id: &str, name: &str, percent: f64, mor: f64, priority: u32) -> PlanModelTarget {
    PlanModelTarget {
        model_id: id.into(),
        display_name: name.into(),
        target_sessions: 0,
        allocation_percent: Some(percent),
        mor_per_session: mor,
        priority,
        min_sessions: Some(1),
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
    let balanced_5 = vec![
        ("kimi-k2.5", "Kimi K2.5"),
        ("glm-5", "GLM-5"),
        ("kimi-k2-thinking", "Kimi K2 Thinking"),
        ("glm-5:web", "GLM-5 Web"),
        ("glm-4.7-flash", "GLM-4.7 Flash"),
    ];

    let glm_all = vec![
        ("glm-5", "GLM-5"),
        ("glm-5:web", "GLM-5 Web"),
        ("glm-5.1", "GLM-5.1"),
        ("glm-5.1:web", "GLM-5.1 Web"),
        ("glm-4.7", "GLM-4.7"),
        ("glm-4.7:web", "GLM-4.7 Web"),
        ("glm-4.7-flash", "GLM-4.7 Flash"),
        ("glm-4.7-flash:web", "GLM-4.7 Flash Web"),
        ("glm-4.7-thinking", "GLM-4.7 Thinking"),
        ("glm-4.7-thinking:web", "GLM-4.7 Thinking Web"),
        ("glm-4.6", "GLM-4.6"),
        ("glm-4.6:web", "GLM-4.6 Web"),
    ];

    let kimi_all = vec![
        ("kimi-k2.6", "Kimi K2.6"),
        ("kimi-k2.6:web", "Kimi K2.6 Web"),
        ("kimi-k2.5", "Kimi K2.5"),
        ("kimi-k2.5:web", "Kimi K2.5 Web"),
        ("kimi-k2-thinking", "Kimi K2 Thinking"),
        ("kimi-k2-thinking:web", "Kimi K2 Thinking Web"),
    ];

    let deepseek_all = vec![
        ("deepseek-v4-pro", "DeepSeek V4 Pro"),
        ("deepseek-v4-pro:web", "DeepSeek V4 Pro Web"),
        ("deepseek-v4-flash", "DeepSeek V4 Flash"),
        ("deepseek-v4-flash:web", "DeepSeek V4 Flash Web"),
    ];

    let qwen_all = vec![
        ("qwen3-235b", "Qwen3 235B"),
        ("qwen3-235b:web", "Qwen3 235B Web"),
        ("qwen3-next-80b", "Qwen3 Next 80B"),
        ("qwen3-next-80b:web", "Qwen3 Next 80B Web"),
        ("qwen3-coder-480b-a35b-instruct", "Qwen3 Coder 480B"),
        ("qwen3-coder-480b-a35b-instruct:web", "Qwen3 Coder 480B Web"),
        ("qwen3-4b", "Qwen3 4B"),
        ("qwen3-4b:web", "Qwen3 4B Web"),
    ];

    let web_models = vec![
        ("glm-5:web", "GLM-5 Web"),
        ("glm-4.7-flash:web", "GLM-4.7 Flash Web"),
        ("glm-4.7:web", "GLM-4.7 Web"),
        ("kimi-k2.5:web", "Kimi K2.5 Web"),
        ("kimi-k2-thinking:web", "Kimi K2 Thinking Web"),
        ("llama-3.3-70b:web", "Llama 3.3 70B Web"),
    ];

    let thinking_models = vec![
        ("kimi-k2-thinking", "Kimi K2 Thinking"),
        ("kimi-k2-thinking:web", "Kimi K2 Thinking Web"),
        ("glm-4.7-thinking", "GLM-4.7 Thinking"),
        ("glm-4.7-thinking:web", "GLM-4.7 Thinking Web"),
    ];

    let fast_models = vec![
        ("glm-4.7-flash", "GLM-4.7 Flash"),
        ("glm-4.7-flash:web", "GLM-4.7 Flash Web"),
        ("llama-3.2-3b", "Llama 3.2 3B"),
        ("hermes-4-14b", "Hermes 4 14B"),
    ];

    vec![
        tpl("all-in-glm-47", "All-in GLM 4.7", "GLM 4.7 only, 10 sessions, 20 MOR each", make_targets(&[("glm-4.7", "GLM 4.7")], 10, 20.0), AllocationMode::Fixed, "All-In"),
        tpl("all-in-deepseek-v4-pro", "All-in DeepSeek V4 Pro", "DeepSeek V4 Pro only, 10 sessions, 30 MOR each", make_targets(&[("deepseek-v4-pro", "DeepSeek V4 Pro")], 10, 30.0), AllocationMode::Fixed, "All-In"),
        tpl("all-in-kimi-k26", "All-in Kimi K2.6", "Kimi K2.6 only, 10 sessions, 30 MOR each", make_targets(&[("kimi-k2.6", "Kimi K2.6")], 10, 30.0), AllocationMode::Fixed, "All-In"),
        tpl("all-in-kimi-k25", "All-in Kimi K2.5", "Kimi K2.5 only, 10 sessions, 20 MOR each", make_targets(&[("kimi-k2.5", "Kimi K2.5")], 10, 20.0), AllocationMode::Fixed, "All-In"),
        tpl("all-in-qwen3-next-80b", "All-in Qwen3 Next 80B", "Qwen3 Next 80B only, unlimited sessions, 20 MOR each", vec![pmt_pct("qwen3-next-80b", "Qwen3 Next 80B", 100.0, 20.0, 1)], AllocationMode::Percentage, "All-In"),
        tpl("all-in-qwen35-35b", "All-in Qwen 3.5 35B", "Qwen 3.5 35B A3B only, unlimited sessions, 25 MOR each", vec![pmt_pct("qwen35-35b-a3b", "Qwen 3.5 35B A3B", 100.0, 25.0, 1)], AllocationMode::Percentage, "All-In"),
        tpl("all-glm", "All GLM", "All GLM models (5.1, 5, 4.7, Flash, Thinking, 4.6), 2 sessions each", make_targets(&glm_all, 2, 20.0), AllocationMode::Fixed, "Model Family"),
        tpl("all-kimi", "All Kimi", "All Kimi models (K2.6, K2.5, Thinking), 3 sessions each", make_targets(&kimi_all, 3, 20.0), AllocationMode::Fixed, "Model Family"),
        tpl("all-qwen", "All Qwen", "All Qwen models (235B, Next 80B, Coder 480B, 4B), 2 sessions each", make_targets(&qwen_all, 2, 20.0), AllocationMode::Fixed, "Model Family"),
        tpl("all-deepseek", "All DeepSeek", "DeepSeek V4 Pro + V4 Flash, 3 sessions each", make_targets(&deepseek_all, 3, 20.0), AllocationMode::Fixed, "Model Family"),
        tpl("balanced-5x3", "Balanced 5x3", "5 models, 3 sessions each, 20 MOR per session", make_targets(&balanced_5, 3, 20.0), AllocationMode::Fixed, "Strategy"),
        tpl("budget-5x1", "Budget 5x1", "5 models, 1 session each, 20 MOR per session", make_targets(&balanced_5, 1, 20.0), AllocationMode::Fixed, "Strategy"),
        tpl("balanced-routing-3", "Balanced Routing 3", "GLM 5 (70%), Hermes 4 14B (15%), Mistral 3.1 24B (15%) - dynamic", make_percent_targets(&[("glm-5", "GLM 5", 70.0), ("hermes-4-14b", "Hermes 4 14B", 15.0), ("mistral-31-24b", "Mistral 3.1 24B", 15.0)], 20.0), AllocationMode::Percentage, "Strategy"),
        tpl("rob-mix", "Rob's Mixed Tape", "MiniMax-M2.5 x2, Kimi K2.5 x2, Qwen3 Next 80B x2 - 6 lanes, 20 MOR each", vec![
            pmt("MiniMax-M2.5", "MiniMax-M2.5", 2, 20.0, 1),
            pmt("kimi-k2.5", "Kimi K2.5", 2, 20.0, 2),
            pmt("qwen3-next-80b", "Qwen3 Next 80B", 2, 20.0, 3),
        ], AllocationMode::Fixed, "Strategy"),
        tpl("web-search", "Web Search", "All :web models, 2 sessions each - web search capable", make_targets(&web_models, 2, 20.0), AllocationMode::Fixed, "Capability"),
        tpl("thinking", "Thinking / Reasoning", "Thinking-capable models, 3 sessions each", make_targets(&thinking_models, 3, 20.0), AllocationMode::Fixed, "Capability"),
        tpl("fast", "Fast Models", "Fastest models for low-latency use, 3 sessions each", make_targets(&fast_models, 3, 20.0), AllocationMode::Fixed, "Capability"),
        tpl("feeds-workflow", "Feeds Workflow", "Kimi K2.5, GLM 5, Qwen3 Next 80B - balanced fill, 20 MOR each. High-throughput ingest across least-congested models.", make_percent_targets(&[("kimi-k2.5", "Kimi K2.5", 34.0), ("glm-5", "GLM 5", 33.0), ("qwen3-next-80b", "Qwen3 Next 80B", 33.0)], 20.0), AllocationMode::Percentage, "Use Case"),
        tpl("rss-ingest", "RSS Ingest", "Kimi K2.5, Kimi K2.6, GLM 5, GLM 5.1, Qwen3 Next 80B, Qwen 3 235B - balanced fill, 20 MOR each. 1 of each first, then 2, etc.", make_percent_targets(&[("kimi-k2.5", "Kimi K2.5", 17.0), ("kimi-k2.6", "Kimi K2.6", 17.0), ("glm-5", "GLM 5", 17.0), ("glm-5.1-non-thinking", "GLM 5.1", 16.0), ("qwen3-next-80b", "Qwen3 Next 80B", 17.0), ("qwen3-235b", "Qwen 3 235B", 16.0)], 20.0), AllocationMode::Percentage, "Use Case"),
        tpl("demo-3x10", "Demo (30 MOR)", "DeepSeek V4 Pro, Kimi K2.6, Qwen3 Next 80B - 1 session each, 10 MOR. For demo wallets with ~30 MOR.", make_targets(&[("deepseek-v4-pro", "DeepSeek V4 Pro"), ("kimi-k2.6", "Kimi K2.6"), ("qwen3-next-80b", "Qwen3 Next 80B")], 1, 10.0), AllocationMode::Fixed, "Use Case"),
        tpl("core-models", "Core Models", "6 throughput-tested models, 20 MOR each, balanced fill", make_percent_targets(&[
            ("venice-uncensored", "Venice Uncensored", 17.0),
            ("mistral-31-24b", "Mistral 3.1 24B", 17.0),
            ("deepseek-v4-flash", "DeepSeek V4 Flash", 17.0),
            ("MiniMax-M2.7", "MiniMax-M2.7", 17.0),
            ("qwen3-next-80b", "Qwen3 Next 80B", 16.0),
            ("qwen35-35b-a3b", "Qwen 3.5 35B", 16.0),
        ], 20.0), AllocationMode::Percentage, "Strategy"),
        tpl("top-models", "Top Models", "Kimi K2.5 x10, GLM-5 x10, GLM-5.1 x10, Kimi K2.6 x10 - 40 lanes, 10 MOR each (400 MOR total)", vec![
            pmt("kimi-k2.5", "Kimi K2.5", 10, 10.0, 1),
            pmt("glm-5", "GLM-5", 10, 10.0, 2),
            pmt("glm-5.1-non-thinking", "GLM 5.1", 10, 10.0, 3),
            pmt("kimi-k2.6", "Kimi K2.6", 10, 10.0, 4),
        ], AllocationMode::Fixed, "Strategy"),
        tpl("news-1", "News 1", "DeepSeek V4 Pro x3, Kimi K2.6 x3, GLM 5.1 x3, Gemma 4 26B x3 - 12 lanes, 30 MOR each", vec![
            pmt("deepseek-v4-pro", "DeepSeek V4 Pro", 3, 30.0, 1),
            pmt("kimi-k2.6", "Kimi K2.6", 3, 30.0, 2),
            pmt("glm-5.1-non-thinking", "GLM 5.1", 3, 30.0, 3),
            pmt("Gemma-4-26b-a4b", "Gemma 4 26B", 3, 30.0, 4),
        ], AllocationMode::Fixed, "Use Case"),
    ]
}
