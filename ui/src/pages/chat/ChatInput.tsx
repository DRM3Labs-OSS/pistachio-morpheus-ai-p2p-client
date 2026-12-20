import { Button } from "../../components/Button";
import { ModelSelector } from "../../components/ModelSelector";
import { compactToPayloadBudget, PAYLOAD_BUDGET_BYTES } from "./compact";
import type { Message } from "./ChatMessageList";
import type { ModelSpec } from "../../types";

interface ChatInputProps {
  input: string;
  setInput: (v: string) => void;
  loading: boolean;
  messages: Message[];
  models: ModelSpec[];
  selectedModel: string;
  selectedSession: { stakeAmount: string } | undefined;
  viewMode: string;
  pendingRetryContent: string | null;
  setPendingRetryContent: (v: string | null) => void;
  setMessages: (updater: Message[] | ((prev: Message[]) => Message[])) => void;
  clearChatStore: () => void;
  onSend: () => void;
  onStop: () => void;
  onModelChange: (id: string) => void;
  onQuickStake?: (model: ModelSpec) => void;
}

export function ChatInput({
  input,
  setInput,
  loading,
  messages,
  models,
  selectedModel,
  selectedSession,
  viewMode,
  pendingRetryContent,
  setPendingRetryContent,
  setMessages,
  clearChatStore,
  onSend,
  onStop,
  onModelChange,
  onQuickStake,
}: ChatInputProps) {
  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      onSend();
    }
  };

  return (
    <div className="flex-shrink-0 border-t border-stone-700 p-2 sm:p-4">
      {pendingRetryContent && !loading && (
        <div className="flex gap-2 mb-2">
          <button
            className="text-xs px-3 py-1.5 rounded bg-green-700 hover:bg-green-600 text-white font-medium"
            onClick={() => {
              const compacted = compactToPayloadBudget(
                messages
                  .filter((m) => !m.content.startsWith("**Payload too large"))
                  .map((m) => ({ role: m.role, content: m.content })),
                PAYLOAD_BUDGET_BYTES * 0.7,
              );
              const cleaned = messages.filter(
                (m) => !m.content.startsWith("**Payload too large"),
              );
              setMessages(cleaned.slice(-compacted.kept.length));
              setInput(pendingRetryContent);
              setPendingRetryContent(null);
            }}
          >
            Compact and retry
          </button>
          <button
            className="text-xs px-3 py-1.5 rounded bg-stone-700 hover:bg-stone-600 text-stone-300 font-medium"
            onClick={() => {
              clearChatStore();
              setPendingRetryContent(null);
            }}
          >
            Clear thread
          </button>
        </div>
      )}
      <div className="rounded-lg bg-stone-900/95 border border-stone-700/80 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)] transition-all duration-150 focus-within:border-green-500/50 focus-within:ring-2 focus-within:ring-green-500/15">
        <textarea
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Message Pistachio... (Enter to send, Shift+Enter for new line)"
          rows={2}
          className="w-full bg-transparent px-3.5 pt-3 pb-2 text-sm text-white placeholder-stone-500 resize-none focus:outline-none"
        />
        <div className="flex items-center justify-between gap-2 px-3 pb-2.5 pt-1 border-t border-stone-800/80">
          <div className="flex items-center gap-3 min-w-0">
            <ModelSelector
              models={models}
              selectedModel={selectedModel}
              onSelect={onModelChange}
              onQuickStake={viewMode === "admin" ? onQuickStake : undefined}
              inline
            />
            {selectedSession &&
              viewMode === "admin" &&
              selectedSession.stakeAmount && (
                <span className="text-purple-400/90 font-mono text-[11px] hidden sm:inline">
                  {selectedSession.stakeAmount}
                </span>
              )}
          </div>
          {loading ? (
            <Button variant="stop" size="sm" onClick={onStop}>
              Stop
            </Button>
          ) : (
            <Button size="sm" onClick={onSend} disabled={!input.trim()}>
              Send
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
