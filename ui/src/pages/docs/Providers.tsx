import { useCallback, useState } from "react";
import { useDataStore } from "../../stores/dataStore";
import { MARKDOWN } from "./providersMarkdown";
import {
  ArchitectureSection,
  ConcurrencySection,
  TokenLimitsSection,
  LoadBehaviorSection,
  KnownProvidersSection,
  ProtocolGapsSection,
} from "./ProvidersContent";

export function Providers() {
  const { sessions } = useDataStore();
  const totalLanes = sessions?.reduce((a, g) => a + (g.lanes || 0), 0) ?? 0;
  const [copied, setCopied] = useState(false);

  const copyMarkdown = useCallback(() => {
    navigator.clipboard.writeText(MARKDOWN).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    });
  }, []);

  return (
    <div className="space-y-6 max-w-4xl mx-auto pb-12">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">Morpheus Providers</h1>
          <p className="text-sm text-stone-400 mt-1">
            What you're actually getting when you stake MOR. Provider
            architecture, known limits, and operational reality.
          </p>
        </div>
        <button
          onClick={copyMarkdown}
          className="px-3 py-1.5 text-xs font-mono border border-stone-600 text-stone-400 hover:text-stone-200 hover:border-stone-500 transition-colors shrink-0"
        >
          {copied ? "Copied!" : "Copy as Markdown"}
        </button>
      </div>

      <ArchitectureSection />
      <ConcurrencySection totalLanes={totalLanes} />
      <TokenLimitsSection />
      <LoadBehaviorSection />
      <KnownProvidersSection />
      <ProtocolGapsSection />

      <div className="text-sm text-stone-500 text-center">
        Last updated: 2026-05-19 &middot; Based on live network testing
      </div>
    </div>
  );
}
