import {
  overviewSections,
  protocolSections,
  operationsSections,
} from "./docsSectionsData";

export interface Section {
  title: string;
  description: string;
  chart: string;
  details?: string[];
  group: "overview" | "protocol" | "operations";
}

// Assembled in original numeric order (1..12) so diagram ids stay stable.
export const sections: Section[] = [
  overviewSections[0], // 1. Marketplace Discovery
  protocolSections[0], // 2. Provider Approval
  protocolSections[1], // 3. Stake on Diamond
  protocolSections[2], // 4. Session Cooldown
  protocolSections[3], // 5. Inference
  protocolSections[4], // 6. Provider-Signed Close
  overviewSections[1], // 7. Full Lifecycle
  operationsSections[0], // 8. What a Provider Actually Is
  operationsSections[1], // 9. Sessions vs Lanes vs Concurrency
  operationsSections[2], // 10. Known Provider Token Limits
  operationsSections[3], // 11. What Happens Under Load
  operationsSections[4], // 12. Model Name Resolution
];

export const groupMeta: Record<string, { label: string; description: string }> =
  {
    overview: {
      label: "Pistachio Overview",
      description: "What Pistachio is and how the pieces fit together.",
    },
    protocol: {
      label: "Protocol Deep Dive",
      description:
        "The TCP handshakes, on-chain transactions, and provider interactions that make inference work.",
    },
    operations: {
      label: "Provider Limits & Operational Reality",
      description:
        "What you actually get when you stake. Sessions, lanes, concurrency, token caps, and where the limits come from.",
    },
  };

export const groupOrder = ["overview", "protocol", "operations"] as const;
