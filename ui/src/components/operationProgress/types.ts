/** Public types for OperationProgress. */
import type { Operation } from "../../api/client/operations";

export interface OperationStage {
  key: string;
  label: string;
  /** Predicate that returns 'done' / 'active' / 'pending' / 'failed' given the current operation. */
  state: (op: Operation | null) => "pending" | "active" | "done" | "failed";
  /** Optional subtitle rendered under the label. Second arg is the session currently in-flight (parsed from logs). */
  detail?: (
    op: Operation | null,
    currentSession?: string | null,
  ) => string | undefined;
}

export interface OperationProgressProps {
  operationId: string | null;
  title: string;
  subtitle?: string;
  stages: OperationStage[];
  /** Called once when the op reaches status=done with its result payload. */
  onComplete?: (result: Record<string, unknown>) => void;
  /** Called once when the op reaches status=failed with the error. */
  onFail?: (error: string) => void;
  onClose: () => void;
}
