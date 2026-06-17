# KI-003: Expired Sessions Displayed as Active Stakes

**Status:** Active
**Severity:** Medium
**First observed:** 2026-03-30

## Symptoms

1. Dashboard shows session cards with stake amounts for models that have no usable sessions
2. Chat model selector shows models as available (with stake indicator) even when all sessions are expired
3. User selects a model, sends a message, gets "no active session" error
4. Sessions tab shows sessions with "expired" status — this is the accurate view

## Observed Facts

- The SDK loads sessions from the chain into the session pool on startup
- Sessions that are past their `endsAt` timestamp are expired but still held in the session pool
- The dashboard and chat UI read from the session pool without filtering by expiry
- The Sessions page correctly shows "expired" status
- The health endpoint reports `activeLanes: 0` even when dashboard shows staked models

## Expected Behavior

- Expired sessions should not appear as staked/available in the dashboard or chat
- Only sessions where `endsAt > now` should be shown as available for inference
- Expired sessions should only appear in the Sessions tab with "expired" badge
- The plan manager should reclaim expired sessions and re-stake if MOR is available
