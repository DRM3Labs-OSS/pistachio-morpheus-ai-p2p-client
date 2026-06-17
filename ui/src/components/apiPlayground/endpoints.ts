/** API Playground endpoint catalog + categories. Extracted from ApiPlayground.tsx. */

export interface Endpoint {
  method: "GET" | "POST";
  path: string;
  label: string;
  description: string;
  body?: string;
  auth: boolean;
}

export const ENDPOINTS: { group: string; items: Endpoint[] }[] = [
  {
    group: "Inference",
    items: [
      {
        method: "POST",
        path: "/inference/v1/chat/completions",
        label: "Chat (basic)",
        description: "Simple chat completion. OpenAI compatible",
        auth: true,
        body: JSON.stringify(
          {
            model: "kimi-k2.5:web",
            messages: [{ role: "user", content: "Hello, what model are you?" }],
            max_tokens: 5000,
          },
          null,
          2,
        ),
      },
      {
        method: "POST",
        path: "/inference/v1/chat/completions",
        label: "System Prompt",
        description: "Chat with system prompt. Set persona, tone, constraints",
        auth: true,
        body: JSON.stringify(
          {
            model: "kimi-k2.5:web",
            messages: [
              {
                role: "system",
                content:
                  "You are a concise technical writer. Answer in 2-3 sentences max. Use bullet points for lists. Never use filler words.",
              },
              {
                role: "user",
                content:
                  "Explain how MOR staking works on the Morpheus network.",
              },
            ],
            max_tokens: 5000,
          },
          null,
          2,
        ),
      },
      {
        method: "POST",
        path: "/inference/v1/chat/completions",
        label: "Structured Output",
        description: "Force JSON output with a system prompt schema",
        auth: true,
        body: JSON.stringify(
          {
            model: "kimi-k2.5:web",
            messages: [
              {
                role: "system",
                content:
                  'You are a data extraction API. Always respond with valid JSON only, no markdown, no explanation. Schema: {"name": string, "category": string, "sentiment": "positive"|"negative"|"neutral", "keywords": string[]}',
              },
              {
                role: "user",
                content:
                  'Extract structured data from this review: "The new DRM3 Pistachio SDK is incredibly fast. Session staking is seamless and the provenance receipts give me confidence in data integrity. Only downside is the documentation could be more detailed."',
              },
            ],
            max_tokens: 5000,
          },
          null,
          2,
        ),
      },
      {
        method: "POST",
        path: "/inference/v1/chat/completions",
        label: "Multi-turn",
        description: "Conversation with history. Model remembers context",
        auth: true,
        body: JSON.stringify(
          {
            model: "kimi-k2.5:web",
            messages: [
              { role: "system", content: "You are a helpful assistant." },
              { role: "user", content: "What is the capital of France?" },
              { role: "assistant", content: "The capital of France is Paris." },
              { role: "user", content: "What is its population?" },
            ],
            max_tokens: 5000,
          },
          null,
          2,
        ),
      },
    ],
  },
  {
    group: "Data",
    items: [
      {
        method: "GET",
        path: "/admin/api/sessions",
        label: "Sessions",
        description: "Active staked sessions with pricing",
        auth: false,
      },
      {
        method: "GET",
        path: "/admin/api/models",
        label: "Models",
        description: "Available models from marketplace",
        auth: false,
      },
      {
        method: "GET",
        path: "/admin/api/wallet",
        label: "Wallet",
        description: "MOR/ETH balances and wallet address",
        auth: false,
      },
      {
        method: "GET",
        path: "/admin/api/marketplace",
        label: "Marketplace",
        description: "Cached marketplace data (providers, bids)",
        auth: false,
      },
      {
        method: "GET",
        path: "/admin/api/keys",
        label: "API Keys",
        description: "List provisioned API keys",
        auth: false,
      },
      {
        method: "GET",
        path: "/admin/api/logs",
        label: "Recent Logs",
        description: "Structured SDK logs",
        auth: false,
      },
    ],
  },
  {
    group: "Health",
    items: [
      {
        method: "GET",
        path: "/inference/health",
        label: "Health Check",
        description: "Service status, session pool, cache state",
        auth: false,
      },
    ],
  },
  {
    group: "Sessions",
    items: [
      {
        method: "GET",
        path: "/admin/api/sessions",
        label: "List Sessions",
        description: "Active staked sessions with pricing",
        auth: false,
      },
      {
        method: "POST",
        path: "/admin/api/sessions",
        label: "Create Session",
        description: "Open a new session (stake MOR)",
        auth: false,
        body: JSON.stringify({ model: "kimi-k2.5:web", stake: 5 }, null, 2),
      },
    ],
  },
  {
    group: "Wallet",
    items: [
      {
        method: "GET",
        path: "/admin/api/wallet",
        label: "Balances",
        description: "MOR/ETH balances and wallet address",
        auth: false,
      },
      {
        method: "GET",
        path: "/admin/api/wallet/stakes-on-hold",
        label: "Locked Stakes",
        description: "Stakes pending release",
        auth: false,
      },
    ],
  },
  {
    group: "Keys",
    items: [
      {
        method: "GET",
        path: "/admin/api/keys",
        label: "List Keys",
        description: "API keys for gateway mode",
        auth: false,
      },
      {
        method: "POST",
        path: "/admin/api/keys",
        label: "Create Key",
        description: "Provision a new API key",
        auth: false,
        body: JSON.stringify({ name: "my-app", role: "inference" }, null, 2),
      },
    ],
  },
];

export const CATEGORY_NAMES = ENDPOINTS.map((g) => g.group);
