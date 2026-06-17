import { useState, useRef, useEffect } from "react";
import { Card } from "../../components/Card";
import { RequiresApiKey } from "../../components/ApiKeyGate";
import { useDataStore } from "../../stores/dataStore";
import { buildMorBuckets } from "../../lib/morBuckets";
import { MorBucketGrid } from "../../components/MorBucketGrid";
import { useChatStore } from "../../stores/chatStore";
import { ChatMessageList } from "./ChatMessageList";
import { ChatSettingsPanel } from "./ChatSettingsPanel";
import { ChatStakeModal } from "./ChatStakeModal";
import { ChatHeader } from "./ChatHeader";
import { ChatInput } from "./ChatInput";
import { useChatSend } from "./useChatSend";
import { useAutoSelectModel } from "./useAutoSelectModel";
import { ChatLoadingState, ChatEmptyState } from "./ChatStates";
import { getContextPreview } from "./chatContext";
import { estimatePayloadBytes, PAYLOAD_BUDGET_BYTES } from "./compact";

export function Chat() {
  const {
    models,
    sessions,
    addLaneToModel,
    refresh,
    expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    chainAccounting,
  } = useDataStore();
  const viewMode = useDataStore((s) => s.viewMode);
  const walletAddress = useDataStore((s) => s.wallet?.address || "");
  const wallet = useDataStore((s) => s.wallet);

  const messages = useChatStore((s) => s.messages);
  const setMessages = useChatStore((s) => s.setMessages);
  const input = useChatStore((s) => s.input);
  const setInput = useChatStore((s) => s.setInput);
  const selectedModel = useChatStore((s) => s.selectedModel);
  const setSelectedModel = useChatStore((s) => s.setSelectedModel);
  const settings = useChatStore((s) => s.settings);
  const setSettings = useChatStore((s) => s.setSettings);
  const sessionTokens = useChatStore((s) => s.sessionTokens);
  const clearChatStore = useChatStore((s) => s.clear);

  const [showSettings, setShowSettings] = useState(false);
  // Tracks whether the user has manually picked a model.
  const userTouchedSelection = useRef(false);

  const handleModelChange = (id: string) => {
    userTouchedSelection.current = true;
    setSelectedModel(id);
  };

  // Fetch-on-mount + focus/visibility refresh
  useEffect(() => {
    refresh();
    const onFocus = () => refresh();
    const onVis = () => {
      if (document.visibilityState === "visible") refresh();
    };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVis);
    };
  }, [refresh]);

  useAutoSelectModel(
    models,
    sessions,
    selectedModel,
    setSelectedModel,
    userTouchedSelection,
  );

  const selectedModelMeta = models.find((m) => m.id === selectedModel);
  const contextWindow = selectedModelMeta?.contextWindow || 8192;
  const selectedModelName = selectedModelMeta?.displayName || selectedModel;
  const selectedSession = sessions.find(
    (s) => s.model === selectedModelName || s.model === selectedModel,
  );
  const selectedModelBlocked = selectedSession?.providerBlocked === true;

  const {
    loading,
    summarizing,
    pendingRetryContent,
    setPendingRetryContent,
    showStakeModal,
    setShowStakeModal,
    handleSend,
    stopGeneration,
    pendingMessageRef,
  } = useChatSend(
    selectedModel,
    selectedModelName,
    selectedModelBlocked,
    contextWindow,
  );

  const contextPreview = getContextPreview(
    settings,
    messages,
    input,
    contextWindow,
  );
  const payloadBytes = estimatePayloadBytes(
    messages.map((m) => ({ role: m.role, content: m.content })),
  );
  const payloadPct = Math.min(
    100,
    Math.round((payloadBytes / PAYLOAD_BUDGET_BYTES) * 100),
  );

  if (!sessionsHydrated && sessions.length === 0) {
    return <ChatLoadingState />;
  }

  if (sessions.length === 0) {
    return <ChatEmptyState viewMode={viewMode} />;
  }

  const morBuckets = buildMorBuckets({
    wallet,
    sessions,
    reclaimableMor: expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    accounting: chainAccounting,
  });

  return (
    <RequiresApiKey feature="Chat">
      <div className="flex-1 min-h-0 flex flex-col">
        {wallet && (
          <div className="mb-2 flex-shrink-0">
            <MorBucketGrid buckets={morBuckets} viewMode={viewMode} compact />
          </div>
        )}

        <ChatHeader
          contextPreview={contextPreview}
          payloadPct={payloadPct}
          summarizing={summarizing}
          sessionTokens={sessionTokens}
          showSettings={showSettings}
          setShowSettings={setShowSettings}
          hasMessages={messages.length > 0}
          onClear={clearChatStore}
        />

        {showSettings && (
          <ChatSettingsPanel settings={settings} setSettings={setSettings} />
        )}

        {selectedModelBlocked && (
          <div className="mb-4 bg-orange-900/30 border border-orange-500/50 rounded-lg p-3 flex items-start gap-3">
            <span className="text-xl">&#9888;&#65039;</span>
            <div>
              <p className="text-orange-300 font-medium">Provider Offline</p>
              <p className="text-orange-400/80 text-sm">
                The provider for{" "}
                <span className="font-medium">{selectedModelName}</span> is not
                responding. Your MOR is staked but you cannot chat until the
                provider comes back online. Select a different model to continue
                chatting.
              </p>
            </div>
          </div>
        )}

        {/* Messages + Input */}
        <Card className="flex-1 min-h-0 overflow-hidden">
          <div className="h-full flex flex-col">
            <div className="flex-1 min-h-0 overflow-y-auto p-2 sm:p-4 space-y-3 sm:space-y-4">
              <ChatMessageList
                messages={messages}
                models={models}
                selectedModelName={selectedModelName}
                walletAddress={walletAddress}
              />
            </div>

            <ChatInput
              input={input}
              setInput={setInput}
              loading={loading}
              messages={messages}
              models={models}
              selectedModel={selectedModel}
              selectedSession={selectedSession}
              viewMode={viewMode}
              pendingRetryContent={pendingRetryContent}
              setPendingRetryContent={setPendingRetryContent}
              setMessages={setMessages}
              clearChatStore={clearChatStore}
              onSend={handleSend}
              onStop={stopGeneration}
              onModelChange={handleModelChange}
            />
          </div>
        </Card>

        {viewMode === "admin" && (
          <ChatStakeModal
            isOpen={showStakeModal}
            onClose={() => setShowStakeModal(false)}
            selectedModel={selectedModel}
            selectedModelName={selectedModelName}
            messages={messages}
            setMessages={setMessages}
            pendingMessageRef={pendingMessageRef}
            setInput={setInput}
            addLaneToModel={addLaneToModel}
          />
        )}
      </div>
    </RequiresApiKey>
  );
}
