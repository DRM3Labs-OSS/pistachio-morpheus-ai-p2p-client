import { useState } from "react";
import { PageHeader } from "../../components/PageHeader";
import { ModelsIcon } from "../../components/nav/icons";
import { MODELS, type Need } from "./models";
import { NeedSelector } from "./NeedSelector";
import { RankedTable } from "./RankedTable";
import { ExternalLinks } from "./ExternalLinks";

export function ModelGuide() {
  const [selected, setSelected] = useState<Set<Need>>(new Set(["quality"]));

  const toggleNeed = (need: Need) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(need)) next.delete(need);
      else next.add(need);
      if (next.size === 0) next.add("quality");
      return next;
    });
  };

  const scored = MODELS.map((m) => {
    const total = Array.from(selected).reduce(
      (sum, need) => sum + m.scores[need],
      0,
    );
    const avg = selected.size > 0 ? total / selected.size : 0;
    return { ...m, total, avg };
  }).sort((a, b) => b.avg - a.avg);

  const maxScore = Math.max(...scored.map((s) => s.avg), 1);

  return (
    <div className="space-y-6 max-w-full overflow-hidden">
      <PageHeader icon={<ModelsIcon />} title="Model Guide" />

      <NeedSelector selected={selected} onToggle={toggleNeed} />

      <RankedTable selected={selected} scored={scored} maxScore={maxScore} />

      <ExternalLinks />
    </div>
  );
}
