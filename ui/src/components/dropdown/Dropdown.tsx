import { useState, useRef, useEffect } from "react";
import type { DropdownOption } from "./types";
import { useDropdown } from "./useDropdown";

interface DropdownProps {
  label?: string;
  value: string;
  onChange: (value: string) => void;
  options: DropdownOption[];
  placeholder?: string;
  searchable?: boolean;
  className?: string;
}

export function Dropdown({
  label,
  value,
  onChange,
  options,
  placeholder = "Select...",
  searchable = false,
  className = "",
}: DropdownProps) {
  const [search, setSearch] = useState("");
  const { isOpen, setIsOpen, openUpward, containerRef, triggerRef } =
    useDropdown(() => setSearch(""));
  const inputRef = useRef<HTMLInputElement>(null);

  const selectedOption = options.find((opt) => opt.value === value);

  useEffect(() => {
    if (isOpen && searchable && inputRef.current) {
      inputRef.current.focus();
    }
  }, [isOpen, searchable]);

  const filteredOptions =
    searchable && search
      ? options.filter((opt) =>
          (opt.label || "").toLowerCase().includes(search.toLowerCase()),
        )
      : options;

  const handleSelect = (optValue: string) => {
    onChange(optValue);
    setIsOpen(false);
    setSearch("");
  };

  return (
    <div ref={containerRef} className={`relative ${className}`}>
      {label && (
        <label className="block text-sm font-medium text-stone-300 mb-1.5">
          {label}
        </label>
      )}

      {/* Trigger */}
      <button
        ref={triggerRef}
        type="button"
        onClick={() => setIsOpen(!isOpen)}
        className={`
          w-full flex items-center gap-2 px-3 py-2
          bg-stone-800 border border-stone-400 rounded-lg
          text-left text-sm transition-all duration-150
          hover:border-stone-300 hover:bg-stone-700
          focus:outline-none focus:ring-2 focus:ring-green-500 focus:border-transparent
          ${isOpen ? "ring-2 ring-green-500 border-transparent" : ""}
        `}
      >
        <svg
          className={`w-4 h-4 text-stone-400 flex-shrink-0 transition-transform duration-200 ${isOpen ? "rotate-180" : ""}`}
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
        <span
          className={`flex items-center gap-2 truncate ${selectedOption ? "text-white" : "text-stone-400"}`}
        >
          {selectedOption?.icon}
          {selectedOption?.label || placeholder}
        </span>
      </button>

      {/* Dropdown Panel */}
      {isOpen && (
        <div
          className={`absolute z-50 w-full bg-stone-800 border border-stone-400 rounded-lg shadow-xl max-h-72 overflow-hidden animate-in fade-in duration-150 ${openUpward ? "bottom-full mb-1 slide-in-from-bottom-1" : "top-full mt-1 slide-in-from-top-1"}`}
        >
          {/* Search Input */}
          {searchable && (
            <div className="sticky top-0 z-10 bg-stone-800 p-2 border-b border-stone-600">
              <input
                ref={inputRef}
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search..."
                className="w-full px-3 py-1.5 bg-stone-700 border border-stone-500 rounded text-sm text-white placeholder-stone-400 focus:outline-none focus:ring-1 focus:ring-green-500"
              />
            </div>
          )}

          {/* Options */}
          <div className="max-h-60 overflow-y-auto">
            {filteredOptions.length === 0 ? (
              <div className="px-3 py-4 text-center text-stone-400 text-sm">
                No options found
              </div>
            ) : (
              filteredOptions.map((opt) => (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => handleSelect(opt.value)}
                  className={`
                    w-full flex items-center gap-3 px-3 py-2 text-left text-sm
                    transition-colors duration-100
                    ${
                      opt.value === value
                        ? "bg-green-600/20 text-green-300"
                        : "text-stone-300 hover:bg-stone-700 hover:text-white"
                    }
                  `}
                >
                  {opt.icon && (
                    <span className="flex-shrink-0">{opt.icon}</span>
                  )}
                  <div className="flex-1 min-w-0">
                    <div className="truncate">{opt.label}</div>
                    {opt.description && (
                      <div className="text-xs text-stone-500 truncate">
                        {opt.description}
                      </div>
                    )}
                  </div>
                  {opt.badge !== undefined && (
                    <span className="px-1.5 py-0.5 text-xs font-medium border border-green-500/50 text-green-400 flex-shrink-0">
                      {opt.badge}
                    </span>
                  )}
                </button>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}
