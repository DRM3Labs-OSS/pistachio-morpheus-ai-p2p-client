/**
 * Dashboard navigation card definitions (icons + copy + live metrics).
 */

export interface DashboardCard {
  to: string;
  icon: React.ReactNode;
  title: string;
  desc: string;
  accent: string;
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
      desc: "Talk to AI models via the Morpheus decentralized inference network",
      accent: "#05A154",
      metric: totalLanes > 0 ? stakedModelCount : undefined,
      metricLabel: totalLanes > 0 ? "staked models" : undefined,
      footnote: totalLanes > 0 ? undefined : "Stake to start",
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
      title: "Models",
      desc: `${totalModels} models available from ${providers ?? "..."} providers on the network`,
      accent: "#6d28d9",
      metric: bids,
      metricLabel: "active bids",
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
      title: "Sessions",
      desc: "Manage staked inference sessions. Each session is one concurrent request lane.",
      accent: "#1d4ed8",
      metric: totalLanes > 0 ? totalLanes : undefined,
      metricLabel: totalLanes > 0 ? "active sessions" : undefined,
      footnote: totalLanes > 0 ? undefined : "No active sessions",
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
      title: "Claims",
      desc: "Consumer lane mutex. Claim sessions for exclusive access, trace per-claim.",
      accent: "#06b6d4",
    },
    {
      to: `/${viewMode}/marketplace`,
      icon: (
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={1.5}
          d="M3 3h2l.4 2M7 13h10l4-8H5.4M7 13L5.4 5M7 13l-2.293 2.293c-.63.63-.184 1.707.707 1.707H17m0 0a2 2 0 100 4 2 2 0 000-4zm-8 2a2 2 0 100 4 2 2 0 000-4z"
        />
      ),
      title: "Marketplace",
      desc: "Browse provider bids, compare pricing, and find the best models to stake",
      accent: "#F59E0B",
      metric: providers ?? "-",
      metricLabel: "providers",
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
      title: "API",
      desc: "OpenAI-compatible inference endpoints with interactive playground",
      accent: "#0d9488",
      footnote: "Interactive playground",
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
      title: "Activity Log",
      desc: "Real-time structured logs and traces via WebSocket",
      accent: "#6B7280",
      footnote: "Live stream",
    },
  ];
}
