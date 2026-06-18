import { Card, CardContent, CardHeader } from "../../components/Card";
import type { Group } from "./types";

/** Card listing key groups. Renders nothing when there are no groups. */
export function GroupList({ groups }: { groups: Group[] }) {
  if (groups.length === 0) return null;

  return (
    <Card>
      <CardHeader>
        <span className="text-sm font-semibold text-white">
          Groups{" "}
          <span className="text-stone-500 font-normal">({groups.length})</span>
        </span>
      </CardHeader>
      <CardContent className="p-0">
        {groups.map((g) => (
          <div
            key={g.id}
            className="px-4 py-3 border-b border-stone-800/50 last:border-0 flex items-center justify-between"
          >
            <div>
              <span className="text-white text-sm font-medium">{g.name}</span>
              {g.notes && (
                <span className="text-stone-500 text-xs ml-2">{g.notes}</span>
              )}
            </div>
            <span className="text-stone-500 text-xs">
              {g.key_count} key{g.key_count !== 1 ? "s" : ""}
            </span>
          </div>
        ))}
      </CardContent>
    </Card>
  );
}
