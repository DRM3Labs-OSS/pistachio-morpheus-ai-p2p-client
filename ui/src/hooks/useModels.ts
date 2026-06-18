import { useCallback } from "react";
import { modelsApi } from "../api/client";
import { useApi } from "./useApi";

export function useModels() {
  const fetcher = useCallback(() => modelsApi.getAll(), []);
  return useApi(fetcher, { autoFetch: true });
}
