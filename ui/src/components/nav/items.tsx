import {
  DashboardIcon,
  ChatIcon,
  ModelsIcon,
  SessionsIcon,
  AutoStakerIcon,
  ModelHealthIcon,
  ActivityLogIcon,
  SessionTracerIcon,
} from "./icons";

export interface NavItem {
  path: string;
  label: string;
  icon: React.ReactNode;
  group?: string;
}

export const navItems: NavItem[] = [
  // ── Use ──
  {
    path: "",
    label: "Dashboard",
    group: "Use",
    icon: <DashboardIcon />,
  },
  {
    path: "/chat",
    label: "Chat",
    group: "Use",
    icon: <ChatIcon />,
  },
  // API Playground moved to icon button at bottom of sidebar
  // ── Models ──
  {
    path: "/models",
    label: "Model Bids",
    group: "Models",
    icon: <ModelsIcon />,
  },
  {
    path: "/model-health",
    label: "Model Health",
    group: "Models",
    icon: <ModelHealthIcon />,
  },
  {
    path: "/model-guide",
    label: "Model Guide",
    group: "Models",
    icon: <ModelsIcon />,
  },
  // ── Stake ──
  {
    path: "/sessions",
    label: "Sessions",
    group: "Stake",
    icon: <SessionsIcon />,
  },
  {
    path: "/stake-plans",
    label: "Auto-Staker",
    group: "Stake",
    icon: <AutoStakerIcon />,
  },
  // ── Monitor ──
  {
    path: "/telemetry",
    label: "Telemetry",
    group: "Monitor",
    icon: <ActivityLogIcon />,
  },
  {
    path: "/session-tracer",
    label: "Session Tracer",
    group: "Monitor",
    icon: <SessionTracerIcon />,
  },
  {
    path: "/logs",
    label: "Activity Log",
    group: "Monitor",
    icon: <ActivityLogIcon />,
  },
  // Wallet, Settings, Docs → icon buttons at bottom of sidebar
];
