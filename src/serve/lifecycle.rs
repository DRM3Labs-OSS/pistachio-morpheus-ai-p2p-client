pub(crate) async fn bind_with_recovery(
    port: u16,
    addr: &str,
) -> anyhow::Result<tokio::net::TcpListener> {
    match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => Ok(l),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            let y = "\x1b[33m";
            let g = "\x1b[32m";
            let d = "\x1b[2m";
            let bo = "\x1b[1m";
            let x = "\x1b[0m";

            eprintln!();
            eprintln!(
                "  {y}{bo}Port {} is in use. Attempting to clean up...{x}",
                port
            );

            let my_pid = std::process::id();
            let mut cleaned = false;

            if let Ok(output) = std::process::Command::new("sh")
                .arg("-c")
                .arg("pgrep -fi pistachio")
                .output()
            {
                let pids = String::from_utf8_lossy(&output.stdout);
                for pid_str in pids.lines() {
                    if let Ok(pid) = pid_str.trim().parse::<u32>() {
                        if pid != my_pid {
                            eprintln!("  {d}Stopping stale pistachio process (PID {})...{x}", pid);
                            let _ = std::process::Command::new("kill")
                                .arg(pid_str.trim())
                                .output();
                            cleaned = true;
                        }
                    }
                }
            }

            if let Ok(output) = std::process::Command::new("sh")
                .arg("-c")
                .arg(format!("lsof -ti :{}", port))
                .output()
            {
                let pids = String::from_utf8_lossy(&output.stdout);
                for pid_str in pids.lines() {
                    if let Ok(pid) = pid_str.trim().parse::<u32>() {
                        if pid != my_pid {
                            eprintln!("  {d}Stopping process on port {} (PID {})...{x}", port, pid);
                            let _ = std::process::Command::new("kill")
                                .arg(pid_str.trim())
                                .output();
                            cleaned = true;
                        }
                    }
                }
            }

            if cleaned {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                match tokio::net::TcpListener::bind(addr).await {
                    Ok(l) => {
                        eprintln!("  {g}Port {} recovered. Starting server.{x}", port);
                        eprintln!();
                        Ok(l)
                    }
                    Err(_) => {
                        eprintln!();
                        eprintln!("  Port {} is still in use after cleanup.", port);
                        suggest_ports(port, g);
                        Err(anyhow::anyhow!("Port {} is in use.", port))
                    }
                }
            } else {
                eprintln!();
                eprintln!("  Port {} is held by another application.", port);
                suggest_ports(port, g);
                Err(anyhow::anyhow!("Port {} is in use.", port))
            }
        }
        Err(e) => Err(e.into()),
    }
}

fn suggest_ports(port: u16, g: &str) {
    let x = "\x1b[0m";
    let mut available = Vec::new();
    for p in (port + 1)..=(port + 10) {
        if std::net::TcpListener::bind(format!("0.0.0.0:{}", p)).is_ok() {
            available.push(p);
            if available.len() >= 3 {
                break;
            }
        }
    }
    if !available.is_empty() {
        eprintln!("  {g}Try:{x}");
        for p in &available {
            eprintln!("    pistachio serve --port {}", p);
        }
        eprintln!();
    }
}

pub(crate) async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    crate::startup::set_process_state(crate::startup::ProcessState::ShuttingDown);
    tracing::info!("Shutdown signal received, draining connections...");
}
