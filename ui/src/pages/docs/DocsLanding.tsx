import { Link } from "react-router-dom";

interface DocCard {
  to: string;
  title: string;
  description: string;
  icon: React.ReactNode;
  accent: string;
}

const codeIcon = (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M17.25 6.75L22.5 12l-5.25 5.25m-10.5 0L1.5 12l5.25-5.25m7.5-3l-4.5 16.5"
    />
  </svg>
);

const bookIcon = (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M12 6.042A8.967 8.967 0 006 3.75c-1.052 0-2.062.18-3 .512v14.25A8.987 8.987 0 016 18c2.331 0 4.467.89 6.064 2.346m0-14.304a8.966 8.966 0 016-2.292c1.052 0 2.062.18 3 .512v14.25A8.987 8.987 0 0018 18a8.967 8.967 0 00-6 2.346"
    />
  </svg>
);

const shieldIcon = (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M12 9v3.75m0-10.036A11.959 11.959 0 013.598 6 11.99 11.99 0 003 9.75c0 5.592 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.571-.598-3.751h-.152c-3.196 0-6.1-1.249-8.25-3.286zm0 13.036h.008v.008H12v-.008z"
    />
  </svg>
);

const chartIcon = (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M3 13.125C3 12.504 3.504 12 4.125 12h2.25c.621 0 1.125.504 1.125 1.125v6.75C7.5 20.496 6.996 21 6.375 21h-2.25A1.125 1.125 0 013 19.875v-6.75zM9.75 8.625c0-.621.504-1.125 1.125-1.125h2.25c.621 0 1.125.504 1.125 1.125v11.25c0 .621-.504 1.125-1.125 1.125h-2.25a1.125 1.125 0 01-1.125-1.125V8.625zM16.5 4.125c0-.621.504-1.125 1.125-1.125h2.25C20.496 3 21 3.504 21 4.125v15.75c0 .621-.504 1.125-1.125 1.125h-2.25a1.125 1.125 0 01-1.125-1.125V4.125z"
    />
  </svg>
);

const networkIcon = (
  <svg
    className="w-5 h-5"
    fill="none"
    stroke="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M7.5 21L3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5"
    />
  </svg>
);

const docs: DocCard[] = [
  {
    to: "/admin/docs",
    title: "Pistachio + Morpheus",
    description:
      "How Pistachio connects to the Morpheus network. Discovery, staking, inference, and close — the full lifecycle with diagrams.",
    icon: bookIcon,
    accent: "border-green-800/40 hover:border-green-600/60",
  },
  {
    to: "/admin/providers",
    title: "Provider Limits",
    description:
      "What you actually get when you stake. Provider architecture, token caps, concurrency reality, and known provider profiles.",
    icon: shieldIcon,
    accent: "border-amber-800/40 hover:border-amber-600/60",
  },
  {
    to: "/admin/tcp-protocol",
    title: "TCP Protocol",
    description:
      "Wire-level detail: all 9 MOR-RPC methods, field ordering, error constants, ECIES construction, capacity model.",
    icon: networkIcon,
    accent: "border-cyan-800/40 hover:border-cyan-600/60",
  },
];

const tools: DocCard[] = [
  {
    to: "/admin/api",
    title: "API Playground",
    description:
      "Interactive OpenAI-compatible API. Test chat completions, models, and sessions.",
    icon: codeIcon,
    accent: "border-violet-800/40 hover:border-violet-600/60",
  },
  {
    to: "/admin/telemetry",
    title: "Telemetry",
    description:
      "Every inference persisted to SQLite. Latency, tokens, errors, provider stats. Export as JSON or Markdown.",
    icon: chartIcon,
    accent: "border-blue-800/40 hover:border-blue-600/60",
  },
];

function CardGrid({ items, label }: { items: DocCard[]; label: string }) {
  return (
    <div>
      <h2 className="text-[10px] uppercase tracking-widest text-stone-500 font-semibold mb-3">
        {label}
      </h2>
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
        {items.map((card) => (
          <Link
            key={card.to}
            to={card.to}
            className={`block p-4 bg-stone-900/60 border rounded-lg transition-colors ${card.accent}`}
          >
            <div className="flex items-center gap-2.5 mb-2">
              <span className="text-stone-400">{card.icon}</span>
              <h3 className="text-sm font-semibold text-stone-100">
                {card.title}
              </h3>
            </div>
            <p className="text-xs text-stone-400 leading-relaxed">
              {card.description}
            </p>
          </Link>
        ))}
      </div>
    </div>
  );
}

export function DocsLanding() {
  return (
    <div className="space-y-8 max-w-4xl mx-auto">
      <div>
        <h1 className="text-2xl font-bold text-white">Docs & Tools</h1>
        <p className="text-sm text-stone-400 mt-1">
          Protocol documentation, provider intelligence, and developer tools.
        </p>
      </div>
      <CardGrid items={docs} label="Documentation" />
      <CardGrid items={tools} label="Tools" />
    </div>
  );
}
