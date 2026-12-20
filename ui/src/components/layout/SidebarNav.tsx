import { Link } from "react-router-dom";
import { navItems } from "../nav/items";
import type { NavItem } from "../nav/items";

interface Props {
  currentPath: string;
  badgeFor: (label: string) => number | undefined;
}

const getPath = (item: NavItem) => `/admin${item.path}`;

export function SidebarNav({ currentPath, badgeFor }: Props) {
  const visibleNav = navItems;
  return (
    <nav className="px-3 py-2 space-y-0.5 flex-1 overflow-y-auto">
      {visibleNav.map((item, i) => {
        const fullPath = getPath(item);
        const isActive = currentPath === fullPath;
        const showGroup =
          item.group && (i === 0 || visibleNav[i - 1].group !== item.group);
        return (
          <div key={fullPath}>
            {showGroup && (
              <div
                className={`text-[10px] uppercase tracking-widest text-stone-400 font-semibold px-3 ${i === 0 ? "pb-1" : "pt-3 pb-1"}`}
              >
                {item.group}
              </div>
            )}
            <Link
              to={fullPath}
              className={`flex items-center gap-3 px-3 py-2 rounded-md border text-sm font-medium transition-all duration-150 ${
                isActive
                  ? "bg-green-500/15 border-green-500/25 text-green-300"
                  : "border-transparent text-stone-300 hover:bg-stone-700/50 hover:text-stone-100"
              }`}
            >
              {item.icon}
              <span className="flex-1">{item.label}</span>
              {(() => {
                const count = badgeFor(item.label);
                if (!count) return null;
                const display =
                  count >= 1000 ? `${(count / 1000).toFixed(1)}k` : String(count);
                return (
                  <span
                    className={`text-[10px] font-mono px-1.5 py-0.5 rounded-full ${
                      isActive
                        ? "bg-green-500/20 text-green-200"
                        : "bg-stone-700/80 text-stone-400"
                    }`}
                  >
                    {display}
                  </span>
                );
              })()}
            </Link>
          </div>
        );
      })}
    </nav>
  );
}
