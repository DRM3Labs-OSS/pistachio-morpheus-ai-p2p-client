# Model Selection & Reasoning

> Backlog proposal. This is not the current public API surface.

Current code has catalog filtering and internal selection strategies, but the `/v1/select`, `/v1/select-and-validate`, and `/v1/batch-select` endpoints below are proposal examples, not shipped routes. Current shipped routes are documented in [../../architecture/pistachio/api-surface.md](../../architecture/pistachio/api-surface.md).

---

## Why This Layer Exists

1. **Caller doesn't need to know models** - Request "fast code model" not "qwen-2.5-coder-32b"
2. **Automatic degradation** - Model goes unhealthy? Selection routes around it
3. **Best session routing** - Picks healthiest, fastest session automatically
4. **Audit trail** - Every selection is explainable and debuggable
5. **Testable** - Playground UI lets you experiment without spending tokens
6. **Single round-trip** - No select→fetch→run race condition (atomic selection + execution)

Without this layer, the client would need to:
- Query catalog, query sessions, pick one, hope it's still available, handle errors, retry
- That's 3-4 round trips minimum, with race conditions between them

With this layer: One call. Done.

---

## Quick Start

See it working in one curl:

```bash
# Select a fast Qwen model, validate it works, get full reasoning
curl -X POST http://localhost:3030/v1/select-and-validate \
  -H "Content-Type: application/json" \
  -d '{
    "filter": {"family": "qwen", "speed_tier": "fast"},
    "strategy": "HealthFirst",
    "validate": true
  }'

# Response includes: model, session, reasoning, validation result
{
  "model": "qwen3-235b",
  "session_id": "0x7c2a...",
  "reasoning": { ... },
  "validation": { "passed": true, "latency_ms": 823 }
}
```

---

## The Problem

You have 40 lanes across 37 models. A request comes in for "a medium context, fast Qwen model." How do you pick?

**Current state:** First available. No intelligence. No explanation.

**Target state:** Smart selection with full reasoning audit trail.

---

## Selection Levels

### Level 1: Model Selection

"Which model fits my criteria?"

**Filter by:**
- Family (llama, qwen, mistral, hermes, glm, etc.)
- Size (tiny → massive based on parameter count)
- Context tier (small <8K, medium 8-32K, large 32-64K, huge 64K+)
- Speed tier (fast, balanced, quality)
- Capabilities (structured_output, reasoning, code, vision, etc.)
- Health status (healthy, degraded, broken, unknown)
- Availability (has lanes, success rate threshold)

**Selection strategies:**
- `First` - Deterministic, first match
- `Random` - Random among candidates
- `Fastest` - Lowest latency from probed data
- `MostCapacity` - Most available lanes
- `HealthFirst` - Prioritize by health status
- `RoundRobin` - Stateful rotation

### Level 2: Session Selection

"Which stake/session should handle this request?"

When you have 3 stakes on `llama-3.3-70b`, which session runs the request?

**Current:** First available (dumb)

**Proposed:** Composite scoring *(under consideration)*

```
score = (0.6 × performance) + (0.25 × provider_health) + (0.15 × freshness)
```

> ⚠️ **Open question:** Is composite scoring worth the complexity? Simpler alternatives:
> - Just use success rate (performance only)
> - Round-robin across healthy sessions
> - Random among sessions above health threshold
>
> Composite scoring adds configurability but also cognitive overhead.

**If we do composite scoring, weights would be configurable:**

```json
{
  "selection_weights": {
    "performance": 0.6,
    "provider_health": 0.25,
    "freshness": 0.15
  }
}
```

Different deployments may want different priorities:
- "Maximize quality" → high performance
- "Maximize resilience" → high provider_health
- "Minimize cold starts" → high freshness

### Scoring Formulas

**Performance Score:**
```
performance = success_rate × (1 - normalized_latency)
normalized_latency = min(avg_latency_ms / 5000, 1.0)
```

**Freshness Score:**
```
freshness = 1 - min(time_since_last_use / 1_hour, 1.0)

Recent use → higher score (session is "warm")
```

**Provider Health Score:**
```
provider_health = aggregate success_rate across all sessions for this provider
```

