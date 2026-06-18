import type { DropdownOption } from "./types";
import { useDropdown } from "./useDropdown";

// Multi-select dropdown for capabilities
interface MultiSelectProps {
  label?: string;
  values: string[];
  onChange: (values: string[]) => void;
  options: DropdownOption[];
  placeholder?: string;
  className?: string;
}

export function MultiSelect({
  label,
  values,
  onChange,
  options,
  placeholder = "Select...",
  className = "",
}: MultiSelectProps) {
  const { isOpen, setIsOpen, openUpward, containerRef, triggerRef } =
    useDropdown();

  const selectedOptions = options.filter((opt) => values.includes(opt.value));

  const toggleOption = (optValue: string) => {
    if (values.includes(optValue)) {
      onChange(values.filter((v) => v !== optValue));
    } else {
      onChange([...values, optValue]);
    }
  };

  const clearAll = (e: React.MouseEvent) => {
    e.stopPropagation();
    onChange([]);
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
          w-full flex items-center justify-between gap-2 px-3 py-2
          bg-stone-800 border border-stone-400 rounded-lg
          text-left text-sm transition-all duration-150
          hover:border-stone-300 hover:bg-stone-700
          focus:outline-none focus:ring-2 focus:ring-green-500 focus:border-transparent
          ${isOpen ? "ring-2 ring-green-500 border-transparent" : ""}
        `}
      >
        <div className="flex-1 flex items-center gap-2 min-w-0">
          {selectedOptions.length === 0 ? (
            <span className="text-stone-400">{placeholder}</span>
          ) : selectedOptions.length <= 2 ? (
            <div className="flex flex-wrap gap-1">
              {selectedOptions.map((opt) => (
                <span
                  key={opt.value}
                  className="inline-flex items-center gap-1 px-2 py-0.5 bg-green-600/30 text-green-300 rounded text-xs"
                >
                  {opt.label}
                </span>
              ))}
            </div>
          ) : (
            <span className="text-white">
              {selectedOptions.length} selected
            </span>
          )}
        </div>

        <div className="flex items-center gap-1">
          {values.length > 0 && (
            <button
              type="button"
              onClick={clearAll}
              className="p-0.5 text-stone-400 hover:text-white rounded hover:bg-stone-600 transition-colors"
            >
              <svg
                className="w-3.5 h-3.5"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M6 18L18 6M6 6l12 12"
                />
              </svg>
            </button>
          )}
          <svg
            className={`w-4 h-4 text-stone-400 transition-transform duration-200 ${isOpen ? "rotate-180" : ""}`}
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
        </div>
      </button>

      {/* Dropdown Panel */}
      {isOpen && (
        <div
          className={`absolute z-50 w-full bg-stone-800 border border-stone-400 rounded-lg shadow-xl overflow-hidden animate-in fade-in duration-150 ${openUpward ? "bottom-full mb-1 slide-in-from-bottom-1" : "top-full mt-1 slide-in-from-top-1"}`}
        >
          <div className="max-h-60 overflow-y-auto">
            {options.map((opt) => {
              const isSelected = values.includes(opt.value);
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => toggleOption(opt.value)}
                  className={`
                    w-full flex items-center gap-3 px-3 py-2 text-left text-sm
                    transition-colors duration-100
                    ${
                      isSelected
                        ? "bg-green-600/20 text-green-300"
                        : "text-stone-300 hover:bg-stone-700 hover:text-white"
                    }
                  `}
                >
                  {/* Checkbox */}
                  <div
                    className={`
                    w-4 h-4 rounded border flex items-center justify-center flex-shrink-0
                    transition-colors duration-100
                    ${
                      isSelected
                        ? "bg-green-500 border-green-500"
                        : "border-stone-500 bg-stone-700"
                    }
                  `}
                  >
                    {isSelected && (
                      <svg
                        className="w-3 h-3 text-white"
                        fill="none"
                        stroke="currentColor"
                        viewBox="0 0 24 24"
                      >
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth={3}
                          d="M5 13l4 4L19 7"
                        />
                      </svg>
                    )}
                  </div>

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
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
