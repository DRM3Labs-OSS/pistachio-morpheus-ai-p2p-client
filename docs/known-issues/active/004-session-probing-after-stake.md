# KB-004: No Session Probing After Stake

**Status:** Active
**Severity:** Medium
**First observed:** 2026-03-28

## Symptoms

After `openSession`, the SDK immediately marks the session as available for inference. If the provider is unresponsive, the user's first chat request fails with a timeout.

## Expected Behavior

After `openSession`, probe the provider with a test prompt. If no response within 10 seconds, mark the session as degraded. This prevents routing real user requests to dead sessions.

## Impact

First chat after staking may fail silently. User sees a timeout error and must retry, which triggers the existing failover logic.
