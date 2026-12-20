import { useCallback, useEffect, useState } from "react";
import { csrfHeaders } from "../../api/client/csrf";
import type { PlanModelTarget } from "../../types";
import type { EditingTemplate, TemplateEntry } from "./types";

interface UseTemplatesArgs {
  planId: string | undefined;
  pollStatus: () => Promise<void>;
  setSwitching: (v: boolean) => void;
}

/**
 * Loads the stock + custom template list and owns all template mutations
 * (save/create, delete, and fetch-for-edit).
 */
export function useTemplates({
  planId,
  pollStatus,
  setSwitching,
}: UseTemplatesArgs) {
  const [templates, setTemplates] = useState<TemplateEntry[]>([]);
  const [refreshKey, setRefreshKey] = useState(0);
  const [editingTemplate, setEditingTemplate] =
    useState<EditingTemplate | null>(null);

  const loadTemplates = useCallback(async () => {
    try {
      const resp = await fetch("/admin/api/templates");
      if (resp.ok) {
        const data = (await resp.json()) as {
          stock?: Array<{
            id: string;
            name: string;
            description: string;
            group?: string;
            targets?: Array<{ modelId: string; displayName: string }>;
          }>;
          custom?: Array<{
            id: string;
            name: string;
            description: string;
            targets?: Array<{ modelId: string; displayName: string }>;
          }>;
        };
        const all: TemplateEntry[] = [
          ...(data.stock || []).map((t) => ({
            id: t.id,
            name: t.name,
            desc: t.description,
            isStock: true,
            group: t.group || "",
            targets: t.targets,
          })),
          ...(data.custom || []).map((t) => ({
            id: t.id,
            name: t.name,
            desc: t.description,
            isStock: false,
            group: "Custom",
            targets: t.targets,
          })),
        ];
        setTemplates(all);
      }
    } catch {
      /* templates will show loading state */
    }
  }, []);

  useEffect(() => {
    loadTemplates();
  }, [planId, refreshKey, loadTemplates]);

  // Save edited plan: create/update custom template, then activate it.
  const saveEditedPlan = useCallback(
    async (name: string, targets: PlanModelTarget[]) => {
      setSwitching(true);
      const id =
        editingTemplate && !editingTemplate.isStock
          ? editingTemplate.id
          : `custom-${Date.now()}`;
      const body = {
        id,
        name,
        description: `${targets.length} models, custom`,
        mode: "fixed",
        targets: targets.map((t, i) => ({
          modelId: t.modelId,
          displayName: t.displayName,
          targetSessions: t.targetSessions,
          morPerSession: t.morPerSession,
          priority: i + 1,
          ...(t.provider
            ? { provider: t.provider, providerEndpoint: t.providerEndpoint }
            : {}),
        })),
      };
      if (editingTemplate && !editingTemplate.isStock) {
        await fetch(`/admin/api/templates/${id}`, {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        });
      } else {
        await fetch("/admin/api/templates", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        });
      }
      const activate = `/admin/api/templates/${id}/activate`;
      await fetch(activate, {
        method: "POST",
        headers: await csrfHeaders(activate, "POST"),
      });
      await pollStatus();
      setRefreshKey((k) => k + 1);
      setSwitching(false);
      setEditingTemplate(null);
    },
    [editingTemplate, pollStatus, setSwitching],
  );

  const deleteTemplate = useCallback(async (t: TemplateEntry) => {
    try {
      const resp = await fetch(`/admin/api/templates/${t.id}`, {
        method: "DELETE",
      });
      if (resp.ok) {
        setRefreshKey((k) => k + 1);
      }
    } catch {
      /* silently fail */
    }
  }, []);

  const fetchTemplateForEdit = useCallback(async (t: TemplateEntry) => {
    const resp = await fetch(`/admin/api/templates/${t.id}`);
    if (resp.ok) {
      const tpl = await resp.json();
      setEditingTemplate({
        id: tpl.id,
        name: t.isStock ? `${tpl.name} (custom)` : tpl.name,
        targets: (tpl.targets || []).map(
          (tt: {
            modelId: string;
            displayName: string;
            targetSessions: number;
            morPerSession: number;
            priority: number;
            provider?: string;
            providerEndpoint?: string;
          }) => ({
            modelId: tt.modelId,
            displayName: tt.displayName,
            targetSessions: tt.targetSessions,
            morPerSession: tt.morPerSession,
            priority: tt.priority,
            ...(tt.provider
              ? { provider: tt.provider, providerEndpoint: tt.providerEndpoint }
              : {}),
          }),
        ),
        isStock: t.isStock,
      });
    }
  }, []);

  return {
    templates,
    editingTemplate,
    setEditingTemplate,
    saveEditedPlan,
    deleteTemplate,
    fetchTemplateForEdit,
  };
}
