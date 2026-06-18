/**
 * Gateway API Keys Management Page
 *
 * Create, view, and revoke gateway API keys (pst_... bearer tokens) for gateway users.
 * Keys are stored in ~/.pistachio/keys.db (SQLite).
 */

import { useState } from "react";
import { useCopyToast, CopyToast } from "../../components/CopyToast";
import { ConfirmModal } from "../../components/ConfirmModal";
import { useApiKeys } from "./useApiKeys";
import { Toolbar } from "./Toolbar";
import { NewKeyBanner } from "./NewKeyBanner";
import { KeySection } from "./KeySection";
import { GroupList } from "./GroupList";
import { RevokedKeys } from "./RevokedKeys";
import { CreateKeyModal } from "./CreateKeyModal";
import { CreateGroupModal } from "./CreateGroupModal";
import type { ApiKey } from "./types";

export function ApiKeys({ embedded }: { embedded?: boolean } = {}) {
  const [showRevoked, setShowRevoked] = useState(false);
  const [showCreateModal, setShowCreateModal] = useState(false);
  const [showGroupModal, setShowGroupModal] = useState(false);
  const [newKey, setNewKey] = useState<ApiKey | null>(null);
  const [revokeTarget, setRevokeTarget] = useState<ApiKey | null>(null);

  const toast = useCopyToast();
  const { keys, groups, loading, createKey, revokeKey, createGroup } =
    useApiKeys(showRevoked);

  const confirmRevoke = async () => {
    if (revokeTarget) {
      const ok = await revokeKey(revokeTarget.id);
      if (ok) toast.copy("", "Key revoked");
      setRevokeTarget(null);
    }
  };

  const copyKey = (key: string) => {
    toast.copy(key, "Copied to clipboard");
  };

  const activeKeys = keys.filter((k) => !k.revoked_at);
  const revokedKeys = keys.filter((k) => !!k.revoked_at);
  const adminKeys = activeKeys.filter((k) => k.role === "admin");
  const inferenceKeys = activeKeys.filter((k) => k.role === "inference");

  return (
    <div
      className={
        embedded
          ? "space-y-4 p-4"
          : "px-2 sm:px-6 lg:px-8 py-4 lg:py-6 max-w-4xl mx-auto space-y-6"
      }
    >
      <Toolbar
        embedded={embedded}
        onCreateGroup={() => setShowGroupModal(true)}
        onCreateKey={() => setShowCreateModal(true)}
      />

      {newKey && (
        <NewKeyBanner
          apiKey={newKey}
          onCopy={copyKey}
          onDismiss={() => setNewKey(null)}
        />
      )}

      <KeySection
        title="Admin Keys"
        description="Full access to all endpoints — dashboard, sessions, wallet, staking, and inference."
        keys={adminKeys}
        loading={loading}
        onCopy={copyKey}
        onRevoke={setRevokeTarget}
        emptyText="No admin keys"
      />

      <KeySection
        title="Inference Keys"
        description="Inference only — chat completions and model listing. Cannot access admin endpoints."
        keys={inferenceKeys}
        loading={loading}
        onCopy={copyKey}
        onRevoke={setRevokeTarget}
        emptyText="No inference keys yet"
        onCreate={() => setShowCreateModal(true)}
      />

      <GroupList groups={groups} />

      <RevokedKeys
        keys={revokedKeys}
        expanded={showRevoked}
        onToggle={() => setShowRevoked(!showRevoked)}
      />

      <CreateKeyModal
        isOpen={showCreateModal}
        onClose={() => setShowCreateModal(false)}
        groups={groups}
        onCreate={createKey}
        onCreated={(key) => {
          setNewKey(key);
          toast.copy("", "Key created");
        }}
      />

      <CreateGroupModal
        isOpen={showGroupModal}
        onClose={() => setShowGroupModal(false)}
        onCreate={createGroup}
      />

      {/* Revoke Confirm Modal */}
      <ConfirmModal
        open={!!revokeTarget}
        title="Revoke API Key"
        message={`Revoke "${revokeTarget?.name}"? This key will immediately stop working and cannot be restored.`}
        confirmLabel="Revoke"
        danger
        onConfirm={confirmRevoke}
        onCancel={() => setRevokeTarget(null)}
      />

      {/* Toast */}
      <CopyToast visible={toast.visible} label={toast.label} />
    </div>
  );
}
