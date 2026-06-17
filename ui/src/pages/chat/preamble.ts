import type { ChatSettings } from "./ChatSettingsPanel";

export function buildPreamble(settings: ChatSettings): string {
  const parts: string[] = [];
  parts.push(`Current time (UTC): ${new Date().toISOString()}`);
  if (settings.noEmoji) {
    parts.push(
      "IMPORTANT: Never use emojis, emoticons, or Unicode symbols like smileys in your responses. Use plain text only. This rule applies to every response without exception, unless the user explicitly asks for emojis.",
    );
  }
  return parts.join("\n");
}
