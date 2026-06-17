import type { Capability } from "../../types";

export { CopyButton, SortIcon } from "./ModelButtons";
export type { SortField, SortDirection } from "./ModelButtons";

export const capabilityLabels: Record<Capability, string> = {
  structured_output: "JSON",
  reasoning: "Reasoning",
  vision: "Vision",
  code: "Code",
  multilingual: "Multilingual",
  function_calling: "Functions",
  streaming: "Streaming",
  web_search: "Web Search",
  long_context: "Long Context",
  agents: "Agents",
  audio: "Audio",
};

export const capabilityIcons: Record<Capability, React.ReactNode> = {
  structured_output: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <path d="M4 2v12M12 2v12M4 6h8M4 10h8" strokeLinecap="round" />
    </svg>
  ),
  reasoning: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <circle cx="8" cy="6" r="4" />
      <path d="M6 10v4M10 10v4M6 14h4" strokeLinecap="round" />
    </svg>
  ),
  vision: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <path d="M1 8s3-5 7-5 7 5 7 5-3 5-7 5-7-5-7-5z" />
      <circle cx="8" cy="8" r="2" />
    </svg>
  ),
  code: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <path
        d="M5 4L1 8l4 4M11 4l4 4-4 4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  ),
  multilingual: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <circle cx="8" cy="8" r="6" />
      <path
        d="M2 8h12M8 2c-2 2-2 10 0 12M8 2c2 2 2 10 0 12"
        strokeLinecap="round"
      />
    </svg>
  ),
  function_calling: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <path
        d="M5 2c-2 0-2 2-2 3v2h3M11 2c2 0 2 2 2 3v2h-3M5 14c-2 0-2-2-2-3v-2h3M11 14c2 0 2-2 2-3v-2h-3"
        strokeLinecap="round"
      />
    </svg>
  ),
  streaming: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <path d="M2 4h12M2 8h8M2 12h10" strokeLinecap="round" />
    </svg>
  ),
  web_search: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <circle cx="7" cy="7" r="4" />
      <path d="M10 10l4 4" strokeLinecap="round" />
    </svg>
  ),
  long_context: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <rect x="3" y="1" width="10" height="14" rx="1" />
      <path d="M5 4h6M5 7h6M5 10h4" strokeLinecap="round" />
    </svg>
  ),
  agents: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <rect x="4" y="2" width="8" height="7" rx="2" />
      <circle cx="6.5" cy="5.5" r="1" fill="currentColor" stroke="none" />
      <circle cx="9.5" cy="5.5" r="1" fill="currentColor" stroke="none" />
      <path d="M6 9v3M10 9v3M5 12h6" strokeLinecap="round" />
    </svg>
  ),
  audio: (
    <svg
      className="w-3.5 h-3.5"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
    >
      <path d="M3 6v4M6 4v8M9 5v6M12 3v10" strokeLinecap="round" />
    </svg>
  ),
};

export const displayableCapabilities = (
  caps: Capability[] | undefined,
): Capability[] => {
  if (!caps) return [];
  return caps.filter((c) => c && c !== "streaming" && capabilityLabels[c]);
};
