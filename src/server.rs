//! Thin wrapper — delegates to `rusty_mor_staked_inference_sdk::serve::run`.

pub async fn run(port: u16) -> anyhow::Result<()> {
    rusty_mor_staked_inference_sdk::serve::run(port).await
}