### Session Safety Rules

**Minimum TTL Buffer:**
```rust
const MIN_SESSION_TTL_MINUTES: u64 = 10;

// For long inference tasks, increase buffer
if expected_duration_ms > 60_000 {
    min_ttl_minutes = 30;
}
```

Don't select sessions expiring in < 10 minutes. Risk of expiry mid-request.

**Circuit Breaker:**
- 3 consecutive failures → deprioritize session for 5 minutes
- After cooldown, try again with reduced priority
- Provider-level circuit breaker: if provider fails across multiple sessions, deprioritize ALL sessions with that provider

### Level 3: Validation

"Is this session actually working?"

After selection, optionally run a quick sanity check:

```
Prompt: "What is {random_a} minus {random_b}? Reply with just the number."
Example: "What is 847 minus 293? Reply with just the number."
Expected: "554"
```

Why random math instead of 2+2:
- Can't be cached/memorized
- Requires actual computation
- Single token response (fast)
- Easy to verify programmatically
- Numbers regenerated each time (truly random)

**Validation Caching:**
```
Pass → Cache for 5 minutes (session is warm, don't re-validate)
Fail → Immediate circuit break, no cache, try next session
```

**Validation Failure Path:**
```json
{
  "validation": {
    "passed": false,
    "actual": "I cannot perform mathematical calculations",
    "action_taken": "circuit_breaker_triggered",
    "fallback_session": "0x9a3...",
    "fallback_validation": {
      "passed": true,
      "latency_ms": 912
    }
  }
}
```

On validation failure: circuit-break session, try next best candidate, return the successful fallback.

---

## Request Patterns

### Strict Schema Validation

**Conflicting options are rejected, not silently resolved.**

If your request doesn't make sense, you get an error:

```json
// BAD: Both model and filter specified
{
  "model": "llama-3.3-70b",
  "filter": {"family": "qwen"}
}

// Response:
{
  "error": {
    "type": "conflicting_options",
    "message": "Cannot specify both 'model' and 'filter'. Pick one.",
    "conflicting_fields": ["model", "filter"]
  }
}
```

```json
// BAD: Model doesn't match filter
{
  "model": "llama-3.3-70b",
  "filter": {"family": "llama"}  // Redundant, use model or filter, not both
}

// Response: Same error
```

**Valid patterns:**
- `model` only → exact model lookup
- `models` array → priority list, try in order
- `filter` only → filter-based selection
- `session_id` only → specific session (implies model)
- `model` + `session_id` → specific session, model verified
- `fallback` array → ordered fallback chain (advanced)

**Invalid patterns (will error):**
- `model` + `filter` → ambiguous
- `filter` + `session_id` → conflicting (session implies specific model)
- Empty request → nothing to select
- Fallback entry with `model` + `filter` → same rules apply per entry

```json
// BAD: Fallback entry with conflicting options
{
  "fallback": [
    { "model": "qwen3-235b", "filter": {"family": "llama"} }  // ERROR
  ]
}
```

This is intentional. Silent precedence rules create confusion and bugs.

---

### 1. Exact Model Match

```json
{
  "model": "llama-3.3-70b"
}
```

Straightforward lookup. Still needs session selection.

### 2. Category Filter

```json
{
  "filter": {
    "context_tier": "medium",
    "speed_tier": "fast",
    "family": "qwen"
  },
  "strategy": "HealthFirst"
}
```

"Give me a medium context, fast Qwen model."

### 3. Capability Filter

```json
{
  "filter": {
    "capabilities": ["structured_output", "code"],
    "health_min": "degraded"
  },
  "strategy": "Fastest"
}
```

"Give me the fastest model that supports JSON output and code."

### 4. Specific Session

```json
{
  "model": "llama-3.3-70b",
  "session_id": "0x7c2a..."
}
```

"Use this exact session." Useful for debugging.

### 5. Priority Model List

```json
{
  "models": ["qwen3-4b", "qwen3-235b:web", "llama-3.3-70b"]
}
```

"Try these in order. First one with an available lane wins."

Clean and simple. Perfect for workflows where you know your preferred models.

