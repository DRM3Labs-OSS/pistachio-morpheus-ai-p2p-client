/** Category tabs + endpoint list sidebar for the API Playground. */
import type { Endpoint } from "./endpoints";

type Group = { group: string; items: Endpoint[] };

interface Props {
  filteredEndpoints: Group[];
  filteredCategoryNames: string[];
  activeCategory: string;
  selected: Endpoint;
  onSelectCategory: (cat: string) => void;
  onSelect: (ep: Endpoint) => void;
}

export function Sidebar({
  filteredEndpoints,
  filteredCategoryNames,
  activeCategory,
  selected,
  onSelectCategory,
  onSelect,
}: Props) {
  return (
    <div className="w-64 flex-shrink-0">
      {/* Category tabs */}
      <div className="flex gap-1 mb-3">
        {filteredCategoryNames.map((cat) => (
          <button
            key={cat}
            onClick={() => onSelectCategory(cat)}
            className={`flex-1 px-2 py-1.5 text-[10px] font-bold uppercase tracking-wider transition-colors border ${
              activeCategory === cat
                ? "border-green-500/40 bg-green-500/10 text-green-400"
                : "border-stone-700/30 text-stone-400 hover:text-stone-300"
            }`}
          >
            {cat}
          </button>
        ))}
      </div>
      {/* Filtered endpoints */}
      <div className="space-y-1">
        {filteredEndpoints
          .filter((g) => g.group === activeCategory)
          .flatMap((group) =>
            group.items.map((ep) => (
              <button
                key={ep.path + ep.label}
                onClick={() => onSelect(ep)}
                className={`w-full text-left px-3 py-2 border text-xs transition-colors ${
                  selected === ep
                    ? "border-green-500/50 bg-green-500/10"
                    : "border-stone-700/50 bg-stone-800/50 hover:bg-stone-800"
                }`}
              >
                <div className="flex items-center gap-2">
                  <span
                    className={`text-[10px] font-bold px-1.5 py-0.5 ${
                      ep.method === "GET"
                        ? "text-blue-400 bg-blue-500/10"
                        : "text-pink-400 bg-pink-500/10"
                    }`}
                  >
                    {ep.method}
                  </span>
                  <span className="text-stone-300 font-mono text-[11px] truncate">
                    {ep.label}
                  </span>
                </div>
                <div className="text-[10px] text-stone-400 mt-0.5 truncate">
                  {ep.description}
                </div>
              </button>
            )),
          )}
      </div>
    </div>
  );
}
