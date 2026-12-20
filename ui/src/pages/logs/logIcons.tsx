import type { LogCategory } from "../../api/client";

// Custom SVG icons for categories
export const CategoryIcon = ({ category }: { category: LogCategory }) => {
  const className = "w-3 h-3 inline-block mr-1";

  switch (category) {
    case "session":
      // Crosshair/target
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <circle cx="8" cy="8" r="6" />
          <circle cx="8" cy="8" r="2" fill="currentColor" />
          <path d="M8 1v3M8 12v3M1 8h3M12 8h3" />
        </svg>
      );
    case "protocol":
      // Network/signal
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <path d="M2 14l4-5 3 2 5-8" />
          <circle cx="14" cy="3" r="2" fill="currentColor" />
        </svg>
      );
    case "provider":
      // Server/node
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <rect x="2" y="3" width="12" height="4" rx="1" />
          <rect x="2" y="9" width="12" height="4" rx="1" />
          <circle cx="5" cy="5" r="1" fill="currentColor" />
          <circle cx="5" cy="11" r="1" fill="currentColor" />
        </svg>
      );
    case "routing":
      // Branching paths
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <path d="M2 8h4M8 4h6M8 12h6M6 8l4-4M6 8l4 4" />
          <circle cx="8" cy="4" r="1.5" fill="currentColor" />
          <circle cx="8" cy="12" r="1.5" fill="currentColor" />
        </svg>
      );
    case "inference":
      // Neural/brain nodes
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <circle cx="4" cy="4" r="2" />
          <circle cx="12" cy="4" r="2" />
          <circle cx="8" cy="12" r="2" />
          <circle cx="8" cy="8" r="1.5" fill="currentColor" />
          <path d="M5.5 5.5l2 2M10.5 5.5l-2 2M8 9.5v1" />
        </svg>
      );
    case "pricing":
      // Coin/dollar
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <circle cx="8" cy="8" r="6" />
          <path d="M8 4v8M6 6h4c1 0 1.5 1 0 2H6c-1.5 1-1 2 0 2h4" />
        </svg>
      );
    case "blockchain":
      // Chain links
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <rect x="1" y="5" width="5" height="6" rx="1" />
          <rect x="10" y="5" width="5" height="6" rx="1" />
          <path d="M6 8h4" />
        </svg>
      );
    case "crypto":
      // Lock
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <rect x="3" y="7" width="10" height="7" rx="1" />
          <path d="M5 7V5a3 3 0 016 0v2" />
          <circle cx="8" cy="11" r="1" fill="currentColor" />
        </svg>
      );
    case "system":
      // Gear
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <circle cx="8" cy="8" r="2" />
          <path d="M8 1v2M8 13v2M1 8h2M13 8h2M2.5 2.5l1.5 1.5M12 12l1.5 1.5M2.5 13.5l1.5-1.5M12 4l1.5-1.5" />
        </svg>
      );
    case "api":
      // Globe/network
      return (
        <svg
          className={className}
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <circle cx="8" cy="8" r="6" />
          <ellipse cx="8" cy="8" rx="3" ry="6" />
          <path d="M2 8h12M3 5h10M3 11h10" />
        </svg>
      );
    default:
      return null;
  }
};

// Pin icon SVG
export const PinIcon = ({ pinned }: { pinned: boolean }) => (
  <svg
    className="w-4 h-4"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.5"
  >
    {pinned ? (
      // Pinned - filled pin pointing down
      <>
        <path d="M8 10v5" strokeLinecap="round" />
        <path d="M4 10h8" strokeLinecap="round" />
        <path
          d="M5 10V6l-1-1V4h8v1l-1 1v4"
          fill="currentColor"
          fillOpacity="0.3"
        />
        <circle cx="8" cy="2.5" r="1.5" fill="currentColor" />
      </>
    ) : (
      // Unpinned - tilted outline pin
      <>
        <path d="M10 12l4 4" strokeLinecap="round" />
        <path d="M6 8l4 4" strokeLinecap="round" />
        <path d="M3 8l5-5 3 3-5 5z" />
        <circle cx="9.5" cy="1.5" r="1.5" />
      </>
    )}
  </svg>
);