### 6. Fallback Chain (Advanced)

```json
{
  "fallback": [
    { "model": "qwen3-235b" },
    { "model": "llama-3.3-70b" },
    { "filter": { "speed_tier": "fast" }, "strategy": "HealthFirst" }
  ]
}
```

"Try qwen3-235b, else llama-3.3-70b, else any fast healthy model."

Use this when you want to mix exact models with filter-based fallbacks. The `models` array is shorthand for the common case where all entries are exact model names.

**Fallback execution details:**

```json
{
  "reasoning": {
    "fallback_path": [
      {"step": 1, "target": "qwen3-235b", "result": "skipped", "reason": "0 available lanes"},
      {"step": 2, "target": "llama-3.3-70b", "result": "selected", "reason": "3 available lanes"}
    ]
  }
}
```

### 7. Batch Selection (for Load Testing)

```json
{
  "filter": { "speed_tier": "fast" },
  "strategy": "MostCapacity",
  "count": 50
}
```

Reserve N sessions across best candidates. Returns deduplicated list.

```rust
/// Reserve N lanes across M best candidates
pub async fn batch_select(
    filter: &ModelFilter,
    count: usize,
    strategy: SelectionStrategy,
) -> Vec<SelectionResult>
```

For load tests needing 100 concurrent requests, batch_select avoids 100 individual selection calls.

---

## Reasoning Output

Every selection returns an explanation:

```json
{
  "model": "qwen3-235b",
  "session_id": "0x7c2a...",
  "provider_address": "0x1234...",
  "reasoning": {
    "request_summary": "medium context, fast, qwen family",
    "filter_stage": {
      "total_models": 37,
      "after_family_filter": 8,
      "after_context_filter": 5,
      "after_speed_filter": 3,
      "after_availability_filter": 2,
      "candidates": ["qwen3-235b", "qwen-2.5-coder-32b"]
    },
    "strategy_applied": "HealthFirst",
    "why_this_model": "Highest success rate (92.3%) among 2 candidates",
    "why_this_session": "Highest composite score (0.82) - 95% provider health, recently used",
    "session_score": {
      "performance": 0.89,
      "provider_health": 0.95,
      "freshness": 0.45,
      "composite": 0.82
    },
    "alternatives": [
      {
        "model": "qwen-2.5-coder-32b",
        "reason_not_selected": "Lower success rate (87.1%)"
      }
    ],
    "eliminated": [
      {
        "model": "qwen3-30b-a3b",
        "reason": "No available lanes (0/0)",
        "how_close": 0.85
      }
    ]
  },
  "validation": {
    "prompt": "What is 847 minus 293? Reply with just the number.",
    "expected": "554",
    "actual": "554",
    "passed": true,
    "latency_ms": 823,
    "tokens": 1,
    "cached": false
  }
}
```

**Note:** `eliminated` list is truncated to top 5, sorted by `how_close` (how close they came to selection).

### Error Cases

When no models match:

```json
{
  "error": {
    "type": "no_candidates",
    "message": "No models matched filter",
    "filter_applied": {
      "family": "deepseek",
      "speed_tier": "fast",
      "capabilities": ["vision"]
    },
    "filter_funnel": {
      "total_models": 37,
      "after_family_filter": 2,
      "after_speed_filter": 1,
      "after_capability_filter": 0
    },
    "closest_matches": [
      {
        "model": "deepseek-r1",
        "missing": ["speed_tier: fast (is 'quality')", "capability: vision"]
      },
      {
        "model": "llama-3.2-90b-vision",
        "missing": ["family: deepseek (is 'llama')"]
      }
    ],
    "suggestion": "No DeepSeek models have vision. Try: llama-3.2-90b-vision"
  }
}
```

### Typed Error Enum

All selection errors are typed for programmatic handling:

