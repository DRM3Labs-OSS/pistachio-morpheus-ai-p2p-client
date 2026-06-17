import { useState, useEffect, useCallback } from "react";
import { authFetch } from "./helpers";
import type { ApiKey, Group } from "./types";

export interface CreateKeyPayload {
  name: string;
  group?: string;
  role: string;
  notes?: string;
}

export interface CreateGroupPayload {
  name: string;
  notes?: string;
}

export function useApiKeys(showRevoked: boolean) {
  const [keys, setKeys] = useState<ApiKey[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [loading, setLoading] = useState(true);

  const fetchKeys = useCallback(async () => {
    try {
      const [keysRes, groupsRes] = await Promise.all([
        authFetch(`/admin/api/keys?include_revoked=${showRevoked}`),
        authFetch("/admin/api/groups"),
      ]);
      if (keysRes.ok) {
        const data = await keysRes.json();
        setKeys(data.keys || []);
      }
      if (groupsRes.ok) {
        const data = await groupsRes.json();
        setGroups(data.groups || []);
      }
    } catch (e) {
      console.error("Failed to fetch keys:", e);
    } finally {
      setLoading(false);
    }
  }, [showRevoked]);

  useEffect(() => {
    fetchKeys();
  }, [fetchKeys]);

  /** Create a key. Returns the new key on success, null on failure. */
  const createKey = useCallback(
    async (payload: CreateKeyPayload): Promise<ApiKey | null> => {
      try {
        const res = await authFetch("/admin/api/keys", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
        if (res.ok) {
          const data = await res.json();
          fetchKeys();
          return (data.key || data) as ApiKey;
        }
      } catch (e) {
        console.error("Create failed:", e);
      }
      return null;
    },
    [fetchKeys],
  );

  const revokeKey = useCallback(
    async (keyId: string): Promise<boolean> => {
      try {
        const res = await authFetch(`/admin/api/keys/${keyId}`, {
          method: "DELETE",
        });
        if (res.ok) {
          fetchKeys();
          return true;
        }
      } catch (e) {
        console.error("Revoke failed:", e);
      }
      return false;
    },
    [fetchKeys],
  );

  const createGroup = useCallback(
    async (payload: CreateGroupPayload): Promise<boolean> => {
      try {
        const res = await authFetch("/admin/api/groups", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
        if (res.ok) {
          fetchKeys();
          return true;
        }
      } catch (e) {
        console.error("Create group failed:", e);
      }
      return false;
    },
    [fetchKeys],
  );

  return { keys, groups, loading, createKey, revokeKey, createGroup };
}
