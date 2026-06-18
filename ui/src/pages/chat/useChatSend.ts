import { useState, useRef } from "react";
import { useChatStore } from "../../stores/chatStore";
import { useDataStore } from "../../stores/dataStore";
import { summarizeOlderMessages } from "./summarize";
import { isNoSessionError, friendlyError } from "./chatErrors";
import { buildApiMessages, buildCatchApiMessages } from "./chatContext";
import { noSessionContent } from "./chatSendHelpers";
import { runStreamingSend, runNonStreamingSend } from "./chatSendPaths";
import type { SendPathContext } from "./chatSendPaths";
import type { Message } from "./ChatMessageList";

interface UseChatSendResult {
  loading: boolean;
  summarizing: boolean;
  pendingRetryContent: string | null;
  setPendingRetryContent: (v: string | null) => void;
  showStakeModal: boolean;
  setShowStakeModal: (v: boolean) => void;
  handleSend: () => Promise<void>;
  stopGeneration: () => void;
  pendingMessageRef: React.MutableRefObject<string | null>;
}

export function useChatSend(
  selectedModel: string,
  selectedModelName: string,
  selectedModelBlocked: boolean,
  contextWindow: number,
): UseChatSendResult {
  const messages = useChatStore((s) => s.messages);
  const setMessages = useChatStore((s) => s.setMessages);
  const input = useChatStore((s) => s.input);
  const setInput = useChatStore((s) => s.setInput);
  const setSelectedModel = useChatStore((s) => s.setSelectedModel);
  const settings = useChatStore((s) => s.settings);

  const { models, sessions } = useDataStore();
  const viewMode = useDataStore((s) => s.viewMode);

  const [loading, setLoading] = useState(false);
  const [summarizing, setSummarizing] = useState(false);
  const [showStakeModal, setShowStakeModal] = useState(false);
  const [pendingRetryContent, setPendingRetryContent] = useState<string | null>(
    null,
  );
  const abortControllerRef = useRef<AbortController | null>(null);
  const pendingMessageRef = useRef<string | null>(null);
  const triedModelsRef = useRef<Set<string>>(new Set());

  /** Patch the in-flight assistant message by id. */
  const patchAssistant = (assistantId: string, patch: Partial<Message>) =>
    setMessages((prev) =>
      prev.map((m) => (m.id === assistantId ? { ...m, ...patch } : m)),
    );

  const handleNoSession = (assistantId: string, pending: string) => {
    patchAssistant(assistantId, {
      content: noSessionContent(viewMode),
      isStreaming: false,
    });
    pendingMessageRef.current = pending;
    if (viewMode === "admin") setShowStakeModal(true);
    setLoading(false);
  };

  const handleSend = async () => {
    if (!input.trim() || loading) return;

    if (selectedModelBlocked) {
      setMessages((prev) => [
        ...prev,
        { id: Date.now().toString(), role: "user", content: input.trim() },
        {
          id: (Date.now() + 1).toString(),
          role: "assistant",
          content: `⚠️ Cannot send message: The provider for **${selectedModelName}** is offline and not responding to requests. Please select a different model with a working provider.`,
        },
      ]);
      setInput("");
      return;
    }

    // Fresh send — reset tried-models tracker
    triedModelsRef.current = new Set();

    const userMessage: Message = {
      id: Date.now().toString(),
      role: "user",
      content: input.trim(),
    };
    setMessages((prev) => [...prev, userMessage]);
    setInput("");
    setLoading(true);

    const assistantId = (Date.now() + 1).toString();
    setMessages((prev) => [
      ...prev,
      {
        id: assistantId,
        role: "assistant",
        content: "",
        isStreaming: true,
        streamStartedAt: Date.now(),
      },
    ]);

    const startTime = Date.now();
    abortControllerRef.current = new AbortController();

    const TIMEOUT_MS = settings.timeoutSeconds * 1000;
    let timeoutId: ReturnType<typeof setTimeout> | null = null;
    const resetTimeout = () => {
      if (timeoutId) clearTimeout(timeoutId);
      timeoutId = setTimeout(() => {
        abortControllerRef.current?.abort();
        patchAssistant(assistantId, {
          content:
            "Pistachio: Request timed out waiting for provider. The model may be unavailable.",
          isStreaming: false,
        });
        setLoading(false);
      }, TIMEOUT_MS);
    };

    try {
      resetTimeout();

      let summaryNote: string | null = null;
      let contextMessages = messages;
      if (settings.contextStrategy === "summarize") {
        setSummarizing(true);
        try {
          const summarized = await summarizeOlderMessages(
            messages.map((m) => ({
              role: m.role as "user" | "assistant",
              content: m.content,
            })),
            selectedModel,
          );
          summaryNote = summarized.summary;
          contextMessages = summarized.recent as typeof messages;
        } finally {
          setSummarizing(false);
        }
        resetTimeout();
      }

      const apiMessages = buildApiMessages({
        settings,
        messages: contextMessages,
        pendingContent: userMessage.content,
        contextWindow,
        summaryNote,
        applyRecentStrategy: settings.contextStrategy === "recent",
      });

      const pathCtx: SendPathContext = {
        assistantId,
        apiMessages,
        settings,
        startTime,
        models,
        sessions,
        triedModels: triedModelsRef.current,
        selectedModel,
        initialModel: selectedModel,
        initialModelName: selectedModelName,
        pendingContent: userMessage.content,
        abortSignal: abortControllerRef.current?.signal,
        resetTimeout,
        patchAssistant,
        setSelectedModel,
        setLoading,
        setPendingRetryContent,
        handleNoSession,
      };

      if (settings.streaming) {
        await runStreamingSend(pathCtx);
      } else {
        await runNonStreamingSend(pathCtx);
      }
    } catch (err) {
      if (abortControllerRef.current?.signal.aborted) return;
      const errorMsg = err instanceof Error ? err.message : "Unknown error";
      if (isNoSessionError(errorMsg)) {
        handleNoSession(assistantId, userMessage.content);
        return;
      }
      const catchApiMessages = buildCatchApiMessages(
        settings,
        messages,
        userMessage.content,
        contextWindow,
      );
      const catchRawRequest = {
        messages: catchApiMessages,
        model: selectedModel || undefined,
        temperature: settings.temperature,
        max_tokens: settings.maxTokens,
        stream: false,
      };
      patchAssistant(assistantId, {
        content: `**Error:** ${friendlyError(errorMsg)}`,
        isStreaming: false,
        model: selectedModel,
        rawRequest: catchRawRequest,
        rawResponse: { error: { message: errorMsg } },
      });
    } finally {
      if (timeoutId) clearTimeout(timeoutId);
      setLoading(false);
      abortControllerRef.current = null;
    }
  };

  const stopGeneration = () => {
    abortControllerRef.current?.abort();
    setMessages((prev) =>
      prev.map((m) =>
        m.isStreaming
          ? {
              ...m,
              content: m.content || "",
              isStreaming: false,
              stopped: true,
            }
          : m,
      ),
    );
    setLoading(false);
  };

  return {
    loading,
    summarizing,
    pendingRetryContent,
    setPendingRetryContent,
    showStakeModal,
    setShowStakeModal,
    handleSend,
    stopGeneration,
    pendingMessageRef,
  };
}