```rust
/// Selection-specific errors with full context
pub enum SelectionError {
    /// Request has conflicting options (e.g., model + filter)
    ConflictingOptions {
        message: String,
        conflicting_fields: Vec<String>,
    },

    /// No models matched the filter criteria
    NoCandidates {
        filter: ModelFilter,
        funnel: FilterFunnel,
        closest: Vec<ClosestMatch>,
        suggestion: Option<String>,
    },

    /// Model exists but all sessions are in use
    NoAvailableLanes {
        model: String,
        total_lanes: u32,
        in_use: u32,
        retry_after_ms: Option<u64>,
    },

    /// Requested specific session that doesn't exist
    SessionNotFound {
        session_id: String,
    },

    /// Session exists but has expired
    SessionExpired {
        session_id: String,
        expired_at: u64,
    },

    /// Session exists but TTL is below minimum threshold
    SessionExpiringTooSoon {
        session_id: String,
        expires_in_secs: u64,
        min_required_secs: u64,
    },

    /// Validation prompt failed (wrong answer or no response)
    ValidationFailed {
        session_id: String,
        expected: String,
        actual: String,
        fallback_attempted: bool,
    },

    /// Session is circuit-broken due to consecutive failures
    CircuitBroken {
        session_id: String,
        consecutive_failures: u32,
        broken_until: u64,
    },

    /// Provider-level circuit breaker triggered
    ProviderCircuitBroken {
        provider_address: String,
        affected_sessions: Vec<String>,
        broken_until: u64,
    },

    /// All fallback options exhausted
    AllFallbacksFailed {
        attempts: Vec<FallbackAttempt>,
    },
}

pub struct FallbackAttempt {
    pub step: usize,
    pub target: String,           // model name or "filter: {...}"
    pub result: FallbackResult,
    pub error: Option<String>,
}

pub enum FallbackResult {
    Selected,
    Skipped,
    Failed,
}

pub struct ClosestMatch {
    pub model: String,
    pub missing: Vec<String>,     // What filter criteria it failed
    pub how_close: f64,           // 0.0-1.0, how close to matching
}

pub struct FilterFunnel {
    pub total_models: u32,
    pub after_family: u32,
    pub after_context: u32,
    pub after_speed: u32,
    pub after_capabilities: u32,
    pub after_health: u32,
    pub after_availability: u32,
}
```

**Error codes for API responses:**

| Code | Type | When |
|------|------|------|
| `conflicting_options` | ConflictingOptions | Request has both model+filter, filter+session_id, etc. |
| `no_candidates` | NoCandidates | Filter matches 0 models |
| `no_available_lanes` | NoAvailableLanes | Model exists but all sessions busy |
| `session_not_found` | SessionNotFound | Specific session_id doesn't exist |
| `session_expired` | SessionExpired | Session exists but past expiry |
| `session_expiring_too_soon` | SessionExpiringTooSoon | Session TTL below threshold |
| `validation_failed` | ValidationFailed | Math check returned wrong answer |
| `circuit_broken` | CircuitBroken | Session deprioritized after failures |
| `provider_circuit_broken` | ProviderCircuitBroken | Entire provider deprioritized |
| `all_fallbacks_failed` | AllFallbacksFailed | Fallback chain exhausted |

### Integration with /v1/chat/completions

Reasoning is returned in an underscore-prefixed field (OpenAI-compatible clients ignore these):

```json
{
  "id": "chatcmpl-...",
  "object": "chat.completion",
  "choices": [...],
  "usage": {...},
  "_selection": {
    "model": "qwen3-235b",
    "session_id": "0x7c2...",
    "provider_address": "0x1234...",
    "reasoning": {...}
  }
}
```

Request with `"include_reasoning": true` to get the `_selection` field.

---

## Three-Level Catalog Architecture

The catalog collapses three data sources:

### Static Layer (JSON files)
- Model ID, display name
- Context window, max output
- Capabilities, modes
- Speed tier, context tier
- Immutable unless catalog updated

### Probed Layer (Runtime observations)
- Health status (from recent requests)
- Success rate, average latency
- Last verified timestamp
- Test results
- Updates in-memory during runtime
- **Can persist to JSON for cross-session learning:**

```json
{
  "id": "qwen3-235b",
  "probed": {
    "success_rate": 0.923,
    "avg_latency_ms": 847,
    "request_count": 1523,
    "last_updated": "2026-03-07T14:30:00Z"
  }
}
```

