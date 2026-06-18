#!/usr/bin/env bash
# ============================================================================
# UI-only guard against re-adding WalletInfo session fields removed in
# Pistachio v0.11.17 (accounting stability).
#
# The /admin/api/wallet response now carries balances only: address, eth, mor,
# mor_allowance, mor_on_hold_withdrawable, mor_on_hold_locked, balance_source,
# read_at, chain_loading. Session-derived totals (staked, claimable, counts)
# live on /admin/api/sessions and /admin/api/sessions/expired; the UI reads
# them via sessionAggregates.ts, never off the wallet shape.
#
# Re-adding `wallet.staked` / `wallet.claimable` / `wallet.sessions*` in the UI
# is the 0.11.12 → 0.11.16 regression pattern. If this grep fires, stop and
# route the access through sessionAggregates instead.
#
# Intentionally UI-only. Backend field names (mor_staked, etc.) legitimately
# appear in Cashew response-type definitions and route handler internals; a
# repo-wide guard produces false positives.
#
# Wired into scripts/release.sh to fail the build early. Works in a fresh
# clone too — no runtime deps beyond grep + bash.
# ============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

UI_SRC="$PROJECT_DIR/ui/src"
if [ ! -d "$UI_SRC" ]; then
  echo "ERROR: $UI_SRC not found. Run this script from the pistachio repo."
  exit 2
fi

FORBIDDEN='wallet\.staked|wallet\.claimable|wallet\.sessionsActive|wallet\.sessionsClaimable|wallet\.sessionsExpired|wallet\.sessionsTotal|wallet\.lockedTotal'

HITS=$(grep -rEn "$FORBIDDEN" "$UI_SRC" 2>/dev/null || true)

if [ -n "$HITS" ]; then
  echo "ERROR: removed WalletInfo session fields referenced in UI."
  echo "       Wallet endpoint returns balances only. Session-derived totals"
  echo "       come from /admin/api/sessions via sessionAggregates.ts."
  echo "       See docs/roadmap/shipped/pistachio-v0.11.17-accounting-stability.md"
  echo ""
  echo "$HITS"
  exit 1
fi

echo "check-wallet-fields: ok (no forbidden wallet.* references in ui/src/)"
