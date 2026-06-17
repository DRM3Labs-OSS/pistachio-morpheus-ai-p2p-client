import { useState } from "react";
import { sessionsApi } from "../../api/client";
import type { Message } from "./ChatMessageList";

interface UseStakeSessionArgs {
  selectedModel: string;
  setMessages: React.Dispatch<React.SetStateAction<Message[]>>;
  pendingMessageRef: React.MutableRefObject<string | null>;
  setInput: (value: string) => void;
  addLaneToModel: (modelId: string) => void;
  onClose: () => void;
}

export interface UseStakeSessionResult {
  stakeAmount: number;
  setStakeAmount: (v: number) => void;
  staking: boolean;
  stakeError: string | null;
  setStakeError: (v: string | null) => void;
  handleStake: () => Promise<void>;
}

/** Replace the trailing "No active session" assistant message with success. */
function markSessionCreated(
  setMessages: UseStakeSessionArgs["setMessages"],
  content: string,
) {
  setMessages((prev) => {
    const lastMsg = prev[prev.length - 1];
    if (
      lastMsg &&
      lastMsg.role === "assistant" &&
      lastMsg.content.includes("No active session")
    ) {
      return prev.map((m) =>
        m.id === lastMsg.id ? { ...m, content } : m,
      );
    }
    return prev;
  });
}

/** Poll sessions after a timeout to see if the stake actually landed. */
async function sessionLandedAfterTimeout(
  selectedModel: string,
): Promise<boolean> {
  await new Promise((r) => setTimeout(r, 3000));
  try {
    const sessionsResult = await sessionsApi.getAll();
    if (sessionsResult.ok && sessionsResult.data) {
      return !!sessionsResult.data?.some((s: { model: string }) =>
        (s.model || "")
          .toLowerCase()
          .includes((selectedModel || "").toLowerCase().replace(":web", "")),
      );
    }
  } catch {
    /* Fall through */
  }
  return false;
}

export function useStakeSession({
  selectedModel,
  setMessages,
  pendingMessageRef,
  setInput,
  addLaneToModel,
  onClose,
}: UseStakeSessionArgs): UseStakeSessionResult {
  const [stakeAmount, setStakeAmount] = useState<number>(100);
  const [staking, setStaking] = useState(false);
  const [stakeError, setStakeError] = useState<string | null>(null);

  const finishSuccess = (content: string) => {
    setStakeError(null);
    addLaneToModel(selectedModel);
    markSessionCreated(setMessages, content);
    onClose();
    setStaking(false);
    if (pendingMessageRef.current) {
      setInput(pendingMessageRef.current);
      pendingMessageRef.current = null;
    }
  };

  const handleStake = async () => {
    setStaking(true);
    setStakeError(null);
    try {
      const result = await sessionsApi.create(selectedModel, stakeAmount);
      if (result.ok) {
        finishSuccess("✅ Session created! You can now chat with this model.");
        return;
      }

      let errorMsg = result.error || "Failed to create session";
      try {
        const parsed = JSON.parse(errorMsg);
        errorMsg = parsed.error || parsed.message || errorMsg;
      } catch {
        errorMsg = errorMsg
          .replace(/^\{"error":"/, "")
          .replace(/"\}$/, "")
          .replace(/\\"/g, '"');
      }

      if (errorMsg.includes("timed out")) {
        if (await sessionLandedAfterTimeout(selectedModel)) {
          finishSuccess(
            "✅ Session created! The transaction succeeded despite the timeout.",
          );
          return;
        }
        errorMsg =
          "Transaction timed out. Checking... If the stake went through, refresh the page. Otherwise, retry.";
      }
      setStakeError(errorMsg);
      setStaking(false);
    } catch (err) {
      let errMsg = err instanceof Error ? err.message : "Unknown error";
      errMsg = errMsg.replace(/^\{"error":"/, "").replace(/"\}$/, "");

      if (errMsg.includes("timed out")) {
        if (await sessionLandedAfterTimeout(selectedModel)) {
          finishSuccess(
            "✅ Session created! Transaction succeeded despite timeout.",
          );
          return;
        }
        errMsg =
          "Transaction timed out. Checking... Refresh the page to see if it succeeded.";
      }
      setStakeError(errMsg);
      setStaking(false);
    }
  };

  return {
    stakeAmount,
    setStakeAmount,
    staking,
    stakeError,
    setStakeError,
    handleStake,
  };
}
