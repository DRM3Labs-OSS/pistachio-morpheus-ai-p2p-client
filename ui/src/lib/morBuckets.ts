import type { SessionInfo, WalletInfo } from "../types";
import { totalStakedMor } from "./sessionAggregates";

export interface MorBuckets {
  wallet: number;
  staked: number;
  reclaimable: number;
  locked: number;
  total: number;
  ready: {
    wallet: boolean;
    staked: boolean;
    reclaimable: boolean;
    locked: boolean;
    total: boolean;
  };
}

function parseMor(value: string | undefined): number {
  if (!value || value === "unknown") return 0;
  const parsed = Number.parseFloat(value);
  return Number.isFinite(parsed) ? parsed : 0;
}

export interface chainAccounting {
  wallet_mor: string;
  staked_mor: string;
  reclaimable_mor: string;
  locked_mor: string;
  total_mor: string;
  partial: boolean;
  as_of_block: number;
  active_count: number;
  expired_count: number;
  closed_count: number;
}

export function buildMorBuckets(args: {
  wallet?: WalletInfo | null;
  sessions: SessionInfo[];
  reclaimableMor: string;
  sessionsHydrated: boolean;
  expiredHydrated: boolean;
  accounting?: chainAccounting | null;
}): MorBuckets {
  // If chain canonical accounting is available, use it as the single source.
  if (args.accounting) {
    const a = args.accounting;
    const wallet = parseMor(a.wallet_mor);
    const staked = parseMor(a.staked_mor);
    const reclaimable = parseMor(a.reclaimable_mor);
    const locked = parseMor(a.locked_mor);
    const total = parseMor(a.total_mor);
    return {
      wallet,
      staked,
      reclaimable,
      locked,
      total: total > 0 ? total : wallet + staked + reclaimable + locked,
      ready: {
        wallet: true,
        staked: true,
        reclaimable: true,
        locked: true,
        total: true,
      },
    };
  }

  // Fallback: stitch from separate endpoints (legacy path, should not be needed
  // once chain accounting is deployed).
  const walletMor = parseMor(args.wallet?.balance);
  const stakedMor = totalStakedMor(args.sessions);
  const reclaimableMor = parseMor(args.reclaimableMor);
  const lockedMor =
    parseMor(args.wallet?.stakesAvailable) +
    parseMor(args.wallet?.stakesOnHold);
  const walletReady = !!args.wallet && args.wallet.balance !== "unknown";
  const lockedReady = !!args.wallet;
  const stakedReady = args.sessionsHydrated;
  const reclaimableReady = args.expiredHydrated;

  return {
    wallet: walletMor,
    staked: stakedMor,
    reclaimable: reclaimableMor,
    locked: lockedMor,
    total: walletMor + stakedMor + reclaimableMor + lockedMor,
    ready: {
      wallet: walletReady,
      staked: stakedReady,
      reclaimable: reclaimableReady,
      locked: lockedReady,
      total: walletReady && lockedReady && stakedReady && reclaimableReady,
    },
  };
}

export function formatMor(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`;
  if (value >= 100_000) return `${(value / 1_000).toFixed(0)}K`;
  if (value >= 10_000) return `${(value / 1_000).toFixed(1)}K`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(2)}K`;
  return value.toFixed(value >= 100 ? 2 : 4);
}
