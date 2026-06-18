// ============================================================================
// Wallet Types
// ============================================================================

/** Wallet balance info — balances only. Session counts + staked totals
 *  come from `/admin/api/sessions`, which is the single source of truth
 *  for anything session-derived. Keeping them here caused four different
 *  numbers on four pages for the same wallet state. */
export interface WalletInfo {
  address: string;
  /** Free MOR balance (e.g. "3.2584"). */
  balance: string;
  eth?: string;
  /** MOR available to withdraw from on-hold bucket. */
  stakesAvailable?: string;
  /** MOR still in the 24h-hold window. */
  stakesOnHold?: string;
  /** Where the balance came from.
   *  - 'chain'         — live read direct from Morpheus Diamond on Base. Truth.
   *  - 'chain_partial' — chain read degraded, or free balance came from
   *                      chain's cached balance instead of showing zero.
   *  Backend field is `balance_source`. */
  balanceSource?: "chain" | "chain_partial";
  /** RFC3339 wall-clock of the chain snapshot. */
  readAt?: string;
  /** True if the balance read is mid-flight on a cold boot; UI should show
   *  a loading skeleton on balance numbers. */
  chainLoading?: boolean;
  /** Canonical four-bucket accounting from chain. When present, UI bucket
   *  totals read this instead of stitching from separate endpoints. */
  accounting?: {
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
  };
}
