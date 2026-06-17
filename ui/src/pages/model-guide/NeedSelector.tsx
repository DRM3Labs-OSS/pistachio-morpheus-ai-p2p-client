import { NEEDS, type Need } from "./models";

interface NeedSelectorProps {
  selected: Set<Need>;
  onToggle: (need: Need) => void;
}

export function NeedSelector({ selected, onToggle }: NeedSelectorProps) {
  return (
    <div>
      <h3 className="text-stone-400 text-[10px] uppercase tracking-wider font-mono mb-2">
        What do you need?
      </h3>
      <div className="flex flex-wrap gap-2">
        {NEEDS.map((n) => {
          const active = selected.has(n.key);
          return (
            <button
              key={n.key}
              onClick={() => onToggle(n.key)}
              className={`text-xs px-3 py-1.5 border transition-all ${
                active
                  ? "border-[#05A154] bg-[#05A154]/10 text-[#05A154]"
                  : "border-stone-600 text-stone-300 hover:border-stone-400"
              }`}
            >
              {n.label}
            </button>
          );
        })}
      </div>
    </div>
  );
}
