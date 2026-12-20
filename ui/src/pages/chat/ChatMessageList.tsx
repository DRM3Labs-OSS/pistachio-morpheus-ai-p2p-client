import { useRef, useEffect, useState } from "react";
import type { ModelSpec } from "../../types";
import type { Message } from "./chatTypes";
import { ChatMessageBubble } from "./ChatMessageBubble";
import { ChatMessageSources, ChatMessageMeta } from "./ChatMessageMeta";

export type { Message } from "./chatTypes";

interface ChatMessageListProps {
  messages: Message[];
  models: ModelSpec[];
  selectedModelName: string;
  walletAddress?: string;
}

export function ChatMessageList({
  messages,
  models,
  selectedModelName,
}: ChatMessageListProps) {
  const messagesEndRef = useRef<HTMLDivElement>(null);
  const [expandedDetails, setExpandedDetails] = useState<Set<string>>(
    new Set(),
  );

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  if (messages.length === 0) {
    return (
      <div className="h-full flex items-center justify-center text-stone-500">
        <div className="text-center">
          <img
            src="/logos/morpheus.png"
            alt="Morpheus"
            className="w-12 h-12 mx-auto mb-4 opacity-50"
          />
          <p className="text-lg">Start a conversation</p>
          <p className="text-sm mt-1">
            Using <span className="text-green-400">{selectedModelName}</span>
          </p>
        </div>
      </div>
    );
  }

  return (
    <>
      {messages.map((msg) => (
        <div
          key={msg.id}
          className={`flex ${msg.role === "user" ? "justify-end gap-2" : "justify-start gap-2"}`}
        >
          {msg.role === "assistant" && (
            <div className="flex-shrink-0 mt-3">
              <img
                src="/logos/morpheus.png"
                alt="Morpheus"
                className="w-6 h-6 rounded-full"
              />
            </div>
          )}
          <div
            className={`max-w-[95%] sm:max-w-[80%] rounded-lg px-3.5 sm:px-4 py-2.5 sm:py-3 overflow-hidden break-words animate-fade-in ${
              msg.role === "user"
                ? "bg-stone-800/90 border border-stone-700/50 text-stone-100"
                : msg.content.startsWith("**Error:")
                  ? "bg-stone-900 border border-red-500/40 text-red-300 [&_*]:break-all"
                  : "bg-stone-900/90 border border-stone-700/60 text-stone-100"
            }`}
          >
            <div
              className={
                msg.role === "assistant"
                  ? "prose prose-invert prose-sm max-w-none prose-pre:bg-stone-800 prose-pre:border prose-pre:border-stone-600 prose-code:text-green-400 prose-code:before:content-none prose-code:after:content-none [&_sup]:text-cyan-400 [&_sup]:text-[10px] [&_sup]:font-mono"
                  : "whitespace-pre-wrap"
              }
            >
              <ChatMessageBubble msg={msg} />
            </div>
            <ChatMessageSources sources={msg.sources} />
            <ChatMessageMeta
              msg={msg}
              models={models}
              expandedDetails={expandedDetails}
              setExpandedDetails={setExpandedDetails}
            />
          </div>
          {msg.role === "user" && (
            <div className="flex-shrink-0 mt-3">
              <div className="w-6 h-6 flex items-center justify-center">
                <svg
                  className="w-5 h-5 text-white"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth={1.5}
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    d="M15.75 6a3.75 3.75 0 1 1-7.5 0 3.75 3.75 0 0 1 7.5 0ZM4.501 20.118a7.5 7.5 0 0 1 14.998 0A17.933 17.933 0 0 1 12 21.75c-2.676 0-5.216-.584-7.499-1.632Z"
                  />
                </svg>
              </div>
            </div>
          )}
        </div>
      ))}
      <div ref={messagesEndRef} />
    </>
  );
}
