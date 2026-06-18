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
      <div className="flex items-end gap-2 sm:gap-3">
        <textarea
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Type a message..."
          rows={1}
          className="flex-1 bg-stone-800 border border-stone-700 rounded-lg px-3 sm:px-4 py-2.5 sm:py-3 text-white placeholder-stone-500 resize-none focus:outline-none focus:ring-2 focus:ring-green-500"
        />
        {loading ? (
          <Button variant="stop" onClick={onStop}>
            Stop
          </Button>
        ) : (
          <Button onClick={onSend} disabled={!input.trim()}>
            Send
          </Button>
        )}
      </div>
      <div className="mt-2 flex items-center justify-between">
        <ModelSelector
          models={models}
          selectedModel={selectedModel}
          onSelect={onModelChange}
          inline
        />
        {selectedSession &&
          viewMode === "admin" &&
          selectedSession.stakeAmount && (
            <span className="text-purple-400 text-xs hidden sm:inline">
              {selectedSession.stakeAmount}
            </span>
          )}
      </div>
    </div>
  );
}
