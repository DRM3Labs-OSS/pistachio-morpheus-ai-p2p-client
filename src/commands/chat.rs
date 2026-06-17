use crate::cli::*;
use rusty_mor_staked_inference_sdk::{ChatRequest, Message, MorpheusClient};
use std::io::{self, Read};

pub async fn handle_chat(
    output: OutputFormat,
    prompt: Option<String>,
    model: String,
    stdin: bool,
    max_tokens: u32,
) -> anyhow::Result<()> {
    let prompt_text = if stdin {
        let mut buffer = String::new();
        io::stdin().read_to_string(&mut buffer)?;
        buffer
    } else {
        prompt.ok_or_else(|| anyhow::anyhow!("Prompt required (use --stdin or provide prompt)"))?
    };

    let client = MorpheusClient::from_env().await?;
    let request = ChatRequest {
        model,
        messages: vec![Message::user(prompt_text)],
        max_tokens: Some(max_tokens),
        ..Default::default()
    };

    let response = client.chat(request, None).await?;

    match output {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&response)?),
        OutputFormat::Text => {
            if let Some(choice) = response.choices.first() {
                println!("{}", choice.message.content);
            }
        }
    }
    Ok(())
}