### Wallet Layer (Blockchain state)
- Session count per model (your stakes)
- Available lanes (total - in_use)
- Expires at timestamps
- Stake amounts
- Provider addresses per session
- Refreshed from contracts periodically

**Enriched Model = Static + Probed + Wallet**

```rust
pub struct EnrichedModel {
    // Static
    pub id: String,
    pub display_name: String,
    pub context_window: u32,
    pub capabilities: Vec<Capability>,

    // Probed
    pub status: HealthStatus,
    pub success_rate: f64,
    pub avg_latency_ms: u64,

    // Wallet
    pub lanes: u32,
    pub available_lanes: u32,
    pub sessions: Vec<SessionSummary>,
}
```

---

## Session Metrics Tracking

Per-session performance tracking enables intelligent selection:

```rust
pub struct SessionMetrics {
    pub session_id: String,
    pub model_id: String,
    pub provider_address: String,  // For provider-level circuit breaking

    // Counts (rolling window - last 100 requests)
    pub recent_requests: VecDeque<RequestOutcome>,
    pub success_count: u32,
    pub failure_count: u32,

    // Performance (exponential moving average)
    pub weighted_success_rate: f64,  // EMA with decay
    pub weighted_latency_ms: f64,
    pub decay_factor: f64,           // e.g., 0.95 per request

    // Recency
    pub last_used: Instant,
    pub last_success: Instant,
    pub last_failure: Instant,

    // Circuit breaker
    pub consecutive_failures: u32,
    pub is_circuit_broken: bool,     // 3+ consecutive failures
    pub circuit_broken_until: Option<Instant>,  // Cooldown period
}

pub struct RequestOutcome {
    pub timestamp: Instant,
    pub success: bool,
    pub latency_ms: u64,
}
```

**Metrics windowing:** Old failures from 2 days ago shouldn't drag down the score. Use either:
- Rolling window (last 100 requests)
- Exponential decay (recent requests weighted more heavily)

**Cold session warmup:** Sessions unused for 6+ hours get a single warmup request before scoring latency. This handles cold-start latency spikes.

---

## Performance Budgets

| Operation | Expected Latency |
|-----------|------------------|
| Selection (filter + score) | < 50ms |
| Validation prompt | 500-2000ms |
| Full select-and-validate | 550-2050ms |

Selection should be fast. Validation adds latency but proves session is live.

---

## API Endpoints

### `POST /v1/select`

Selection without inference. Returns model + session + reasoning.

```bash
curl -X POST http://localhost:3030/v1/select \
  -H "Content-Type: application/json" \
  -d '{
    "filter": {"family": "qwen", "speed_tier": "fast"},
    "strategy": "HealthFirst"
  }'
```

### `POST /v1/select-and-validate`

Selection + validation prompt. Proves the session works.

```bash
curl -X POST http://localhost:3030/v1/select-and-validate \
  -H "Content-Type: application/json" \
  -d '{
    "model": "llama-3.3-70b",
    "validate": true
  }'
```

### `POST /v1/batch-select`

Batch selection for load testing.

```bash
curl -X POST http://localhost:3030/v1/batch-select \
  -H "Content-Type: application/json" \
  -d '{
    "filter": {"speed_tier": "fast"},
    "strategy": "MostCapacity",
    "count": 50
  }'
```

### `POST /v1/chat/completions`

Standard chat with optional reasoning in response metadata.

```bash
curl -X POST http://localhost:3030/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "llama-3.3-70b",
    "messages": [{"role": "user", "content": "Hello"}],
    "include_reasoning": true
  }'
```

### Full Chat + Filter + System Prompt

Complete example with filter-based selection and system prompt:

```bash
curl -X POST http://localhost:3030/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "filter": {
      "family": "qwen",
      "speed_tier": "fast",
      "capabilities": ["structured_output"]
    },
    "strategy": "HealthFirst",
    "messages": [
      {"role": "system", "content": "You are a helpful coding assistant. Always respond with working code examples."},
      {"role": "user", "content": "Write a Python function to calculate fibonacci numbers"}
    ],
    "max_tokens": 1000,
    "include_reasoning": true
  }'
```

