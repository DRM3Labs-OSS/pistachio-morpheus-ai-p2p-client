import { Section, Bullet, Warning, Limit } from "./providersPrimitives";

export {
  LoadBehaviorSection,
  KnownProvidersSection,
  ProtocolGapsSection,
} from "./ProvidersSectionsB";

export function ArchitectureSection() {
  return (
    <Section title="Provider Architecture">
      <p className="text-sm text-stone-300 mb-4">
        A Morpheus "provider" is three independent layers. Only the first is
        visible to you before you stake.
      </p>
      <div className="space-y-3">
        <div className="border border-green-800/40 bg-green-900/10 px-4 py-3">
          <div className="text-sm font-semibold text-green-400 mb-1">
            Layer 1: On-Chain (visible)
          </div>
          <p className="text-sm text-stone-300">
            A wallet address with registered bids. Each bid declares a model
            name and a price per second. This is all you can see before
            staking. The bid does not declare capacity, max tokens, context
            limits, or throughput.
          </p>
        </div>
        <div className="border border-stone-700/60 bg-stone-800/20 px-4 py-3">
          <div className="text-sm font-semibold text-stone-400 mb-1">
            Layer 2: Proxy-Router (opaque)
          </div>
          <p className="text-sm text-stone-300">
            A Go binary (
            <code className="text-xs text-cyan-400">
              morpheus-lumerin-node
            </code>
            ) listening on a TCP port. Handles{" "}
            <code className="text-xs text-cyan-400">session.request</code>,{" "}
            <code className="text-xs text-cyan-400">session.prompt</code>, and{" "}
            <code className="text-xs text-cyan-400">session.report</code>. Has
            internal settings like{" "}
            <code className="text-xs text-cyan-400">ConcurrentSlots</code> per
            bid that limit how many sessions it will approve. These settings
            are not visible on-chain.
          </p>
        </div>
        <div className="border border-stone-700/60 bg-stone-800/20 px-4 py-3">
          <div className="text-sm font-semibold text-stone-400 mb-1">
            Layer 3: LLM Backend (opaque)
          </div>
          <p className="text-sm text-stone-300">
            The actual inference engine — vLLM, LiteLLM, a Venice API key, or
            anything else. The backend has its own{" "}
            <code className="text-xs text-cyan-400">max_tokens</code>, context
            window, GPU count, and concurrency limits. None of these are
            exposed through the Morpheus protocol.
          </p>
        </div>
      </div>
    </Section>
  );
}

export function ConcurrencySection({ totalLanes }: { totalLanes: number }) {
  return (
    <Section title="Sessions, Lanes, and Concurrency">
      <ul className="space-y-2">
        <Bullet>
          <strong>Session</strong> = on-chain MOR lock. Created by{" "}
          <code className="text-xs text-cyan-400">openSession()</code>. Your
          MOR returns when you close the session. A session is a billing
          relationship with the provider.
        </Bullet>
        <Bullet>
          <strong>Lane</strong> = Pistachio's local mutex. One request per
          session at a time. The Morpheus protocol enforces 1 concurrent
          request per session at the provider (per-session semaphore in the
          proxy-router).
        </Bullet>
        <Warning>
          <strong>20 sessions to the same provider ≠ 20x throughput.</strong>{" "}
          If the provider has 1 GPU, requests queue at the backend. You get 20
          billing lanes but the actual concurrent inference depends on the
          provider's hardware. More sessions to one provider increases your
          queue depth, not your throughput.
        </Warning>
        <Bullet>
          For real concurrency, you need sessions across{" "}
          <strong>different providers</strong> serving the same model.
          Currently most models have only one provider on the network.
        </Bullet>
      </ul>
      {totalLanes > 0 && (
        <div className="mt-3 px-3 py-2 bg-stone-800/40 border border-stone-700/40 text-xs text-stone-400">
          You currently have {totalLanes} lane{totalLanes !== 1 ? "s" : ""}{" "}
          staked. Check how many distinct providers you're connected to on the
          Sessions page.
        </div>
      )}
    </Section>
  );
}

export function TokenLimitsSection() {
  return (
    <Section title="Token Limits: Catalog vs Reality">
      <ul className="space-y-2">
        <Warning>
          The model catalog says "128K context, 8192 max output." Those
          numbers describe the <strong>model architecture</strong> — what the
          model was trained to support. They do NOT describe what the provider
          is configured to serve.
        </Warning>
        <Limit>
          There is no field in the Morpheus bid structure for providers to
          declare their actual configured{" "}
          <code className="text-xs text-cyan-400">max_tokens</code>, context
          limit, or throughput. Consumers discover these limits by hitting
          them.
        </Limit>
        <Bullet>
          <strong>Observed:</strong> provider.mor.org returns ~1,800
          completion tokens regardless of{" "}
          <code className="text-xs text-cyan-400">max_tokens</code> in the
          request. The response comes back with{" "}
          <code className="text-xs text-cyan-400">finish_reason: stop</code>{" "}
          as if the model chose to stop, but the backend is silently capping
          output.
        </Bullet>
        <Bullet>
          This means: if your use case needs 8K token completions (long-form
          articles, detailed analysis), you may need to chunk your requests or
          find a provider configured for longer output.
        </Bullet>
      </ul>
      <div className="mt-4 border border-amber-800/30 bg-amber-900/10 px-4 py-3">
        <div className="text-xs font-semibold text-amber-400 mb-1">
          For the Morpheus team
        </div>
        <p className="text-xs text-stone-400">
          Provider bids should include{" "}
          <code className="text-cyan-400">max_completion_tokens</code>,{" "}
          <code className="text-cyan-400">max_context_tokens</code>, and{" "}
          <code className="text-cyan-400">concurrent_slots</code> as
          provider-declared fields. Without these, consumers cannot make
          informed staking decisions. The gap between "model supports 128K"
          and "provider serves 2K" is invisible and wastes MOR.
        </p>
      </div>
    </Section>
  );
}
