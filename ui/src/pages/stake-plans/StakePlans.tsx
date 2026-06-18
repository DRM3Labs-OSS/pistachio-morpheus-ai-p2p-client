/**
 * Stake Plans — live view of the SDK's auto-managed staking.
 *
 * The plan manager runs in the Rust backend from boot. This page polls
 * GET /api/plan for real status, lets you switch templates, and shows logs.
 */

import { useState } from "react";
import { Card, CardContent, CardHeader } from "../../components/Card";
import { Modal } from "../../components/Modal";
import { ConfirmModal } from "../../components/ConfirmModal";
import { RequiresApiKey } from "../../components/ApiKeyGate";
import { PlanEditor } from "../../components/plans/PlanEditor";
import { useDataStore } from "../../stores/dataStore";
import { ManagerLog } from "../../components/plans/EngineLog";
import { PageHeader } from "../../components/PageHeader";
import { AutoStakerIcon } from "../../components/nav/icons";
import { PlanTargetsTable } from "./PlanTargetsTable";
import { PlanStatusHeader } from "./PlanStatusHeader";
import { BudgetStats, TickTiming } from "./BudgetStats";
import { TemplateSwitcher } from "./TemplateSwitcher";
import { useModelHealth } from "./useModelHealth";
import { usePlanStatus } from "./usePlanStatus";
import { useTemplates } from "./useTemplates";
import {
  computeLiveActuals,
  computeSummary,
  planTargetsToEditable,
  toLogEntries,
} from "./planHelpers";
import type { TemplateEntry } from "./types";

export function StakePlans() {
  const wallet = useDataStore((s) => s.wallet);
  const sessions = useDataStore((s) => s.sessions);

  const { healthMap, healthByPair } = useModelHealth();
  const { now, backend, switching, setSwitching, pollStatus, switchPlan, stopPlan } =
    usePlanStatus();

  const activePlan = backend?.plan || null;
  const managerState = backend?.state || "idle";
  const modelStatuses = backend?.modelStatuses || [];
  const lastTickAt = backend?.lastTickAt || 0;
  const nextTickAt = backend?.nextTickAt || 0;
  const isPrimary = backend?.isPlanPrimary ?? true;
  const machineId = backend?.machineId || "";

  const planId =
    activePlan?.id?.replace("auto-", "").replace("tpl-", "") || null;
  const isRunningWithPlan = managerState === "running" && !!activePlan;
  const activeTemplateId = isRunningWithPlan ? planId : null;
  const activePlanName = isRunningWithPlan ? activePlan?.name || null : null;

  const {
    templates,
    editingTemplate,
    setEditingTemplate,
    saveEditedPlan,
    deleteTemplate,
    fetchTemplateForEdit,
  } = useTemplates({ planId: planId ?? undefined, pollStatus, setSwitching });

  const [showEditor, setShowEditor] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<TemplateEntry | null>(null);

  const liveActuals = computeLiveActuals(activePlan?.targets || [], sessions);
  const summary = computeSummary(activePlan, modelStatuses, liveActuals);
  const morAvailable = parseFloat(wallet?.balance || "0");
  const logEntries = toLogEntries(backend);

  const openEditor = (template: TemplateEntry | null) => {
    if (template === null) {
      setEditingTemplate({ id: "", name: "", targets: [], isStock: false });
    }
    setShowEditor(true);
  };

  const handleEditActive = () => {
    if (!activePlan) return;
    setEditingTemplate({
      id: activeTemplateId || "",
      name: activePlan.name,
      targets: planTargetsToEditable(activePlan.targets),
      isStock:
        templates.find((te) => te.id === activeTemplateId)?.isStock ?? false,
    });
    setShowEditor(true);
  };

  const handleEditTemplate = async (t: TemplateEntry) => {
    await fetchTemplateForEdit(t);
    setShowEditor(true);
  };

  const closeEditor = () => {
    setShowEditor(false);
    setEditingTemplate(null);
  };

  const handleSave = async (name: string, targets: Parameters<typeof saveEditedPlan>[1]) => {
    await saveEditedPlan(name, targets);
    setShowEditor(false);
  };

  return (
    <RequiresApiKey feature="Session Balancer">
      <div className="space-y-6">
        <PageHeader icon={<AutoStakerIcon />} title="Session Balancer">
          <PlanStatusHeader
            managerState={managerState}
            hasActivePlan={!!activePlan}
            isPrimary={isPrimary}
            machineId={machineId}
            switching={switching}
            onEditActive={handleEditActive}
          />
        </PageHeader>

        {isRunningWithPlan && activePlan && (
          <BudgetStats summary={summary} morAvailable={morAvailable} />
        )}

        {managerState === "running" && lastTickAt > 0 && (
          <TickTiming now={now} lastTickAt={lastTickAt} nextTickAt={nextTickAt} />
        )}

        {isRunningWithPlan && activePlan && (
          <PlanTargetsTable
            targets={activePlan.targets}
            modelStatuses={modelStatuses}
            liveActuals={liveActuals}
            healthMap={healthMap}
            canaryByPair={healthByPair}
          />
        )}

        <TemplateSwitcher
          templates={templates}
          isPrimary={isPrimary}
          isRunningWithPlan={isRunningWithPlan}
          activePlanName={activePlanName}
          activeTemplateId={activeTemplateId}
          switching={switching}
          healthMap={healthMap}
          onActivate={switchPlan}
          onEdit={handleEditTemplate}
          onDelete={setDeleteTarget}
          onNewTemplate={() => openEditor(null)}
          onStop={stopPlan}
        />

        {/* Activity log */}
        <Card>
          <CardHeader
            title="Plan Activity"
            subtitle={
              logEntries.length > 0
                ? `${logEntries.length} entries${!isPrimary ? " (viewing non-primary instance)" : ""}`
                : !isPrimary
                  ? "Activity logs available on primary instance"
                  : "Waiting for activity..."
            }
          />
          <CardContent>
            <ManagerLog entries={logEntries} />
          </CardContent>
        </Card>

        {/* Plan Editor Modal */}
        <Modal
          isOpen={showEditor}
          title={editingTemplate?.isStock ? "Fork & Edit Template" : "Edit Plan"}
          onClose={closeEditor}
          size="lg"
        >
          <PlanEditor
            initialName={editingTemplate?.name ?? activePlan?.name ?? ""}
            initialTargets={
              editingTemplate?.targets ??
              (activePlan ? planTargetsToEditable(activePlan.targets) : undefined)
            }
            onSave={handleSave}
            onCancel={closeEditor}
          />
        </Modal>

        {/* Delete confirmation */}
        <ConfirmModal
          open={!!deleteTarget}
          title="Delete Template"
          message={`Delete "${deleteTarget?.name}"? This cannot be undone.`}
          confirmLabel="Delete"
          danger
          onConfirm={() => {
            if (deleteTarget) deleteTemplate(deleteTarget);
            setDeleteTarget(null);
          }}
          onCancel={() => setDeleteTarget(null)}
        />
      </div>
    </RequiresApiKey>
  );
}
