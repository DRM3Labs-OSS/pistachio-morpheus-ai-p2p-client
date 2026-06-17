# Morpheus Network Model Rankings

> Last updated: 2026-05-06. Rankings based on parameter count, benchmark performance, and observed network usage.

## Rankings

| Rank | Model | Family | Parameters | Tier | Notes |
|------|-------|--------|-----------|------|-------|
| 1 | qwen3-235b | Qwen 3 | 235B | Frontier | Alibaba flagship. Competes with GPT-4o, Claude Sonnet. |
| 2 | qwen3-coder-480b-a35b-instruct | Qwen 3 | 480B (35B active MoE) | Frontier/Code | Largest MoE on the network. Code-specialized. |
| 3 | kimi-k2.5 | Kimi K2 | Large | Frontier | Moonshot AI. Strong reasoning, multilingual. Most-used model on network (24K sessions). |
| 4 | kimi-k2-thinking | Kimi K2 | Large | Frontier/Reasoning | Chain-of-thought variant. Slower, more accurate on complex tasks. |
| 5 | hermes-3-llama-3.1-405b | Llama 3.1 | 405B | Frontier | Meta 405B + Nous Hermes fine-tune. |
| 6 | gpt-oss-120b | GPT-OSS | 120B | Strong | Open-source GPT variant. Solid general purpose. |
| 7 | glm-5 | GLM 5 | Large | Strong | Zhipu AI (ChatGLM) latest generation. |
| 8 | MiniMax-M2.5 | MiniMax | Large | Strong | Chinese AI lab. Good at long-context tasks. |
| 9 | llama-3.3-70b | Llama 3.3 | 70B | Mid-tier | Meta workhorse. Fast, reliable. Most battle-tested on Morpheus. |
| 10 | mistral-31-24b | Mistral | 24B | Mid-tier | Mistral's efficient model. Good speed/quality tradeoff. |
| 11 | qwen3-next-80b | Qwen 3 | 80B | Mid-tier | Mid-range Qwen. Good balance of speed and quality. |
| 12 | glm-4.7-thinking | GLM 4.7 | Medium | Mid-tier/Reasoning | Chain-of-thought variant of GLM 4.7. |
| 13 | glm-4.7 | GLM 4.7 | Medium | Mid-tier | Zhipu previous gen. Solid all-rounder. |
| 14 | glm-4.7-flash | GLM 4.7 | Medium | Fast | Speed-optimized GLM. Lower quality, faster responses. |
| 15 | glm-4.6 | GLM 4.6 | Medium | Older | Previous generation GLM. |
| 16 | venice-uncensored | Mistral 7B | 7B | Uncensored | Mistral 7B base, no content filters. |
| 17 | hermes-4-14b | Hermes 4 | 14B | Small | Nous fine-tune. Fast but limited. Provider has been unreliable. |
| 18 | qwen3-4b | Qwen 3 | 4B | Small | Tiny. Fast responses, limited reasoning. |
| 19 | llama-3.2-3b | Llama 3.2 | 3B | Tiny | Meta's smallest. Simple tasks only. |

## :web Variants

Models with a `:web` suffix (e.g., `kimi-k2.5:web`, `llama-3.3-70b:web`) are the same model with web search and tool-use capabilities enabled. Same quality, different feature set. The `:web` variant can cite sources and access current information.

## Observations

- **kimi-k2.5** leads network usage by a wide margin despite not being the largest model. Fast inference and reliable provider.
- **llama-3.3-70b** is the safest bet for gateway operators. Well-tested, predictable performance, multiple providers have served it.
- The **GLM family** (4.6, 4.7, 4.7-flash, 4.7-thinking, 5) has many variants. GLM-5 is the latest; older versions are still available.
- **qwen3-coder-480b-a35b-instruct** is a Mixture-of-Experts model. 480B total parameters but only 35B active per inference. Excellent for code tasks.
- **venice-uncensored** exists for use cases requiring unfiltered output. Not recommended for production gateways serving customers.
- **hermes-4-14b** has had provider reliability issues. Use with caution.

## External Model Rankings

For broader model comparisons beyond what's on Morpheus:

- **Chatbot Arena** (LMSYS) — community-voted head-to-head rankings: https://chat.lmsys.org/?leaderboard
- **Open LLM Leaderboard** (Hugging Face) — benchmark-based open model rankings: https://huggingface.co/spaces/open-llm-leaderboard/open_llm_leaderboard
- **Artificial Analysis** — speed, quality, and cost comparisons: https://artificialanalysis.ai/leaderboards/models
- **LMArena** — real user preference data: https://lmarena.ai/

## How to Choose

| Use Case | Recommended Models |
|----------|-------------------|
| General chat / assistant | kimi-k2.5, llama-3.3-70b, qwen3-235b |
| Code generation | qwen3-coder-480b-a35b-instruct, qwen3-235b |
| Complex reasoning | kimi-k2-thinking, glm-4.7-thinking |
| Fast responses (latency-sensitive) | mistral-31-24b, glm-4.7-flash, qwen3-4b |
| Long documents / context | MiniMax-M2.5, qwen3-235b |
| Web search / citations | Any `:web` variant |
| Uncensored / unfiltered | venice-uncensored |
