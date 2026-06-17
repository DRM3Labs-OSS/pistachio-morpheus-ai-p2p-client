export interface Bid {
  bidId: string;
  modelId: string;
  model: string;
  pricePerSecond: string;
  priceMorPerDay: string;
  priceMorPerWeek: string;
  daysFor10Mor: string;
  durationFor100Mor?: string;
}

export interface Provider {
  address: string;
  endpoint: string;
  bidCount: number;
  bids: Bid[];
  signed?: boolean;
}

export interface MarketplaceData {
  providers: Provider[];
  providerCount: number;
  timestamp: number;
  error?: string;
  signedProviders?: number;
  receiptCount?: number;
  merkleRoot?: string;
}

export type DedupedBid = Bid & { bidCount: number; isTesting: boolean };

export const CONTRACTS = {
  diamond: "0x6aBE1d282f72B474E54527D93b979A4f64d3030a",
  morToken: "0x7431aDa8a591C955a994a21710752EF9b882b8e3",
};
