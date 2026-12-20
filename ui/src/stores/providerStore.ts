/**
 * Provider & Bid Status Logic
 *
 * Uses PRICE-BASED detection instead of hardcoded provider lists.
 * Bids < 1 MOR/day are assumed to be testing/demo.
 */

// Threshold for assuming a bid is "testing"
// Real providers need to cover costs, testing providers charge pennies
export const TESTING_PRICE_THRESHOLD = 1.0; // MOR per day

/**
 * Check if a bid price suggests testing/demo
 */
export function isTestingPrice(priceMorPerDay: string | number): boolean {
  const price =
    typeof priceMorPerDay === "string"
      ? parseFloat(priceMorPerDay)
      : priceMorPerDay;
  return price < TESTING_PRICE_THRESHOLD;
}

/**
 * Get status label for a bid based on price
 */
export function getBidStatus(
  priceMorPerDay: string | number,
): "testing" | "production" {
  return isTestingPrice(priceMorPerDay) ? "testing" : "production";
}

/**
 * Format price with testing indicator
 */
export function formatPriceWithStatus(priceMorPerDay: string | number): string {
  const price =
    typeof priceMorPerDay === "string"
      ? parseFloat(priceMorPerDay)
      : priceMorPerDay;
  const formatted = price < 0.01 ? price.toFixed(6) : price.toFixed(2);
  return isTestingPrice(price) ? `${formatted} (testing)` : `${formatted}`;
}

// Legacy types for backwards compatibility
export interface ProviderAnnotation {
  address: string;
  tags: string[];
  notes: string;
  status: "trusted" | "testing" | "avoid" | "unknown";
  updatedAt: number;
}

const STORAGE_KEY = "drm3:provider-annotations";

export const PROVIDER_TAGS = [
  "testing",
  "production",
  "trusted",
  "fast",
  "cheap",
  "reliable",
  "official",
  "community",
] as const;

export const PROVIDER_STATUS = {
  trusted: { label: "Trusted", color: "green" },
  testing: { label: "Testing", color: "yellow" },
  avoid: { label: "Avoid", color: "red" },
  unknown: { label: "Not Rated", color: "stone" },
} as const;

// Load annotations from localStorage (user overrides only now)
export function loadAnnotations(): Map<string, ProviderAnnotation> {
  const result = new Map<string, ProviderAnnotation>();

  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const data = JSON.parse(stored) as ProviderAnnotation[];
      for (const a of data) {
        result.set((a.address || "").toLowerCase(), a);
      }
    }
  } catch {
    // Ignore parse errors
  }

  return result;
}

// Save annotations to localStorage
export function saveAnnotations(
  annotations: Map<string, ProviderAnnotation>,
): void {
  const data = Array.from(annotations.values());
  localStorage.setItem(STORAGE_KEY, JSON.stringify(data));
}

// Get annotation for a specific provider
export function getAnnotation(address: string): ProviderAnnotation | undefined {
  const annotations = loadAnnotations();
  return annotations.get((address || "").toLowerCase());
}

// Update annotation for a provider
export function updateAnnotation(
  address: string,
  update: Partial<Omit<ProviderAnnotation, "address" | "updatedAt">>,
): ProviderAnnotation {
  const annotations = loadAnnotations();
  const key = (address || "").toLowerCase();
  const existing = annotations.get(key);

  const annotation: ProviderAnnotation = {
    address: key,
    tags: update.tags ?? existing?.tags ?? [],
    notes: update.notes ?? existing?.notes ?? "",
    status: update.status ?? existing?.status ?? "unknown",
    updatedAt: Date.now(),
  };

  annotations.set(key, annotation);
  saveAnnotations(annotations);
  return annotation;
}

// Remove annotation for a provider
export function removeAnnotation(address: string): void {
  const annotations = loadAnnotations();
  annotations.delete((address || "").toLowerCase());
  saveAnnotations(annotations);
}
