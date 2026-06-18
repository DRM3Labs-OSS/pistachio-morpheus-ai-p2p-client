import { useState, useRef, useEffect } from "react";

interface Option {
  value: string;
  label: string;
  group?: string;
}

interface Props {
  value: string;
  options: Option[];
  onChange: (value: string) => void;
  placeholder?: string;
}

export function ThemedDropdown({
  value,
  options,
  onChange,
  placeholder,
}: Props) {
  const [open, setOpen] = useState(false);
  const [dropUp, setDropUp] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handler = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node))
        setOpen(false);
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, []);

  const selected = options.find((o) => o.value === value);
  const groups = [
    ...new Set(options.filter((o) => o.group).map((o) => o.group)),
  ];

  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        onClick={() => {
          if (!open && ref.current) {
            const rect = ref.current.getBoundingClientRect();
            setDropUp(rect.bottom + 260 > window.innerHeight);
          }
          setOpen(!open);
        }}
        className="w-full flex items-center justify-between bg-stone-800 border border-stone-700 text-green-400 font-mono text-xs px-3 py-2 cursor-pointer hover:border-green-600 focus:border-green-500 focus:outline-none transition-colors text-left"
      >
        <span className="truncate">
          {selected?.label || placeholder || "Select..."}
        </span>
        <svg
          className={`w-3 h-3 text-stone-400 ml-2 flex-shrink-0 transition-transform ${open ? "rotate-180" : ""}`}
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth={2}
            d="M19 9l-7 7-7-7"
          />
        </svg>
      </button>
      {open && (
        <div
          className={`absolute z-50 w-full bg-stone-900 border border-stone-700 shadow-xl shadow-black/40 max-h-64 overflow-y-auto ${dropUp ? "bottom-full mb-1" : "top-full mt-1"}`}
        >
          {groups.length > 0
            ? groups.map((group) => (
                <div key={group}>
                  <div className="px-3 py-1.5 text-[9px] uppercase tracking-wider text-stone-500 font-semibold bg-stone-800/50 border-b border-stone-800">
                    {group}
                  </div>
                  {options
                    .filter((o) => o.group === group)
                    .map((o) => (
                      <button
                        key={o.value}
                        type="button"
                        onClick={() => {
                          onChange(o.value);
                          setOpen(false);
                        }}
                        className={`w-full text-left px-3 py-2 text-xs font-mono transition-colors border-b border-stone-800/50 last:border-b-0 ${
                          o.value === value
                            ? "text-green-400 bg-green-500/10"
                            : "text-stone-300 hover:bg-stone-800 hover:text-green-400"
                        }`}
                      >
                        {o.value === value && (
                          <span className="mr-1.5">&#10003;</span>
                        )}
                        {o.label}
                      </button>
                    ))}
                </div>
              ))
            : options.map((o) => (
                <button
                  key={o.value}
                  type="button"
                  onClick={() => {
                    onChange(o.value);
                    setOpen(false);
                  }}
                  className={`w-full text-left px-3 py-2 text-xs font-mono transition-colors border-b border-stone-800/50 last:border-b-0 ${
                    o.value === value
                      ? "text-green-400 bg-green-500/10"
                      : "text-stone-300 hover:bg-stone-800 hover:text-green-400"
                  }`}
                >
                  {o.value === value && (
                    <span className="mr-1.5">&#10003;</span>
                  )}
                  {o.label}
                </button>
              ))}
        </div>
      )}
    </div>
  );
}
