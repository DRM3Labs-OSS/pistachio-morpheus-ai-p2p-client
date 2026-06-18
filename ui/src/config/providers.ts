/**
 * Provider Configuration - Pistachio
 *
 * This SDK only supports Morpheus network via staked sessions.
 * No Venice, no OpenRouter, no other providers.
 */

import type { ProviderType } from "../types";

// =============================================================================
// Provider Types (MOR-only)
// =============================================================================

export type NetworkId = "morpheus";

export interface NetworkMeta {
  readonly id: NetworkId;
  readonly name: string;
  readonly shortName: string;
  readonly description: string;
  readonly logo: string;
  readonly color: string;
  readonly website: string;
  readonly displayOrder: number;
}

export interface ProviderMeta {
  readonly id: ProviderType;
  readonly name: string;
  readonly shortName: string;
  readonly description: string;
  readonly logo: string;
  readonly color: string;
  readonly balanceType: "stake";
  readonly balanceUnit: string;
  readonly costTier: "allotment";
  readonly website: string;
  readonly docsUrl: string;
  readonly displayOrder: number;
}

// =============================================================================
// Network Definition (MOR only)
// =============================================================================

export const NETWORKS: Record<NetworkId, NetworkMeta> = {
  morpheus: {
    id: "morpheus",
    name: "Morpheus AI",
    shortName: "MOR",
    description:
      "Decentralized AI via staked sessions. Self-contained Rust SDK.",
    logo: "/logos/morpheus.png",
    color: "#15803d", // green
    website: "https://mor.org",
    displayOrder: 1,
  },
};

// =============================================================================
// Provider Definition (Pistachio via SDK)
// =============================================================================

export const PROVIDERS: Record<ProviderType, ProviderMeta> = {
  mor_gateway: {
    id: "mor_gateway" as ProviderType,
    name: "MOR Inference Gateway",
    shortName: "MOR",
    description:
      "Morpheus inference gateway. Stake MOR, get compute time, unused MOR returned.",
    logo: "/logos/morpheus.png",
    color: "#15803d",
    balanceType: "stake",
    balanceUnit: "MOR staked",
    costTier: "allotment",
    website: "https://mor.org",
    docsUrl: "https://docs.mor.org",
    displayOrder: 1,
  },
};

// =============================================================================
// Helper Functions
// =============================================================================

export function getAllNetworks(): NetworkMeta[] {
  return Object.values(NETWORKS);
}

export function getNetwork(id: NetworkId): NetworkMeta | undefined {
  return NETWORKS[id];
}

export function getAllProviders(): ProviderMeta[] {
  return Object.values(PROVIDERS);
}

export function getProvider(id: ProviderType): ProviderMeta | undefined {
  return PROVIDERS[id as keyof typeof PROVIDERS];
}

export function getProviderName(id: ProviderType): string {
  return PROVIDERS[id as keyof typeof PROVIDERS]?.name ?? id;
}

export function getProviderShortName(id: ProviderType): string {
  return PROVIDERS[id as keyof typeof PROVIDERS]?.shortName ?? id;
}

export function getProviderColor(id: ProviderType): string {
  return PROVIDERS[id as keyof typeof PROVIDERS]?.color ?? "#15803d";
}

export function getProviderLogo(id: ProviderType): string {
  return PROVIDERS[id as keyof typeof PROVIDERS]?.logo ?? "/logos/morpheus.png";
}

// Default fallbacks
export const DEFAULT_PROVIDER: ProviderMeta = PROVIDERS.mor_gateway;
export const DEFAULT_NETWORK: NetworkMeta = NETWORKS.morpheus;
