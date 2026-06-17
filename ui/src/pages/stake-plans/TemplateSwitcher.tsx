import { Card, CardContent, CardHeader } from "../../components/Card";
import { Button } from "../../components/Button";
import { TemplateCard } from "./TemplateCard";
import { groupTemplates } from "./planHelpers";
import type { ModelHealthStatus, TemplateEntry } from "./types";

interface TemplateSwitcherProps {
  templates: TemplateEntry[];
  isPrimary: boolean;
  isRunningWithPlan: boolean;
  activePlanName: string | null;
  activeTemplateId: string | null;
  switching: boolean;
  healthMap: Record<string, ModelHealthStatus>;
  onActivate: (id: string) => void;
  onEdit: (template: TemplateEntry) => void;
  onDelete: (template: TemplateEntry) => void;
  onNewTemplate: () => void;
  onStop: () => void;
}

/** "Switch Plan" card: selected banner, new/turn-off actions, grouped grid. */
export function TemplateSwitcher({
  templates,
  isPrimary,
  isRunningWithPlan,
  activePlanName,
  activeTemplateId,
  switching,
  healthMap,
  onActivate,
  onEdit,
  onDelete,
  onNewTemplate,
  onStop,
}: TemplateSwitcherProps) {
  const { sorted, groups } = groupTemplates(templates);
  return (
    <Card>
      <CardHeader
        title="Switch Plan"
        subtitle={
          isPrimary
            ? "Pick a template, takes effect immediately"
            : "Read-only, plan managed by primary instance"
        }
        action={
          isPrimary ? (
            <div className="flex gap-2">
              <Button
                size="sm"
                variant="ghost"
                onClick={onNewTemplate}
                disabled={switching}
              >
                New Template
              </Button>
              {isRunningWithPlan && (
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={onStop}
                  disabled={switching}
                >
                  Turn Off
                </Button>
              )}
            </div>
          ) : undefined
        }
      />
      <CardContent>
        {/* Selected-plan banner */}
        <div
          className={`mb-4 px-4 py-3 border ${
            isRunningWithPlan
              ? "bg-green-500/10 border-green-400/50"
              : "bg-stone-800/40 border-stone-700/50"
          }`}
        >
          <div className="flex items-center justify-between gap-3">
            <div>
              <div className="text-[10px] uppercase tracking-wider text-stone-500 font-medium">
                {isRunningWithPlan ? "Selected Plan" : "Status"}
              </div>
              <div
                className={`mt-0.5 font-semibold text-lg ${
                  isRunningWithPlan ? "text-green-300" : "text-stone-400"
                }`}
              >
                {isRunningWithPlan
                  ? activePlanName
                  : "None selected, auto-staking off"}
              </div>
            </div>
            {isRunningWithPlan && (
              <span className="flex items-center gap-1.5 text-xs text-green-400">
                <span className="w-2 h-2 rounded-full bg-green-500 animate-pulse" />
                Running
              </span>
            )}
          </div>
        </div>
        <div>
          {templates.length === 0 && (
            <div className="text-stone-500 text-sm py-4 text-center">
              Loading templates...
            </div>
          )}
          {sorted.map((groupName) => (
            <div key={groupName} className="mb-4">
              <div className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold mb-2 px-1">
                {groupName}
              </div>
              <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-2">
                {groups[groupName].map((t) => (
                  <TemplateCard
                    key={t.id}
                    template={t}
                    isActive={activeTemplateId === t.id}
                    isPrimary={isPrimary}
                    switching={switching}
                    healthMap={healthMap}
                    onActivate={onActivate}
                    onEdit={onEdit}
                    onDelete={onDelete}
                  />
                ))}
              </div>
            </div>
          ))}
        </div>
      </CardContent>
    </Card>
  );
}
