# Provider Throughput Benchmark

The benchmark tests a provider's sustained inference throughput: how many output tokens it can reliably generate, how fast, and at what success rate.

## What It Does

1. Discovers available models (or uses `--models` to target specific ones)
2. Claims 1 lane per model from existing staked sessions
3. Sends sequential requests per model for the configured duration
4. Records per-request results: prompt tokens, output tokens, prompt size in bytes, latency, error
5. Releases all claims
6. Prints a summary and optionally writes structured JSON

## Quick Start

```bash
# Default: auto-detect models, 512 max output tokens, 60s per model
pistachio benchmark --url https://your-gateway

# With API key
pistachio benchmark --url https://your-gateway --api-key pst_yourkey
```

## Ramp-Up Test

Test increasing output token levels to find the provider's ceiling:

```bash
pistachio benchmark --url https://your-gateway --max-tokens 250 --output 250tok.json
pistachio benchmark --url https://your-gateway --max-tokens 500 --output 500tok.json
pistachio benchmark --url https://your-gateway --max-tokens 750 --output 750tok.json
pistachio benchmark --url https://your-gateway --max-tokens 1000 --output 1000tok.json
```

Generate an HTML report from the results:

```bash
npx tsx scripts/generate-report.ts 250tok.json 500tok.json 750tok.json 1000tok.json \
  --title "Provider Ramp-Up Test" > report.html
```

## What max_tokens Means

`max_tokens` controls the maximum number of **output (completion) tokens** the provider generates per request. It does not include prompt tokens. Prompt tokens depend on the input text and are reported separately.

Example: `--max-tokens 500` with a 200-word prompt produces ~65 prompt tokens + up to 500 completion tokens = ~565 total tokens per request.

## Flags

| Flag | Description | Default |
|------|-------------|---------|
| `--url` | Gateway URL to benchmark | `http://localhost:19377` |
| `--api-key` | API key (or set `PISTACHIO_API_KEY` env) | env |
| `--max-tokens` | Max output tokens per request | 512 |
| `--duration` | Test duration per model (seconds) | 60 |
| `--timeout` | Per-request timeout (ms) | 180,000 |
| `--lanes` | Lanes to claim per model (0 = all available) | 1 |
| `--max-models` | Max models to test | 4 |
| `--delay` | Delay between requests (ms) | 0 |
| `--models` | Specific models, comma-separated | auto-detect |
| `--output` | Write structured JSON to file | — |

## Understanding the Output

### CLI Output

Each request prints one line:

```
  mistral-31-24b: req #1 OK 4311ms [prompt=57tok/279B, output=250tok, total=307tok] **Symmetric and...
  qwen3-next-80b: req #4 FAIL 90002ms — Timeout after 90002ms — provider did not respond
```

- **prompt=57tok/279B**: 57 prompt tokens from 279 bytes of input text
- **output=250tok**: completion tokens generated
- **total=307tok**: prompt + completion

### Error Messages

| Error | What It Means |
|-------|---------------|
| Timeout after Xms — provider did not respond | Provider accepted the connection but never started generating. LLM backend is overloaded or hung. |
| 429 session_busy — session is processing another request | A prior request timed out and the provider's session semaphore is still locked. Cascade from a timeout. |
| 500 provider_model_error — provider can't serve this model | The provider explicitly rejected the request. Backend for this model is down. |

### JSON Output

`--output results.json` writes structured data for reports and analysis:

- **config**: URL, max_tokens, duration, timeout, lanes, delay
- **prompts**: exact prompt text used (3 rotating prompts)
- **claims**: model, claim_id, session_id, provider endpoint
- **requests**: per-request model, status, latency_ms, prompt_tokens, completion_tokens, prompt_bytes, prompt_index, content_preview, error
- **models**: per-model aggregates (success_rate, avg_latency, p50, p95, tokens_per_min)
- **totals**: overall aggregates

## Prerequisites

- Active staked sessions on the target gateway (the benchmark claims from existing sessions, it does not stake new ones)
- For remote gateways: API key (`--api-key` or `PISTACHIO_API_KEY` env)

## Tips

- **Start at 250, work up.** Don't start at 1000 — if the provider is unstable, high token levels will timeout and you'll wait up to the per-request `--timeout` (default 180s) per failure with no data.
- **Use `--lanes 1`** (default) for token ceiling tests. Multiple lanes introduce concurrent saturation as a confounding variable.
- **Use `--lanes 0`** for concurrent throughput tests. Claims all available lanes and runs them in parallel.
- **Watch for cascading 429s.** If you see hundreds of 429 errors at 0ms latency, a prior timeout locked the session semaphore. Wait 2–3 minutes for the provider to release it, then try again.
- **JSON is reproducible.** The JSON captures everything needed to regenerate the report or compare runs.
