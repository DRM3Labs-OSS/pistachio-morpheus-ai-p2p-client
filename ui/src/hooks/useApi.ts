import { useCallback, useEffect, useState } from "react";
import type { ApiResponse } from "../types";

interface UseApiState<T> {
  data: T | null;
  loading: boolean;
  error: string | null;
}

interface UseApiOptions {
  autoFetch?: boolean;
  refreshInterval?: number;
}

export function useApi<T>(
  fetcher: () => Promise<ApiResponse<T>>,
  options: UseApiOptions = {},
) {
  const { autoFetch = true, refreshInterval } = options;
  const [state, setState] = useState<UseApiState<T>>({
    data: null,
    loading: autoFetch,
    error: null,
  });

  // Background refresh - don't show loading spinner for existing data
  const fetchBackground = useCallback(async () => {
    const result = await fetcher();
    if (result.ok && result.data !== undefined) {
      setState({ data: result.data, loading: false, error: null });
    }
    // Silently ignore errors on background refresh
  }, [fetcher]);

  // Initial fetch - show loading spinner
  const fetch = useCallback(async () => {
    setState((prev) => ({ ...prev, loading: prev.data === null, error: null }));
    const result = await fetcher();
    if (result.ok && result.data !== undefined) {
      setState({ data: result.data, loading: false, error: null });
    } else {
      setState((prev) => ({
        ...prev,
        loading: false,
        error: result.error || "Unknown error",
      }));
    }
  }, [fetcher]);

  const refetch = useCallback(() => {
    fetch();
  }, [fetch]);

  useEffect(() => {
    if (autoFetch) {
      fetch();
    }
  }, [autoFetch, fetch]);

  useEffect(() => {
    if (!refreshInterval) return;

    const interval = setInterval(fetchBackground, refreshInterval);
    return () => clearInterval(interval);
  }, [refreshInterval, fetchBackground]);

  return { ...state, refetch };
}

// Hook for mutations (POST, PUT, DELETE)
export function useMutation<T, P = void>(
  mutator: (params: P) => Promise<ApiResponse<T>>,
) {
  const [state, setState] = useState<UseApiState<T>>({
    data: null,
    loading: false,
    error: null,
  });

  const mutate = useCallback(
    async (params: P) => {
      setState({ data: null, loading: true, error: null });
      const result = await mutator(params);
      if (result.ok) {
        setState({ data: result.data || null, loading: false, error: null });
        return { ok: true as const, data: result.data };
      } else {
        setState({
          data: null,
          loading: false,
          error: result.error || "Unknown error",
        });
        return { ok: false as const, error: result.error };
      }
    },
    [mutator],
  );

  return { ...state, mutate };
}
