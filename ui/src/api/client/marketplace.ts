/**
 * Pistachio - Marketplace API Client
 *
 * Pricing data and marketplace-related endpoints.
 */

import type { ApiResponse } from "../../types";
import { fetchApi } from "./base";

// ============================================================================
// Pricing API
// ============================================================================

export interface ModelPricing {
  modelId: string;
  model?: string;
  sessions: number;
  pricePerSecondWei: string;
  priceMorPerDay: string;
  priceMorPerWeek: string;
}

export interface PricingResponse {
  models: ModelPricing[];
  total: number;
  lastUpdated: number;
}

export const pricingApi = {
  /** Get model pricing data */
  getAll: async (): Promise<ApiResponse<PricingResponse>> => {
    return fetchApi<PricingResponse>("/api/pricing");
  },

  /** Get pricing formatted for display */
  getFormatted: async (): Promise<
    ApiResponse<
      Array<{
        model: string;
        sessions: number;
        pricePerDay: string;
        pricePerWeek: string;
      }>
    >
  > => {
    const result = await pricingApi.getAll();
    if (result.ok && result.data) {
      const formatted = result.data.models.map((m) => ({
        model: m.modelId,
        sessions: m.sessions,
        pricePerDay: `${parseFloat(m.priceMorPerDay).toFixed(4)} MOR`,
        pricePerWeek: `${parseFloat(m.priceMorPerWeek).toFixed(2)} MOR`,
      }));
      return { ok: true, data: formatted };
    }
    return { ok: false, error: result.error || "Failed to fetch pricing" };
  },
};

// ============================================================================
// MOR Price API
// ============================================================================

export interface MorPrice {
  usd: number;
  change24h?: number | null;
  marketCap?: number | null;
  cached: boolean;
  stale?: boolean;
}

export const morPriceApi = {
  get: () => fetchApi<MorPrice>("/api/mor/price"),
};
