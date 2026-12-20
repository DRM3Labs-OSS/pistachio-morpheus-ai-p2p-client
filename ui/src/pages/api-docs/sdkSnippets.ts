interface SnippetParams {
  baseUrl: string;
  isGateway: boolean;
  apiKey: string;
  model: string;
}

export function getOpenaiPython({
  baseUrl,
  isGateway,
  apiKey,
  model,
}: SnippetParams): string {
  return `from openai import OpenAI

client = OpenAI(base_url="${baseUrl}/v1"${isGateway ? `, api_key="${apiKey}"` : `, api_key="not-needed"`})

r = client.chat.completions.create(
    model="${model}",
    messages=[{"role": "user", "content": "Hello, what is your model name and what are your capabilities?"}],
)
print(r.choices[0].message.content)`;
}

export function getOpenaiNode({
  baseUrl,
  isGateway,
  apiKey,
  model,
}: SnippetParams): string {
  return `import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "${baseUrl}/v1",
  apiKey: "${isGateway ? apiKey : "not-needed"}",
});

const r = await client.chat.completions.create({
  model: "${model}",
  messages: [{ role: "user", content: "Hello, what is your model name and what are your capabilities?" }],
});
console.log(r.choices[0].message.content);`;
}

export function getAnthropicPython({
  baseUrl,
  isGateway,
  apiKey,
  model,
}: SnippetParams): string {
  return `import anthropic

client = anthropic.Anthropic(base_url="${baseUrl}", api_key="${isGateway ? apiKey : "not-needed"}")

r = client.messages.create(
    model="${model}",
    max_tokens=512,
    messages=[{"role": "user", "content": "Hello, what is your model name and what are your capabilities?"}],
)
print(r.content[0].text)`;
}

export function getAnthropicNode({
  baseUrl,
  isGateway,
  apiKey,
  model,
}: SnippetParams): string {
  return `import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "${baseUrl}",
  apiKey: "${isGateway ? apiKey : "not-needed"}",
});

const r = await client.messages.create({
  model: "${model}",
  max_tokens: 512,
  messages: [{ role: "user", content: "Hello, what is your model name and what are your capabilities?" }],
});
console.log(r.content[0].text);`;
}

export function getClaudeCodeSetup({
  baseUrl,
  isGateway,
  apiKey,
}: Omit<SnippetParams, "model">): string {
  return isGateway
    ? `# Point Claude Code at the gateway
export ANTHROPIC_BASE_URL=${baseUrl}
export ANTHROPIC_API_KEY=${apiKey}
claude`
    : `# Point Claude Code at Pistachio (no API key needed in local mode)
export ANTHROPIC_BASE_URL=${baseUrl}
claude`;
}

export function getCurlOpenai({
  baseUrl,
  isGateway,
  apiKey,
  model,
}: SnippetParams): string {
  return `curl -X POST ${baseUrl}/v1/chat/completions \\
  -H "Content-Type: application/json"${
    isGateway
      ? ` \\
  -H "Authorization: Bearer ${apiKey}"`
      : ""
  } \\
  -d '{
    "model": "${model}",
    "messages": [
      {"role": "user", "content": "Hello, what is your model name and what are your capabilities?"}
    ],
    "max_tokens": 512
  }'`;
}

export function getCurlAnthropic({
  baseUrl,
  isGateway,
  apiKey,
  model,
}: SnippetParams): string {
  return `curl -X POST ${baseUrl}/v1/messages \\
  -H "Content-Type: application/json"${
    isGateway
      ? ` \\
  -H "x-api-key: ${apiKey}"`
      : ""
  } \\
  -H "anthropic-version: 2023-06-01" \\
  -d '{
    "model": "${model}",
    "max_tokens": 512,
    "messages": [
      {"role": "user", "content": "Hello, what is your model name and what are your capabilities?"}
    ]
  }'`;
}

export const OPENAI_RESPONSE_EXAMPLE = `{
  "id": "chatcmpl-...",
  "object": "text_completion",
  "choices": [{
    "index": 0,
    "message": {
      "role": "assistant",
      "content": "..."
    },
    "finish_reason": "stop"
  }],
  "usage": {
    "prompt_tokens": 10,
    "completion_tokens": 50,
    "total_tokens": 60
  }
}`;

export function getAnthropicResponseExample(model: string): string {
  return `{
  "id": "msg-...",
  "type": "message",
  "role": "assistant",
  "content": [{
    "type": "text",
    "text": "..."
  }],
  "model": "${model}",
  "stop_reason": "end_turn",
  "usage": {
    "input_tokens": 10,
    "output_tokens": 50
  }
}`;
}
