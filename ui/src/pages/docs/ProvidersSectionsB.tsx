import { Section, Bullet, Warning, Limit } from "./providersPrimitives";

export function LoadBehaviorSection() {
  return (
    <Section title="Behavior Under Load">
      <p className="text-sm text-stone-300 mb-3">
        Based on sustained testing against provider.mor.org (2026-05-19).
        These numbers reflect one specific provider — other providers will
        have different characteristics.
      </p>
      <div className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-stone-700 text-left text-stone-400">
              <th className="py-2 pr-4">Load</th>
              <th className="py-2 pr-4">RPM</th>
              <th className="py-2 pr-4">Median Latency</th>
              <th className="py-2 pr-4">Success</th>
              <th className="py-2">Notes</th>
            </tr>
          </thead>
          <tbody className="text-stone-300">
            <tr className="border-b border-stone-800/40">
              <td className="py-2 pr-4 text-green-400">
                Light (1-2 concurrent)
              </td>
              <td className="py-2 pr-4 font-mono">~300</td>
              <td className="py-2 pr-4 font-mono">1.5s</td>
              <td className="py-2 pr-4 text-green-400">98%</td>
              <td className="py-2 text-stone-400">
                Short prompts, short completions
              </td>
            </tr>
            <tr className="border-b border-stone-800/40">
              <td className="py-2 pr-4 text-amber-400">
                Medium (5 concurrent, 8K requested)
              </td>
              <td className="py-2 pr-4 font-mono">6</td>
              <td className="py-2 pr-4 font-mono">23s</td>
              <td className="py-2 pr-4 text-amber-400">80%</td>
              <td className="py-2 text-stone-400">
                Completions capped at ~1,800 tokens
              </td>
            </tr>
            <tr>
              <td className="py-2 pr-4 text-red-400">
                Heavy (10 concurrent)
              </td>
              <td className="py-2 pr-4 font-mono">~300</td>
              <td className="py-2 pr-4 font-mono">varies</td>
              <td className="py-2 pr-4 text-red-400">~96%</td>
              <td className="py-2 text-stone-400">
                Provider timeouts at 90s under sustained load
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <ul className="mt-3 space-y-2">
        <Bullet>
          The bottleneck is always the provider's backend, not Pistachio or
          the Morpheus protocol. Pistachio processed 1,527 requests with zero
          internal errors during testing.
        </Bullet>
        <Bullet>
          Failures are provider timeouts (90s) or capacity rejections, not
          Pistachio bugs.
        </Bullet>
      </ul>
    </Section>
  );
}

export function KnownProvidersSection() {
  return (
    <Section title="Known Providers">
      <div className="space-y-4">
        <div className="border border-stone-700/60 px-4 py-3">
          <div className="flex items-center gap-2 mb-2">
            <code className="text-sm text-cyan-400">
              provider.mor.org:3333
            </code>
            <span className="text-[10px] px-1.5 py-0.5 bg-green-900/30 text-green-400 border border-green-800/30">
              ACTIVE
            </span>
          </div>
          <div className="text-xs text-stone-400 mb-2">
            IP: 3.149.92.95 (AWS) &middot; Address: 0xb399...e362 &middot; TCP
            latency: ~57ms
          </div>
          <p className="text-sm text-stone-300 mb-2">
            The most active Morpheus provider. Bids on 30+ models including
            Qwen, Kimi, GLM, DeepSeek, Hermes, Llama. All models served from
            the same endpoint — unknown whether they share GPU resources.
          </p>
          <ul className="space-y-1">
            <Limit>
              Completion tokens capped at ~1,800 regardless of request
            </Limit>
            <Limit>
              Single-provider concurrency limited — requests queue beyond 2-3
              simultaneous
            </Limit>
            <Warning>
              All models behind one endpoint — a provider outage affects all
              models
            </Warning>
          </ul>
        </div>

        <div className="border border-stone-700/60 px-4 py-3">
          <div className="flex items-center gap-2 mb-2">
            <code className="text-sm text-cyan-400">5.161.177.217:3333</code>
            <span className="text-[10px] px-1.5 py-0.5 bg-stone-700/50 text-stone-400 border border-stone-600/30">
              UNTESTED
            </span>
          </div>
          <div className="text-xs text-stone-400 mb-2">
            Address: 0x08c6...7778 &middot; Models: DeepSeek-V3.2, GLM-5,
            GLM-5.1, Kimi-K2.5
          </div>
          <p className="text-sm text-stone-300">
            Independent provider from provider.mor.org. Not yet tested for
            token limits or concurrency. Using this alongside provider.mor.org
            would give true multi-provider concurrency.
          </p>
        </div>

        <div className="border border-stone-700/60 px-4 py-3">
          <div className="flex items-center gap-2 mb-2">
            <code className="text-sm text-cyan-400">
              morpheus.lmn.lumerin.io:3333
            </code>
            <span className="text-[10px] px-1.5 py-0.5 bg-stone-700/50 text-stone-400 border border-stone-600/30">
              UNTESTED
            </span>
          </div>
          <div className="text-xs text-stone-400 mb-2">
            Address: 0x13fa...4c13 &middot; Models: hermes-4-14b
          </div>
          <p className="text-sm text-stone-300">
            Lumerin team's provider. Single model (Hermes 4 14B). Not yet
            tested.
          </p>
        </div>
      </div>
    </Section>
  );
}

export function ProtocolGapsSection() {
  return (
    <Section title="Protocol Gaps">
      <p className="text-sm text-stone-300 mb-3">
        Things the Morpheus protocol does not currently expose that consumers
        need for informed staking decisions.
      </p>
      <ul className="space-y-2">
        <Warning>
          <strong>No capacity advertisement.</strong> Providers don't declare
          how many concurrent sessions they can actually serve. The
          proxy-router has{" "}
          <code className="text-xs text-cyan-400">ConcurrentSlots</code>{" "}
          internally but this is not published on-chain or in the bid.
        </Warning>
        <Warning>
          <strong>No token limit declaration.</strong> Bids don't include the
          provider's actual configured{" "}
          <code className="text-xs text-cyan-400">max_tokens</code>. The
          model's theoretical context window (from the model card) is the only
          number available.
        </Warning>
        <Warning>
          <strong>No throughput metrics.</strong> There is no way for
          consumers to compare providers by speed, reliability, or capacity
          before staking MOR.
        </Warning>
        <Warning>
          <strong>No model name standard.</strong> Providers choose their own
          bid strings. The on-chain model ID is a keccak256 hash of that
          string. Different providers can hash different strings for the same
          underlying model, making cross-provider model matching unreliable.
        </Warning>
        <Bullet>
          Pistachio works around these gaps by tracking observed behavior per
          provider after the fact. A future version will expose per-provider
          health scores to the autostaker.
        </Bullet>
      </ul>
    </Section>
  );
}
