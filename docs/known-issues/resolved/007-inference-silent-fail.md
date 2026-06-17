# 007: Inference Silently Fails — 4/5 Models Timeout With No Server Logs

**Status:** RESOLVED, under investigation
**Discovered:** 2026-05-05 canary test (v0.15.17)
**Severity:** High — makes canary results unreliable

## Symptom

Canary test: 5 models staked successfully. Model 1 (gpt-oss-120b) inference
succeeds in 2.2s. Models 2-5 all timeout at 90s. Server logs show ZERO
inference activity for models 2-5: no `session.prompt`, no `get_endpoint`
warnings, no errors. The requests silently disappear.

## What We Know

### Confirmed from logs

1. **All 5 `session.request` calls succeed** — provider responds with
   approvals in ~100ms each during staking phase
2. **Model 1 inference works** — `session.prompt` sent, 2742-byte
   response received in 2s, session closed with provider report
3. **Models 2-5: zero server-side evidence** — no TCP connect, no
   session.prompt, no get_endpoint, no error. As if the HTTP request
   never reached the inference handler.
4. **`get_endpoint(0xaa0e533f)` warnings appear AFTER the test** — at
   22:37:31, from the background refresh loop. This is a different
   provider address, not related to the canary test sessions.
5. **Background refresh runs at 22:35:31-32** — acquires pool write
   lock for <1ms (merge only). This coincides with the inference
   window for model 2.

### Suspected causes (in order of likelihood)

1. **The `init_mutex` in ProviderClient** (line 285 of client.rs) —
   global mutex that serializes `session.request` init calls. If model
   1's inference path holds this lock during prompt (it shouldn't, but
   needs verification), model 2's inference would block here.

2. **Session not found in pool by model name** — the chat function
   looks up sessions by `bucket_key` (model name). If the model name
   stored in the session doesn't match what the canary requests, the
   lookup returns None and the handler returns "no session" — which
   the 90s client timeout consumes silently.

3. **`is_synced()` returns false** — sessions created <30s ago return
   `is_synced() == false`. The chat function at line 290 skips them.
   With serialized inference, model 2 starts ~95s after model 1 staked
   (30s cooldown + 2s gap + 60s model 1 test). Its session was created
   at ~t+2s. By t+95s, the session is 93s old — well past the 30s
   cooldown. This should NOT be the issue.

4. **fetchApi client-side issue** — the browser's fetch might not be
   reaching the server. But the server IS responsive (health checks
   pass throughout).

## Next Steps

1. Add tracing to `inference/chat.rs` — log every decision point:
   model lookup, session selection, endpoint check, sync check
2. Reproduce with `RUST_LOG=debug` to see full request lifecycle
3. Check if the canary's fetchApi requests are actually reaching the
   server (add request logging middleware)
4. Verify `init_mutex` is not held across prompt calls

## Files

- `src/inference/chat.rs:275-304` — session selection with endpoint check
- `src/provider/client.rs:285` — init_mutex global lock
- `src/session/mod.rs:98-106` — is_synced() check (30s cooldown)
