import type { ModelSpec } from "../../types";

export interface MarketplaceBid {
  bidId: string;
  modelId: string;
  model: string;
  pricePerSecond: string;
  priceMorPerDay: string;
  priceMorPerWeek: string;
  daysFor10Mor: string;
  durationFor100Mor?: string;
}

export interface MarketplaceProvider {
  address: string;
  endpoint: string;
  bidCount: number;
  bids: MarketplaceBid[];
  signed?: boolean;
}

export interface MarketplaceResponse {
  providers: MarketplaceProvider[];
  providerCount: number;
  totalBids: number;
}

export interface EnrichedModel {
  bid: MarketplaceBid;
  catalog?: ModelSpec;
  isTesting: boolean;
}

export function generateContextProbePrompt(targetTokens: number): string {
  const sentence = "The quick brown fox jumps over the lazy dog number ";
  const tokensPerSentence = 12;
  const sentencesNeeded = Math.ceil(targetTokens / tokensPerSentence);
  const parts: string[] = [];
  for (let i = 0; i < sentencesNeeded; i++) parts.push(sentence + i + ". ");
  return `You are given a large text. Count approximately how many sentences are in the following text and respond with just the number:\n\n${parts.join("")}`;
}
