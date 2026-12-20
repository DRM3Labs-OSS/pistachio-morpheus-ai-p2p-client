/** "Add Target" provider→model picker for the PlanEditor. */
import { Dropdown } from "../Dropdown";
import type { ModelSpec, PlanModelTarget } from "../../types";
import type { MarketProvider } from "./planEditorTypes";

interface Props {
  models: ModelSpec[];
  marketProviders: MarketProvider[];
  addProvider: string;
  setAddProvider: (v: string) => void;
  targets: PlanModelTarget[];
  addModel: (modelId: string) => void;
}

export function AddTargetSection({
  models,
  marketProviders,
  addProvider,
  setAddProvider,
  targets,
  addModel,
}: Props) {
  const norm = (s: string) => (s || "").toLowerCase().replace(/[\s_]+/g, "-");

  const provider = marketProviders.find((p) => p.address === addProvider);
  const providerModels = provider
    ? provider.bids
        .map((b) => {
          const m = models.find(
            (mod) =>
              norm(mod.id) === norm(b.model) ||
              norm(mod.displayName || "") === norm(b.model),
          );
          return m
            ? { value: m.id, label: m.displayName || m.id }
            : { value: b.model, label: b.model };
        })
        .filter(
          (opt) =>
            !targets.some(
              (t) => t.modelId === opt.value && t.provider === addProvider,
            ),
        )
    : [];

  return (
    <div className="space-y-2 p-3 border border-dashed border-stone-700 rounded-lg">
      <div className="text-[10px] uppercase tracking-wider text-stone-500">
        Add Target
      </div>
      <Dropdown
        placeholder="Select provider..."
        value={addProvider}
        onChange={setAddProvider}
        options={marketProviders.map((p) => ({
          value: p.address,
          label: p.endpoint || `${p.address.slice(0, 10)}...`,
          description: `${p.bids.length} model${p.bids.length !== 1 ? "s" : ""}`,
        }))}
      />
      {addProvider &&
        provider &&
        (providerModels.length > 0 ? (
          <Dropdown
            placeholder="Select model..."
            value=""
            onChange={addModel}
            options={providerModels}
            searchable
          />
        ) : (
          <div className="text-xs text-stone-500">
            All models from this provider are already added
          </div>
        ))}
    </div>
  );
}
