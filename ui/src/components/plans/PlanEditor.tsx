/**
 * PlanEditor - Create/edit stake plans with model targets
 *
 * Row, add-target picker, and summary live in sibling files (TargetRow,
 * AddTargetSection, PlanSummary).
 */

import { useState, useEffect, useMemo } from "react";
import { Card, CardContent, CardHeader } from "../Card";
import { Button } from "../Button";
import { Input } from "../Input";
import { useDataStore } from "../../stores/dataStore";
import type { PlanModelTarget } from "../../types";
import type { MarketProvider, DropdownOpt } from "./planEditorTypes";
import { TargetRow } from "./TargetRow";
import { AddTargetSection } from "./AddTargetSection";
import { PlanSummary } from "./PlanSummary";

interface PlanEditorProps {
  initialName?: string;
  initialTargets?: PlanModelTarget[];
  onSave: (name: string, targets: PlanModelTarget[]) => void;
  onCancel: () => void;
}

export function PlanEditor({
  initialName = "",
  initialTargets,
  onSave,
  onCancel,
}: PlanEditorProps) {
  const models = useDataStore((s) => s.models);
  const [name, setName] = useState(initialName);
  const [targets, setTargets] = useState<PlanModelTarget[]>(
    initialTargets || [],
  );
  const [marketProviders, setMarketProviders] = useState<MarketProvider[]>([]);
  const [addProvider, setAddProvider] = useState("");

  // Fetch marketplace providers once on mount
  useEffect(() => {
    fetch("/admin/api/marketplace")
      .then((r) => r.json())
      .then((d: { providers?: MarketProvider[] }) => {
        if (d.providers) setMarketProviders(d.providers);
      })
      .catch(() => {});
  }, []);

  /** Build provider dropdown options for a given modelId, filtered to providers with bids for that model */
  const providerOptionsForModel = useMemo(() => {
    const cache: Record<string, DropdownOpt[]> = {};
    return (modelId: string) => {
      if (cache[modelId]) return cache[modelId];
      const norm = (s: string) =>
        (s || "").toLowerCase().replace(/[\s_]+/g, "-");
      const modelNorm = norm(modelId);
      const opts = marketProviders
        .filter((p) =>
          p.bids.some((b) => {
            const bidNorm = norm(b.model);
            return bidNorm === modelNorm || bidNorm.startsWith(modelNorm + ":");
          }),
        )
        .map((p) => ({
          value: p.address,
          label: p.endpoint || `${p.address.slice(0, 10)}...`,
          description: `${p.bids.length} model${p.bids.length !== 1 ? "s" : ""}`,
        }));
      cache[modelId] = opts;
      return opts;
    };
  }, [marketProviders]);

  const addModel = (modelId: string) => {
    const model = models.find((m) => m.id === modelId);
    if (!model) return;
    const mp = marketProviders.find((p) => p.address === addProvider);
    setTargets((prev) => [
      ...prev,
      {
        modelId: model.id,
        displayName: model.displayName || model.id,
        targetSessions: 3,
        morPerSession: 15,
        priority: prev.length + 1,
        provider: addProvider || undefined,
        providerEndpoint: mp?.endpoint || undefined,
      },
    ]);
    setAddProvider("");
  };

  const updateTarget = (idx: number, updates: Partial<PlanModelTarget>) => {
    setTargets((prev) =>
      prev.map((t, i) => (i === idx ? { ...t, ...updates } : t)),
    );
  };

  const removeTarget = (idx: number) => {
    setTargets((prev) => prev.filter((_, i) => i !== idx));
  };

  const moveUp = (idx: number) => {
    if (idx === 0) return;
    setTargets((prev) => {
      const newTargets = [...prev];
      const target = newTargets[idx];
      const above = newTargets[idx - 1];
      newTargets[idx - 1] = { ...target, priority: above.priority };
      newTargets[idx] = { ...above, priority: target.priority };
      return newTargets;
    });
  };

  const moveDown = (idx: number) => {
    setTargets((prev) => {
      if (idx === prev.length - 1) return prev;
      const newTargets = [...prev];
      const target = newTargets[idx];
      const next = newTargets[idx + 1];
      newTargets[idx + 1] = { ...target, priority: next.priority };
      newTargets[idx] = { ...next, priority: target.priority };
      return newTargets;
    });
  };

  const totalMor = targets.reduce(
    (sum, t) => sum + t.targetSessions * t.morPerSession,
    0,
  );
  const totalSessions = targets.reduce((sum, t) => sum + t.targetSessions, 0);

  const canSave = name.trim() && targets.length > 0;

  return (
    <Card className="max-h-[80vh] flex flex-col">
      <CardHeader title={initialName ? "Edit Plan" : "New Plan"} />
      <CardContent className="overflow-y-auto flex-1 min-h-0">
        <div className="space-y-4">
          <Input
            label="Plan Name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="e.g. Fast Medium 3x30"
          />

          {/* Model targets */}
          <div className="space-y-3">
            <label className="block text-sm font-medium text-stone-300">
              Model Targets
            </label>

            {targets.map((target, idx) => (
              <TargetRow
                key={target.modelId}
                target={target}
                idx={idx}
                isFirst={idx === 0}
                isLast={idx === targets.length - 1}
                provOpts={providerOptionsForModel(target.modelId)}
                marketProviders={marketProviders}
                updateTarget={updateTarget}
                removeTarget={removeTarget}
                moveUp={moveUp}
                moveDown={moveDown}
              />
            ))}

            {/* Add target: provider → model */}
            <AddTargetSection
              models={models}
              marketProviders={marketProviders}
              addProvider={addProvider}
              setAddProvider={setAddProvider}
              targets={targets}
              addModel={addModel}
            />
          </div>

          {/* Summary */}
          {targets.length > 0 && (
            <PlanSummary
              totalMor={totalMor}
              totalSessions={totalSessions}
              modelCount={targets.length}
            />
          )}

          {/* Actions */}
          <div className="flex items-center gap-3 pt-2">
            <Button
              onClick={() => canSave && onSave(name.trim(), targets)}
              disabled={!canSave}
            >
              Save Plan
            </Button>
            <Button variant="ghost" onClick={onCancel}>
              Cancel
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