When using `filter` instead of `model`, the SDK:
1. Runs the filter pipeline
2. Selects best model via strategy
3. Claims a session atomically
4. Executes the chat
5. Returns response with `_selection` metadata

---

## Atomicity

**Problem:** If `/v1/select` returns a session, by the time you call `/v1/chat/completions`, that session might be claimed by another concurrent request.

**Solution:**

| Endpoint | Behavior |
|----------|----------|
| `/v1/select` | **Soft reservation** - 5 second TTL, advisory only. For testing/debugging. |
| `/v1/chat/completions` with `filter` | **Atomic select+claim+run** - No race condition. |
| `/v1/chat/completions` with `model` | **Atomic claim+run** - Session selected and claimed atomically. |

**Recommendation:**
- Use `/v1/select` for testing and debugging filter configurations
- Use `/v1/chat/completions` with `filter` or `model` for production
- Add `include_reasoning: true` when you need the audit trail

---

## UI: Filter Playground

Interactive filter builder with live preview. This is where you experiment:

```
┌───────────────────────────────────────────────────────────────────┐
│  Filter Playground                                                 │
├────────────────────────────┬──────────────────────────────────────┤
│  BUILD YOUR FILTER         │  LIVE PREVIEW (updates as you type)  │
│  ┌──────────────────────┐  │                                      │
│  │ Family:              │  │  37 total → 8 family → 5 context     │
│  │ [Any ▼] [Qwen ▼] [+] │  │  → 3 speed → 2 available             │
│  │                      │  │                                      │
│  │ Context:             │  │  Candidates:                         │
│  │ ○ Any ○ S ● M ○ L ○ H│  │  ┌────────────────────────────────┐  │
│  │                      │  │  │ ✓ qwen3-235b                   │  │
│  │ Speed:               │  │  │   22 lanes │ 92% health │ 0.8s │  │
│  │ ● Fast ○ Bal ○ Qual  │  │  │                                │  │
│  │                      │  │  │ ✓ qwen-2.5-coder-32b           │  │
│  │ Capabilities:        │  │  │   4 lanes │ 87% health │ 1.1s  │  │
│  │ ☑ structured_output  │  │  │                                │  │
│  │ ☐ reasoning          │  │  │ ✗ qwen3-30b-a3b (no lanes)     │  │
│  │ ☐ code               │  │  │   greyed out                   │  │
│  │ ☐ vision             │  │  └────────────────────────────────┘  │
│  └──────────────────────┘  │                                      │
│                            │  Strategy: [HealthFirst ▼]           │
│                            │                                      │
│                            │  WOULD SELECT:                       │
│                            │  qwen3-235b                          │
│                            │  Session: 0x7c2a... (2.3d left)      │
│                            │  Provider: 0x1234... (95% health)    │
├────────────────────────────┴──────────────────────────────────────┤
│  ACTIONS                                                           │
│  ┌─────────────────────────────────────────────────────────────┐  │
│  │ [Select Only]  [Select + Validate]  [Select + Run Prompt]  │  │
│  └─────────────────────────────────────────────────────────────┘  │
│                                                                    │
│  Prompt (for Select + Run):                                        │
│  ┌─────────────────────────────────────────────────────────────┐  │
│  │ System: You are a helpful assistant.                        │  │
│  │ User: Hello, what can you do?                               │  │
│  └─────────────────────────────────────────────────────────────┘  │
├────────────────────────────────────────────────────────────────────┤
│  REASONING (click to expand)                                       │
│  ┌─────────────────────────────────────────────────────────────┐  │
│  │ ▶ Filter funnel: 37 → 8 → 5 → 3 → 2                        │  │
│  │ ▶ Strategy: HealthFirst                                     │  │
│  │ ▶ Why qwen3-235b: Highest success rate (92.3%)             │  │
│  │ ▶ Why this session: Expires soonest (2.3 days)             │  │
│  │ ▶ Alternatives: qwen-2.5-coder-32b (87.1%)                 │  │
│  └─────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────┘
```

**Three modes:**
- **Select Only** - Dry run, see what would be picked (no tokens spent)
- **Select + Validate** - Dry run + math check (proves session is live)
- **Select + Run Prompt** - Actually send the prompt, get response

