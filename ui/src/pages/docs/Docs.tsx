import { Card, CardContent } from "../../components/Card";
import { Mermaid } from "../../components/Mermaid";
import {
  type Section,
  sections,
  groupMeta,
  groupOrder,
} from "./docsSections";

function SectionCard({ section, idx }: { section: Section; idx: number }) {
  return (
    <Card>
      <CardContent>
        <h2 className="text-base font-medium text-stone-100 mb-1">
          {section.title}
        </h2>
        <p className="text-sm text-stone-200 mb-3">{section.description}</p>
        <div className="bg-stone-900 rounded-lg border border-stone-700 p-2">
          <Mermaid chart={section.chart} id={`diagram-${idx}`} />
        </div>
        {section.details && (
          <ul className="mt-3 space-y-1.5">
            {section.details.map((d, j) => (
              <li
                key={j}
                className="text-sm text-stone-200 flex items-start gap-2"
              >
                <span className="text-green-500 mt-0.5 shrink-0">*</span>
                {d}
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}

export function Docs() {
  return (
    <div className="space-y-8 max-w-5xl mx-auto">
      <div>
        <h1 className="text-xl font-semibold text-stone-50">
          Pistachio + Morpheus
        </h1>
        <p className="text-sm text-stone-200 mt-1">
          How Pistachio connects to the Morpheus network. From bid discovery to
          AI inference, direct to contracts on Base.
        </p>
      </div>

      {groupOrder.map((group) => {
        const meta = groupMeta[group];
        const items = sections.filter((s) => s.group === group);
        if (items.length === 0) return null;
        return (
          <div key={group} className="space-y-4">
            <div className="border-b border-stone-700 pb-2">
              <h2 className="text-lg font-semibold text-green-400">
                {meta.label}
              </h2>
              <p className="text-sm text-stone-300 mt-0.5">
                {meta.description}
              </p>
            </div>
            {items.map((section) => {
              const globalIdx = sections.indexOf(section);
              return (
                <SectionCard
                  key={globalIdx}
                  section={section}
                  idx={globalIdx}
                />
              );
            })}
          </div>
        );
      })}

      <div className="border border-cyan-800/40 bg-cyan-900/10 px-4 py-3 mt-4">
        <a
          href="/admin/tcp-protocol"
          className="text-cyan-400 hover:text-cyan-300 text-sm font-medium"
        >
          TCP Protocol Reference →
        </a>
        <p className="text-xs text-stone-500 mt-1">
          Wire-level detail: all 9 RPC methods, field ordering, error constants,
          ECIES construction, provider capacity model.
        </p>
      </div>

      <div className="text-sm text-stone-300 text-center pb-8 mt-4">
        Pistachio. Direct to providers, peer-to-peer.
      </div>
    </div>
  );
}
