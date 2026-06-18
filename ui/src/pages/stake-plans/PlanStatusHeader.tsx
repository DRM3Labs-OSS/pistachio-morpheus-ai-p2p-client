import { Button } from "../../components/Button";

interface PlanStatusHeaderProps {
  managerState: string;
  hasActivePlan: boolean;
  isPrimary: boolean;
  machineId: string;
  switching: boolean;
  onEditActive: () => void;
}

/** Right-hand controls/status shown inside the PageHeader. */
export function PlanStatusHeader({
  managerState,
  hasActivePlan,
  isPrimary,
  machineId,
  switching,
  onEditActive,
}: PlanStatusHeaderProps) {
  const statusLabel =
    managerState === "running"
      ? "Running"
      : managerState === "error"
        ? "Error"
        : managerState === "idle" && hasActivePlan
          ? "Idle"
          : "Off";
  return (
    <div className="flex items-center gap-3">
      {isPrimary && hasActivePlan && (
        <Button
          size="sm"
          variant="ghost"
          onClick={onEditActive}
          disabled={switching}
        >
          Edit Plan
        </Button>
      )}
      <div className="flex items-center gap-2">
        <span
          className={`w-2 h-2 rounded-full ${
            managerState === "running"
              ? "bg-green-500 animate-pulse"
              : managerState === "error"
                ? "bg-amber-500"
                : "bg-stone-500"
          }`}
        />
        <span
          className={`text-sm font-medium ${
            managerState === "running"
              ? "text-green-400"
              : managerState === "error"
                ? "text-amber-400"
                : "text-stone-400"
          }`}
        >
          {statusLabel}
        </span>
      </div>
      {machineId && (
        <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-stone-800 text-stone-500 border border-stone-600/30">
          {machineId.slice(0, 8)}
          {isPrimary ? " · primary" : ""}
        </span>
      )}
    </div>
  );
}