---

## UI: Selection Tests Page

Predefined test scenarios with batch execution:

```
┌─────────────────────────────────────────────────────────────┐
│  Selection Tests                                             │
├─────────────────────────────────────────────────────────────┤
│  Test Cases:                                                 │
│  ┌─────────────────────────────────────────────────────────┐│
│  │ ☑ Exact model: llama-3.3-70b                           ││
│  │ ☑ Family filter: "Any Qwen model"                      ││
│  │ ☑ Category filter: "Medium context, fast"              ││
│  │ ☑ Capability filter: "Needs structured_output"         ││
│  │ ☐ Specific session: Select from dropdown               ││
│  │ ☐ Fallback chain: qwen → llama → any fast              ││
│  └─────────────────────────────────────────────────────────┘│
│                                                              │
│  [Run Selected]  [Run All]                                   │
│                                                              │
│  Results:                                                    │
│  ┌────────┬─────────────┬───────────┬─────────┬───────────┐ │
│  │ Test   │ Model Found │ Session   │ Valid?  │ Latency   │ │
│  ├────────┼─────────────┼───────────┼─────────┼───────────┤ │
│  │ Exact  │ llama-3.3.. │ 0xa3b..   │ ✅ 554  │ 1.2s      │ │
│  │ Family │ qwen3-235b  │ 0x7c2..   │ ✅ 554  │ 0.8s      │ │
│  │ ...    │ ...         │ ...       │ ...     │ ...       │ │
│  └────────┴─────────────┴───────────┴─────────┴───────────┘ │
│                                                              │
│  Click row to expand reasoning:                              │
│  ┌─────────────────────────────────────────────────────────┐│
│  │ Request: "medium context, fast, qwen family"            ││
│  │ Candidates: 4 matched filter                            ││
│  │ Strategy: HealthFirst                                   ││
│  │ Selected: qwen3-235b (92.3% success rate)               ││
│  │ Session: 0x7c2... (expires in 2.3 days)                 ││
│  │ Provider: 0x1234... (95% health)                        ││
│  │ Validation: 847-293=554 ✅ (0.8s, 1 token)              ││
│  └─────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────┘
```

---

## Design Principles

1. **Modular** - Selection layer plugs in, can be bypassed
2. **Reasoning is first-class** - Not an afterthought, core output
3. **Observable** - Every decision can be traced
4. **Performant** - Selection < 50ms, no per-request blockchain queries
5. **Fallback-safe** - Degrade gracefully, don't fail silently
6. **Configurable** - Scoring weights tunable per deployment
7. **Defensive** - Circuit breakers at session and provider level
8. **Strict** - Conflicting options error, no silent precedence

---

## Health Thresholds

Health status is derived from success rate:

| Status | Success Rate | Meaning |
|--------|--------------|---------|
| `healthy` | ≥ 90% | Reliable, include in selection |
| `degraded` | 70-89% | Intermittent issues, lower priority |
| `broken` | < 70% | Unreliable, exclude by default |
| `unknown` | No data | Not yet probed, treat as degraded |

**Filter behavior:**

```json
// Default: only healthy models
{"filter": {"family": "qwen"}}  // implicitly health_min: "healthy"

// Explicitly include degraded
{"filter": {"family": "qwen", "health_min": "degraded"}}

// Include everything (even broken) - for testing only
{"filter": {"family": "qwen", "health_min": "broken"}}
```

**Threshold update frequency:** Health status recalculated after every request. Rolling window of last 100 requests.

---

## Terminology

These terms are used interchangeably in the ecosystem:

| Term | Meaning |
|------|---------|
| **Session** | An active connection to a provider for a specific model, opened via blockchain contract |
| **Stake** | The MOR tokens locked to open a session (colloquial: "I have a stake on llama") |
| **Lane** | A single concurrent slot within a session (1 session = 1 lane unless batching) |

**In this spec:**
- "Session" = the technical term (session_id, session selection)
- "Stake" = business context (stake ROI, stake utilization)
- "Lane" = concurrency context (available lanes, lane count)

All three refer to the same underlying resource.
