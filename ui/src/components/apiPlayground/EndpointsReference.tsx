/** Static endpoint reference views for the API Playground. */
import { ENDPOINTS, type Endpoint } from "./endpoints";

/** Compact full-reference list (the standalone `showEndpointsOnly` mode). */
export function EndpointsOnly() {
  return (
    <div className="border border-stone-700/50 bg-stone-900/50">
      <div className="px-4 py-3 border-b border-stone-700/50">
        <span className="text-sm font-semibold text-white">All Endpoints</span>
        <span className="text-stone-400 text-xs ml-2">
          Complete API reference
        </span>
      </div>
      {ENDPOINTS.map((group) => (
        <div key={group.group}>
          <div className="px-4 py-2 text-[10px] uppercase tracking-widest text-stone-400 font-semibold bg-stone-800/50 border-b border-stone-800">
            {group.group}
          </div>
          {group.items.map((ep, i) => (
            <div
              key={ep.path + ep.label + i}
              className="flex items-center gap-3 px-4 py-2.5 border-b border-stone-800/50 hover:bg-stone-800/30 transition-colors"
            >
              <span
                className={`text-[10px] font-bold px-1.5 py-0.5 w-12 text-center flex-shrink-0 ${
                  ep.method === "GET"
                    ? "text-blue-400 bg-blue-500/10"
                    : "text-pink-400 bg-pink-500/10"
                }`}
              >
                {ep.method}
              </span>
              <code className="text-green-400 text-xs font-mono flex-1 truncate">
                {ep.path}
              </code>
              <span className="text-stone-400 text-xs truncate max-w-[250px]">
                {ep.description}
              </span>
              {ep.auth && (
                <span className="text-[9px] text-amber-400 font-bold uppercase">
                  Auth
                </span>
              )}
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

/** The "All Endpoints" tab inside the playground, with a TRY action per row. */
export function EndpointsTab({ onTry }: { onTry: (ep: Endpoint) => void }) {
  return (
    <div className="border border-stone-700/50 bg-stone-900/50">
      <div className="divide-y divide-stone-700/30">
        {ENDPOINTS.map((group) => (
          <div key={group.group} className="px-4 py-3">
            <div className="text-[10px] uppercase tracking-widest text-stone-400 font-semibold mb-2">
              {group.group}
            </div>
            <div className="space-y-2">
              {group.items.map((ep) => (
                <div
                  key={ep.path + ep.method + ep.label}
                  className="flex items-center gap-3"
                >
                  <span
                    className={`text-[10px] font-bold px-1.5 py-0.5 w-10 text-center ${
                      ep.method === "GET"
                        ? "text-blue-400 bg-blue-500/10"
                        : "text-pink-400 bg-pink-500/10"
                    }`}
                  >
                    {ep.method}
                  </span>
                  <code className="text-green-400 text-xs font-mono flex-1">
                    {ep.path}
                  </code>
                  <span className="text-stone-400 text-xs truncate max-w-[250px]">
                    {ep.description}
                  </span>
                  {ep.auth && (
                    <span className="text-[9px] text-amber-500 font-semibold">
                      AUTH
                    </span>
                  )}
                  <button
                    onClick={() => onTry(ep)}
                    className="text-[10px] text-green-500 hover:text-green-300 font-bold px-2 py-0.5 border border-green-500/30 hover:bg-green-500/10"
                  >
                    TRY
                  </button>
                </div>
              ))}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
