export const MOR_COLORS = {
  wallet: "text-emerald-400",
  staked: "text-amber-400",
  reclaimable: "text-blue-400",
  locked: "text-purple-400",
  total: "text-white",
} as const;

export type MorBucketKey = keyof typeof MOR_COLORS;
