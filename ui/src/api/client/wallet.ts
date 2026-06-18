/**
 * Pistachio - Wallet API Client
 *
 * Wallet balances, stake management, and SDK status.
 */

import type { ApiResponse, WalletInfo } from "../../types";
import { fetchApi } from "./base";

// ============================================================================
// Wallet API (SDK-specific)
// ============================================================================

/** Shape of /admin/api/wallet — balances only as of v0.11.17. Session
 *  counts moved to /admin/api/sessions (single source of truth). */
interface SdkWalletResponse {
  address: string;
  eth: string;
  mor: string;
  mor_allowance?: string;
  mor_on_hold_withdrawable?: string;
  mor_on_hold_locked?: string;
  balance_source?: "chain" | "chain_partial";
  /** RFC3339 of the chain snapshot. */
  read_at?: string;
  /** True during cold-boot while chain read is still mid-flight. */
  chain_loading?: boolean;
  // 2026-04-27: Canonical four-bucket accounting from chain. Without this
  // mapping, chainAccounting was always null and the UI fell back to stitching
  // from separate endpoints, causing header and sidebar MOR totals to diverge.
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

export const walletApi = {
  getInfo: async (): Promise<ApiResponse<WalletInfo>> => {
    const result = await fetchApi<SdkWalletResponse>("/api/wallet");
    if (result.ok && result.data) {
      return {
        ok: true,
        data: {
          address: result.data.address,
          balance: result.data.mor,
          eth: result.data.eth,
          stakesAvailable: result.data.mor_on_hold_withdrawable,
          stakesOnHold: result.data.mor_on_hold_locked,
          balanceSource: result.data.balance_source,
          readAt: result.data.read_at,
          chainLoading: result.data.chain_loading,
          accounting: result.data.accounting,
        },
      };
    }
    return { ok: false, error: result.error || "Failed to fetch wallet" };
  },

  /** Get stakes on hold (available to withdraw + still locked) */
  getStakesOnHold: async (): Promise<
    ApiResponse<{ available: string; onHold: string }>
  > => {
    return fetchApi("/api/wallet/stakes-on-hold", { timeout: 30000 });
  },

  /** Withdraw available on-hold stakes */
  withdrawStakes: async (): Promise<
    ApiResponse<{
      success: boolean;
      withdrawn: string;
      stillOnHold: string;
      txHash: string;
    }>
  > => {
    return fetchApi("/api/wallet/withdraw-stakes", {
      method: "POST",
      timeout: 120000,
    });
  },

  getBalances: async (): Promise<
    ApiResponse<{ address: string; eth: string; mor: string }>
  > => {
    const result = await fetchApi<SdkWalletResponse>("/api/wallet");
    if (result.ok && result.data) {
      return {
        ok: true,
        data: {
          address: result.data.address,
          eth: result.data.eth,
          mor: result.data.mor,
        },
      };
    }
    return { ok: false, error: result.error || "Failed to fetch balances" };
  },
};

// ============================================================================
// Auth API
// ============================================================================

export interface AuthInfo {
  name: string;
  role: "admin" | "inference";
  source: "cloudflare_access" | "api_key";
}

export const authApi = {
  /** Get current identity and role */
  async me(): Promise<ApiResponse<AuthInfo>> {
    // Use legacy route during init (plane not yet determined)
    return fetchApi<AuthInfo>("/api/auth/me");
  },
};

// ============================================================================
// SDK Status API
// ============================================================================

export interface SdkStatus {
  mode: "full" | "wallet_only" | "api_key_only";
  hasWallet: boolean;
  /** DRM3 API key (PISTACHIO_API_KEY, auto-provisioned). NOT the gateway API key (pst_... bearer token). */
  hasApiKey: boolean;
  isGateway?: boolean;
  instance?: string | null;
  version: string;
  configPath: string;
  /** Staking wallet address as reported by the SDK. Authoritative answer to
   *  "is a wallet connected?" — does not depend on `/admin/api/wallet`
   *  having resolved. Dashboard and Chat read this for gating surfaces. */
  walletAddress?: string;
}

export const sdkStatusApi = {
  get: () => fetchApi<SdkStatus>("/api/sdk/status"),
};

// ============================================================================
// Health API
// ============================================================================

export const healthApi = {
  // Longer timeout (15s) for health check since SDK may be busy during load tests
  check: () =>
    fetchApi<{ status: string; version: string }>("/health", {
      timeout: 15000,
    }),
};
