import { Card, CardContent } from "../../components/Card";
import { StyledSelect } from "../../components/StyledSelect";
import { StyledCheckbox } from "../../components/StyledCheckbox";

interface ChatSettings {
  temperature: number;
  maxTokens: number;
  timeoutSeconds: number;
  systemPrompt: string;
  contextStrategy: "full" | "recent" | "summarize";
  noEmoji: boolean;
  streaming: boolean;
}

export type { ChatSettings };

interface ChatSettingsPanelProps {
  settings: ChatSettings;
  setSettings: (settings: ChatSettings) => void;
}

export function ChatSettingsPanel({
  settings,
  setSettings,
}: ChatSettingsPanelProps) {
  return (
    <Card className="mb-4">
      <CardContent className="py-4">
        <h3 className="text-sm font-semibold text-stone-300 mb-3">
          Chat Settings
        </h3>

        {/* Generation settings */}
        <div className="grid grid-cols-2 md:grid-cols-3 gap-x-6 gap-y-4">
          <div>
            <label className="block text-xs font-medium text-stone-400 mb-1.5">
              Temperature
            </label>
            <div className="flex items-center gap-3">
              <input
                type="range"
                min="0"
                max="2"
                step="0.1"
                value={settings.temperature}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    temperature: parseFloat(e.target.value),
                  })
                }
                className="flex-1 accent-green-500 h-1.5"
              />
              <span className="text-sm text-white font-mono w-8 text-right">
                {settings.temperature.toFixed(1)}
              </span>
            </div>
            <p className="text-[11px] text-stone-500 mt-1">
              0 = focused, 2 = creative
            </p>
          </div>
          <div>
            <label className="block text-xs font-medium text-stone-400 mb-1.5">
              Max Tokens
            </label>
            <input
              type="number"
              min="0"
              max="128000"
              value={settings.maxTokens || ""}
              placeholder="Auto (provider decides)"
              onChange={(e) =>
                setSettings({
                  ...settings,
                  maxTokens: parseInt(e.target.value) || 0,
                })
              }
              className="w-full bg-stone-800 border border-stone-600 rounded-md px-3 py-1.5 text-white text-sm focus:outline-none focus:ring-1 focus:ring-green-500 placeholder-stone-500"
            />
            <p className="text-[11px] text-stone-500 mt-1">
              Response cap. Empty = provider decides.
            </p>
          </div>
          <div>
            <label className="block text-xs font-medium text-stone-400 mb-1.5">
              Timeout
            </label>
            <div className="flex items-center gap-2">
              <input
                type="number"
                min="10"
                max="300"
                step="10"
                value={settings.timeoutSeconds}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    timeoutSeconds: parseInt(e.target.value) || 90,
                  })
                }
                className="w-full bg-stone-800 border border-stone-600 rounded-md px-3 py-1.5 text-white text-sm focus:outline-none focus:ring-1 focus:ring-green-500"
              />
              <span className="text-xs text-stone-500 flex-shrink-0">sec</span>
            </div>
            <p className="text-[11px] text-stone-500 mt-1">
              Cancel after this long
            </p>
          </div>
        </div>

        {/* Streaming + Context settings */}
        <div className="mt-4 pt-4 border-t border-stone-700/50">
          <div className="mb-4">
            <StyledCheckbox
              checked={settings.streaming}
              onChange={(v) => setSettings({ ...settings, streaming: v })}
              label="Stream responses (tokens appear as they're generated)"
            />
          </div>
          <div className="max-w-xs">
            <label className="block text-xs font-medium text-stone-400 mb-1.5">
              Context Strategy
            </label>
            <StyledSelect
              value={settings.contextStrategy}
              onChange={(v) =>
                setSettings({
                  ...settings,
                  contextStrategy: v as ChatSettings["contextStrategy"],
                })
              }
              options={[
                { value: "recent", label: "Recent (token-budget)" },
                { value: "summarize", label: "Summarize older messages" },
                { value: "full", label: "Full history" },
              ]}
            />
          </div>
        </div>

        {/* System prompt */}
        <div className="mt-4 pt-4 border-t border-stone-700/50">
          <label className="block text-xs font-medium text-stone-400 mb-1.5">
            System Prompt
          </label>
          <textarea
            value={settings.systemPrompt}
            onChange={(e) =>
              setSettings({ ...settings, systemPrompt: e.target.value })
            }
            placeholder="e.g., You are a helpful coding assistant..."
            rows={2}
            className="w-full bg-stone-800 border border-stone-600 rounded-md px-3 py-2 text-white text-sm resize-none focus:outline-none focus:ring-1 focus:ring-green-500 placeholder-stone-600"
          />
          <p className="text-[11px] text-stone-500 mt-1">
            Appended after an auto-generated preamble that injects the current
            UTC time into every request.
          </p>
          <div className="mt-3">
            <StyledCheckbox
              checked={settings.noEmoji}
              onChange={(v) => setSettings({ ...settings, noEmoji: v })}
              label="Suppress emojis unless I ask for them"
            />
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
