// ── Shared collapsible-section primitives + icons for Settings ─────

export const ICON_COLORS: Record<string, string> = {
  rpc: "text-blue-400",
  blacklist: "text-red-400",
  database: "text-amber-400",
  maintenance: "text-purple-400",
  apikeys: "text-green-400",
};

export function SectionCard({ children }: { children: React.ReactNode }) {
  return (
    <div className="bg-stone-900 border border-stone-700/50 rounded-lg overflow-hidden">
      {children}
    </div>
  );
}

export function CollapsibleHeader({
  title,
  subtitle,
  icon,
  iconColor,
  open,
  onToggle,
}: {
  title: string;
  subtitle: string;
  icon?: React.ReactNode;
  iconColor?: string;
  open: boolean;
  onToggle: () => void;
}) {
  return (
    <button
      onClick={onToggle}
      className="flex items-center gap-3 w-full text-left px-4 py-3 hover:bg-stone-800/30 transition-colors rounded-lg"
    >
      <svg
        className={`w-3.5 h-3.5 text-stone-500 transition-transform shrink-0 ${open ? "rotate-90" : ""}`}
        fill="none"
        stroke="currentColor"
        viewBox="0 0 24 24"
      >
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={2}
          d="M9 5l7 7-7 7"
        />
      </svg>
      {icon && (
        <span className={`shrink-0 ${iconColor || "text-stone-400"}`}>
          {icon}
        </span>
      )}
      <div className="min-w-0">
        <div className="text-sm font-semibold text-stone-200">{title}</div>
        <div className="text-[11px] text-stone-500">{subtitle}</div>
      </div>
    </button>
  );
}

export const rpcIcon = (
  <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M7.5 21L3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5"
    />
  </svg>
);

export const dbIcon = (
  <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M20.25 6.375c0 2.278-3.694 4.125-8.25 4.125S3.75 8.653 3.75 6.375m16.5 0c0-2.278-3.694-4.125-8.25-4.125S3.75 4.097 3.75 6.375m16.5 0v11.25c0 2.278-3.694 4.125-8.25 4.125s-8.25-1.847-8.25-4.125V6.375m16.5 0v3.75m-16.5-3.75v3.75m16.5 0v3.75C20.25 16.153 16.556 18 12 18s-8.25-1.847-8.25-4.125v-3.75m16.5 0c0 2.278-3.694 4.125-8.25 4.125s-8.25-1.847-8.25-4.125"
    />
  </svg>
);

export const wrenchIcon = (
  <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
    <path
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth={1.5}
      d="M11.42 15.17l-5.592-3.285A1.41 1.41 0 014.5 10.67V8.33a1.41 1.41 0 011.328-1.215l5.592-3.285a1.41 1.41 0 011.16 0l5.592 3.285A1.41 1.41 0 0119.5 8.33v2.34a1.41 1.41 0 01-1.328 1.215l-5.592 3.285a1.41 1.41 0 01-1.16 0z"
    />
  </svg>
);
