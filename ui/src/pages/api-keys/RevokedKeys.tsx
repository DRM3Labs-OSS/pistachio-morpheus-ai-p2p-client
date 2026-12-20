import { Card, CardContent, CardHeader } from "../../components/Card";
import { maskKey } from "./helpers";
import type { ApiKey } from "./types";

interface RevokedKeysProps {
  keys: ApiKey[];
  expanded: boolean;
  onToggle: () => void;
}

/** Collapsible card listing revoked keys. Renders nothing when empty. */
export function RevokedKeys({ keys, expanded, onToggle }: RevokedKeysProps) {
  if (keys.length === 0) return null;

  return (
    <Card>
      <CardHeader>
        <button
          onClick={onToggle}
          className="text-sm text-stone-500 hover:text-stone-300 transition-colors"
        >
          {expanded ? "Hide" : "Show"} revoked keys ({keys.length})
        </button>
      </CardHeader>
      {expanded && (
        <CardContent className="p-0">
          {keys.map((key) => (
            <div
              key={key.id}
              className="px-4 py-2 border-b border-stone-800/50 last:border-0 opacity-50"
            >
              <div className="flex items-center gap-2">
                <code className="text-stone-500 font-mono text-xs line-through">
                  {maskKey(key.key)}
                </code>
                <span className="text-stone-500 text-sm">{key.name}</span>
                <span className="text-red-400 text-[10px] uppercase font-semibold">
                  Revoked
                </span>
              </div>
            </div>
          ))}
        </CardContent>
      )}
    </Card>
  );
}
