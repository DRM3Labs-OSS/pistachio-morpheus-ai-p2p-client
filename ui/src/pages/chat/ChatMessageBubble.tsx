import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { Message } from "./chatTypes";
import { ElapsedTimer } from "./ChatMessageParts";

/** Renders the textual body of a message: thinking block, markdown content,
 *  streaming/stopped indicators. */
export function ChatMessageBubble({ msg }: { msg: Message }) {
  return (
    <>
      {/* Thinking block — shown above content for thinking models */}
      {msg.thinking && (
        <details className="mb-2 text-xs">
          <summary className="cursor-pointer text-violet-400 font-medium">
            Thought for{" "}
            {msg.latencyMs ? `${(msg.latencyMs / 1000).toFixed(1)}s` : "..."}
          </summary>
          <div className="mt-1 pl-3 border-l-2 border-violet-500/30 text-stone-400 whitespace-pre-wrap text-xs max-h-40 overflow-y-auto">
            {msg.thinking}
          </div>
        </details>
      )}
      {msg.role === "assistant" && msg.content && !msg.isStreaming ? (
        <ReactMarkdown
          remarkPlugins={[remarkGfm]}
          components={{
            p: ({ children, ...props }) => {
              const processChildren = (
                child: React.ReactNode,
              ): React.ReactNode => {
                if (typeof child !== "string") return child;
                const parts = child.split(/(\^[\d,\s]+\^)/g);
                if (parts.length === 1) return child;
                return parts.map((part, i) => {
                  const match = part.match(/^\^([\d,\s]+)\^$/);
                  if (match) return <sup key={i}>[{match[1]}]</sup>;
                  return part;
                });
              };
              const processed = Array.isArray(children)
                ? children.map(processChildren)
                : processChildren(children);
              return <p {...props}>{processed}</p>;
            },
          }}
        >
          {msg.content
            .replace(/^(\*\*[^*\n]+\*\*)$/gm, "\n### $1\n")
            .replace(/\n(#{1,4}\s)/g, "\n\n$1")}
        </ReactMarkdown>
      ) : (
        <>
          {msg.content || (msg.isStreaming ? "" : "")}
          {msg.isStreaming && (
            <span className="inline-flex items-center gap-2 text-stone-400">
              {!msg.content && (
                <>
                  <span className="text-xs font-medium text-stone-400">
                    Thinking...
                  </span>
                  <ElapsedTimer startedAt={msg.streamStartedAt} />
                </>
              )}
              <span
                className="inline-block w-1.5 h-1.5 bg-green-400 rounded-full"
                style={{
                  animation: "thinking-pulse 0.6s ease-in-out infinite",
                  animationDelay: "0s",
                }}
              />
              <span
                className="inline-block w-1.5 h-1.5 bg-green-400 rounded-full"
                style={{
                  animation: "thinking-pulse 0.6s ease-in-out infinite",
                  animationDelay: "0.2s",
                }}
              />
              <span
                className="inline-block w-1.5 h-1.5 bg-green-400 rounded-full"
                style={{
                  animation: "thinking-pulse 0.6s ease-in-out infinite",
                  animationDelay: "0.4s",
                }}
              />
            </span>
          )}
          {msg.stopped && !msg.content && (
            <span className="text-stone-500 italic text-sm">
              Stopped by user
            </span>
          )}
        </>
      )}
    </>
  );
}
