import { chatApi } from "../../api/client";

export interface SummarizableMessage {
  role: "user" | "assistant";
  content: string;
}

export interface SummarizeResult<T extends SummarizableMessage> {
  summary: string | null;
  recent: T[];
}

const KEEP_TAIL_COUNT = 6;

export async function summarizeOlderMessages<T extends SummarizableMessage>(
  messages: T[],
  model: string,
): Promise<SummarizeResult<T>> {
  if (messages.length <= KEEP_TAIL_COUNT)
    return { summary: null, recent: messages };

  const older = messages.slice(0, -KEEP_TAIL_COUNT);
  const recent = messages.slice(-KEEP_TAIL_COUNT);

  const summaryPrompt =
    "Summarize the following conversation in 3-6 sentences, preserving concrete decisions, file paths, and any open questions. Plain prose, no bullet points, no emojis.";
  const formatted = older.map((m) => `${m.role}: ${m.content}`).join("\n\n");

  const result = await chatApi.send({
    messages: [
      { role: "system", content: summaryPrompt },
      { role: "user", content: formatted },
    ],
    model: model || undefined,
    temperature: 0.2,
    max_tokens: 500,
    stream: false,
  });

  if (!result.ok || !result.data) return { summary: null, recent: messages };
  const summary = result.data.choices?.[0]?.message?.content?.trim();
  if (!summary) return { summary: null, recent: messages };
  return { summary, recent };
}
