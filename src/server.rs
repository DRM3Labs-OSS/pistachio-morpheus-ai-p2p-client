//! Thin wrapper — delegates to `pistachio::serve::run`.

pub async fn run(port: u16) -> anyhow::Result<()> {
    pistachio::serve::run(port).await
}
