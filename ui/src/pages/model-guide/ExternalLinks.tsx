export function ExternalLinks() {
  return (
    <div>
      <h3 className="text-stone-400 text-[10px] uppercase tracking-wider font-mono mb-2">
        External Leaderboards
      </h3>
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-px bg-stone-700/40 border border-stone-700/40">
        <a
          href="https://lmarena.ai/leaderboard"
          target="_blank"
          rel="noopener noreferrer"
          className="bg-stone-900/50 p-3 hover:bg-stone-800/50 transition-colors"
        >
          <div className="text-white text-xs font-medium">
            LMArena (Chatbot Arena)
          </div>
          <div className="text-stone-300 text-xs mt-0.5">
            Community-voted head-to-head rankings
          </div>
        </a>
        <a
          href="https://huggingface.co/spaces/open-llm-leaderboard/open_llm_leaderboard"
          target="_blank"
          rel="noopener noreferrer"
          className="bg-stone-900/50 p-3 hover:bg-stone-800/50 transition-colors"
        >
          <div className="text-white text-xs font-medium">
            Open LLM Leaderboard
          </div>
          <div className="text-stone-300 text-xs mt-0.5">
            Benchmark-based open model rankings
          </div>
        </a>
        <a
          href="https://artificialanalysis.ai/leaderboards/models"
          target="_blank"
          rel="noopener noreferrer"
          className="bg-stone-900/50 p-3 hover:bg-stone-800/50 transition-colors"
        >
          <div className="text-white text-xs font-medium">
            Artificial Analysis
          </div>
          <div className="text-stone-300 text-xs mt-0.5">
            Speed, quality, and cost comparisons
          </div>
        </a>
      </div>
    </div>
  );
}
