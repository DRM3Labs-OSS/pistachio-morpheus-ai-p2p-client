import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { ModelDropdown } from "./ModelDropdown";
import type { ModelSpec } from "../../types";
import type { ModelStakeInfo } from "./useModelStakeInfo";

const MODELS: ModelSpec[] = [
  {
    id: "deepseek-v4-flash",
    displayName: "DeepSeek V4 Flash",
    family: "deepseek",
    contextWindow: 128000,
    lanes: 4,
    status: "healthy",
    speedTier: "fast",
    costTier: "allotment",
  },
  {
    id: "qwen3-next-80b",
    displayName: "Qwen 3 Next 80B",
    family: "qwen",
    contextWindow: 143000,
    lanes: 0,
    status: "healthy",
    speedTier: "fast",
    costTier: "allotment",
  },
  {
    id: "glm-5.3-flash",
    displayName: "GLM 5.3 Flash",
    family: "glm",
    contextWindow: 128000,
    lanes: 0,
    status: "healthy",
    speedTier: "fast",
    costTier: "allotment",
  },
];

const INFO: ModelStakeInfo = {
  getStakeCount: (m) => (m.id === "deepseek-v4-flash" ? 4 : 0),
  getLiveCount: (m) => (m.id === "deepseek-v4-flash" ? 4 : 0),
  getCooldown: () => 0,
  isModelBlocked: () => false,
};

describe("ModelDropdown", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("shows only available models by default and hides unavailable models", () => {
    const html = renderToStaticMarkup(
      <ModelDropdown
        models={MODELS}
        selectedModel="deepseek-v4-flash"
        onSelect={() => {}}
        onQuickStake={() => {}}
        info={INFO}
      />,
    );
    expect(html).toContain("Available Models (1)");
    expect(html).toContain("DeepSeek V4 Flash");
    expect(html).toContain("Hide unavailable");
    expect(html).toContain("Show 2 unavailable models to quick-stake");
    expect(html).not.toContain("Qwen 3 Next 80B");
    expect(html).not.toContain("GLM 5.3 Flash");
  });

  it("reveals unavailable models with Stake shortcut when hide-unavailable is off", () => {
    const fakeStorage = {
      getItem: vi.fn().mockReturnValue("false"),
      setItem: vi.fn(),
    };
    vi.stubGlobal("window", { localStorage: fakeStorage });
    const html = renderToStaticMarkup(
      <ModelDropdown
        models={MODELS}
        selectedModel="deepseek-v4-flash"
        onSelect={() => {}}
        onQuickStake={() => {}}
        info={INFO}
      />,
    );
    expect(html).toContain("DeepSeek V4 Flash");
    expect(html).toContain("Qwen 3 Next 80B");
    expect(html).toContain("GLM 5.3 Flash");
    expect(html).toContain("Stake →");
    expect(html).toContain("click to stake a lane");
    vi.unstubAllGlobals();
  });
});
