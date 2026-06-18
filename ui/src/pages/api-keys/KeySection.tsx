import { Card, CardContent, CardHeader } from "../../components/Card";
import { KeyRow } from "./KeyRow";
import type { ApiKey } from "./types";

interface KeySectionProps {
  title: string;
  description: string;
  keys: ApiKey[];
  loading: boolean;
  onCopy: (key: string) => void;
  onRevoke: (key: ApiKey) => void;
  /** Text shown when there are no keys. */
  emptyText: string;
  /** Empty-state create link (used by the inference section). */
  onCreate?: () => void;
}

/** A titled card listing a role's keys, with loading + empty states. */
export function KeySection({
  title,
  description,
  keys,
  loading,
  onCopy,
  onRevoke,
  emptyText,
  onCreate,
}: KeySectionProps) {
  return (
    <Card>
      <CardHeader>
        <div className="flex items-center justify-between w-full">
          <div>
            <span className="text-sm font-semibold text-white">
              {title}{" "}
              <span className="text-stone-500 font-normal">
                ({keys.length})
              </span>
            </span>
            <p className="text-xs text-stone-400 mt-0.5">{description}</p>
          </div>
        </div>
      </CardHeader>
      <CardContent className="p-0">
        {loading ? (
          <div className="p-6 text-center text-stone-500 text-sm">
            Loading...
          </div>
        ) : keys.length === 0 ? (
          <div className="p-6 text-center">
            {onCreate ? (
              <>
                <p className="text-stone-500 text-sm mb-2">{emptyText}</p>
                <button
                  onClick={onCreate}
                  className="text-green-400 hover:text-green-300 text-sm font-medium"
                >
                  Create your first key
                </button>
              </>
            ) : (
              <p className="text-stone-500 text-sm">{emptyText}</p>
            )}
          </div>
        ) : (
          <div>
            {keys.map((key) => (
              <KeyRow
                key={key.id}
                apiKey={key}
                onCopy={onCopy}
                onRevoke={onRevoke}
              />
            ))}
          </div>
        )}
      </CardContent>
    </Card>
  );
}
