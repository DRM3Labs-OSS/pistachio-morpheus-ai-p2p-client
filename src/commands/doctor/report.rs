use crate::cli::OutputFormat;

use super::check::{Check, DIM, GREEN, RED, RESET, YELLOW};

pub(super) fn print_results(checks: &[Check], output: OutputFormat) -> anyhow::Result<()> {
    let total = checks.len();
    let passed = checks.iter().filter(|c| c.passed).count();
    let failed = checks.iter().filter(|c| !c.passed).count();

    match output {
        OutputFormat::Json => {
            let results: Vec<serde_json::Value> = checks.iter().map(|c| {
                serde_json::json!({
                    "check": c.name,
                    "passed": c.passed,
                    "detail": c.detail.replace(GREEN, "").replace(RED, "").replace(YELLOW, "").replace(DIM, "").replace(RESET, ""),
                    "fix": c.fix,
                })
            }).collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "checks": results,
                    "passed": passed,
                    "failed": failed,
                    "ready": failed == 0,
                }))?
            );
        }
        OutputFormat::Text => {
            for c in checks {
                let icon = if c.passed {
                    format!("{GREEN}OK{RESET}")
                } else {
                    format!("{RED}!!{RESET}")
                };
                println!("  {:<2}  {:<12} {}", icon, c.name, c.detail);
                if let Some(ref fix) = c.fix {
                    if !c.passed {
                        println!("  {}    fix: {}{}", DIM, fix, RESET);
                    }
                }
            }
            println!();
            if failed == 0 {
                println!("  {GREEN}Ready.{RESET} {passed}/{total} checks passed.");
                println!();
                println!("  {}Quick start:{}", DIM, RESET);
                println!("    pistachio serve              # start the dashboard");
                println!("    pistachio chat \"Hello\"       # send a prompt");
                println!("    curl http://localhost:19377/inference/v1/chat/completions \\");
                println!("      -d '{{\"model\":\"glm-4.7\",\"messages\":[{{\"role\":\"user\",\"content\":\"Hi\"}}]}}'");
            } else {
                println!("  {RED}{failed} issue(s){RESET} found. Fix them and re-run {DIM}pistachio doctor{RESET}.");
            }
            println!();
        }
    }

    Ok(())
}
