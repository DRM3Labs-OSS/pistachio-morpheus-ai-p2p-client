/**
 * Dashboard navigation card definitions (icons + copy + live metrics).
 */

export interface DashboardCard {
  to: string;
  icon: React.ReactNode;
  title: string;
  desc: string;
  tone: "emerald" | "amber" | "neutral";
  metric?: string | number;
  metricLabel?: string;
  footnote?: string;
}

export function buildCards(opts: {
  viewMode: string;
  totalModels: number;
  providers: number | undefined;
  bids: number;
  totalLanes: number;
  stakedModelCount: number;
}): DashboardCard[] {
  const { viewMode, totalModels, providers, bids, totalLanes, stakedModelCount } =
    opts;
  return [
    {
      to: `/${viewMode}/chat`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z"
        />
      ),
      title: "Chat",
      desc: "Stream directly from staked Morpheus providers with reasoning and 100K+ context support.",
      tone: "emerald",
      metric: totalLanes > 0 ? stakedModelCount : undefined,
      metricLabel: totalLanes > 0 ? "staked models" : undefined,
      footnote: totalLanes > 0 ? undefined : "Stake to start",
    },
    {
      to: `/${viewMode}/sessions`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M13 10V3L4 14h7v7l9-11h-7z"
        />
      ),
      title: "Staked Sessions",
      desc: "Open and monitor active inference lanes. Collateral returns automatically at expiry.",
      tone: totalLanes > 0 ? "emerald" : "amber",
      metric: totalLanes > 0 ? totalLanes : undefined,
      metricLabel: totalLanes > 0 ? "active lanes" : undefined,
      footnote: totalLanes > 0 ? undefined : "Open your first session",
    },
    {
      to: `/${viewMode}/stake-plans`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"
        />
      ),
      title: "Auto-Staker",
      desc: "Distribute MOR across 20+ lanes with percentage profiles and hands-free rebalancing.",
      tone: "amber",
      footnote: "Configure profiles",
    },
    {
      to: `/${viewMode}/models`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"
        />
      ),
      title: "Model Bids",
      desc: `${totalModels} models across ${providers ?? "..."} providers with live Test and 100K Context Probe.`,
      tone: "neutral",
      metric: bids,
      metricLabel: "active bids",
    },
    {
      to: `/${viewMode}/api`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4"
        />
      ),
      title: "API & Gateway",
      desc: "OpenAI- and Anthropic-compatible SSE endpoints with interactive playground and snippets.",
      tone: "emerald",
      footnote: "Open playground",
    },
    {
      to: `/${viewMode}/claims`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"
        />
      ),
      title: "Dedicated Lanes",
      desc: "Reserve exclusive inference lanes for apps, API keys, or autonomous agent workers.",
      tone: "neutral",
    },
    {
      to: `/${viewMode}/logs`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2"
        />
      ),
      title: "Live Activity",
      desc: "Real-time inference traces, provider handshakes, and Auto-Reclaim events.",
      tone: "neutral",
      footnote: "Live stream",
    },
  ];
}
