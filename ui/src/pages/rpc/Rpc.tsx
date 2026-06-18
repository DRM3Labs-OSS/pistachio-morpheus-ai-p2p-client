/**
 * RPC configuration page.
 *
 * Base-chain RPC endpoint management. These are Base mainnet JSON-RPC
 * providers (llamarpc, publicnode, alchemy, infura, etc.), NOT Morpheus
 * RPCs. Morpheus runs on Base.
 */

import { Link } from "react-router-dom";
import { Card, CardContent, CardHeader } from "../../components/Card";
import { PageHeader } from "../../components/PageHeader";
import { RpcIcon } from "../../components/nav/icons";
import { RpcHealth } from "./RpcHealth";
import { RpcLog } from "./RpcLog";
import { useRpcConfig } from "./useRpcConfig";
import { RpcEndpointRow } from "./RpcEndpointRow";
import { RpcAddForm } from "./RpcAddForm";

// ── Component ──────────────────────────────────────────────────────

export function Rpc({ embedded }: { embedded?: boolean } = {}) {
  const {
    endpoints,
    source,
    envSource,
    loading,
    saving,
    error,
    notice,
    hidden,
    hiddenMessage,
    newUrl,
    setNewUrl,
    newLabel,
    setNewLabel,
    newCaps,
    newMaxRps,
    setNewMaxRps,
    testResults,
    testingAll,
    handleAdd,
    handleDelete,
    handleMove,
    handleResetToDefaults,
    handleTest,
    handleTestAll,
    toggleCap,
  } = useRpcConfig();

  return (
    <div className={embedded ? "space-y-4" : "space-y-6 p-6 max-w-5xl"}>
      {!embedded && <PageHeader icon={<RpcIcon />} title="RPC" />}

      <Card>
        <CardHeader
          title="Base-chain RPC endpoints"
          subtitle={
            <>
              These are Base mainnet JSON-RPC providers. Morpheus runs on Base.
              <br />
              Pistachio tries them in priority order and fails over on errors or
              rate limits.{" "}
              <Link
                to="/admin/api"
                className="text-green-400 hover:text-green-300 underline"
              >
                API docs
              </Link>
              {" · "}
              <a
                href="https://docs.base.org/base-chain/node-operators/node-providers"
                target="_blank"
                rel="noopener noreferrer"
                className="text-green-400 hover:text-green-300 underline"
              >
                Base node providers
              </a>
            </>
          }
        />
        <CardContent>
          {error && (
            <div className="mb-4 px-3 py-2 bg-red-900/30 border border-red-800 text-red-300 text-xs rounded">
              {error}
            </div>
          )}
          {notice && (
            <div className="mb-4 px-3 py-2 bg-green-900/30 border border-green-800 text-green-300 text-xs rounded">
              {notice}
            </div>
          )}

          {!loading && !endpoints.some((e) => e.url.includes("alchemy")) && (
            <div className="mb-4 px-3 py-2 bg-amber-900/20 border border-amber-700/40 rounded text-xs">
              <span className="text-amber-300 font-medium">Tip:</span>{" "}
              <span className="text-stone-300">
                Free public RPCs rate-limit under load. For reliable chain
                access, add a free{" "}
                <a
                  href="https://www.alchemy.com/"
                  target="_blank"
                  rel="noopener noreferrer"
                  className="text-green-400 hover:text-green-300 underline"
                >
                  Alchemy
                </a>{" "}
                key: set{" "}
                <code className="text-green-400 bg-stone-800 px-1 rounded">
                  MORPHEUS_ALCHEMY_KEY
                </code>{" "}
                in your environment and restart.
              </span>
            </div>
          )}

          {hidden && (
            <div className="mb-4 px-3 py-2 bg-amber-900/20 border border-amber-700/40 rounded text-amber-300 text-xs">
              {hiddenMessage ||
                "RPC endpoint URLs are hidden by the operator. API keys are redacted."}
            </div>
          )}
          <div className="mb-4 flex items-center justify-between">
            <div className="text-xs text-stone-500">
              Source: <span className="text-stone-300 font-mono">{source}</span>
              {source === "env" && envSource && (
                <>
                  {" "}
                  (<span className="text-stone-300 font-mono">{envSource}</span>
                  )
                </>
              )}
              {source === "default" &&
                " (no saved list. Edits below create one."}
            </div>
            {endpoints.length > 0 && (
              <button
                onClick={handleTestAll}
                disabled={testingAll}
                className="px-3 py-1.5 text-xs font-mono text-green-400 hover:text-green-300 border border-green-900 rounded disabled:opacity-40"
              >
                {testingAll
                  ? `Testing ${endpoints.length}...`
                  : `Test All (${endpoints.length})`}
              </button>
            )}
          </div>

          {loading ? (
            <div className="text-stone-500 text-xs">Loading...</div>
          ) : (
            <div className="space-y-2">
              {endpoints.map((ep, i) => (
                <RpcEndpointRow
                  key={ep.url}
                  ep={ep}
                  index={i}
                  count={endpoints.length}
                  source={source}
                  saving={saving}
                  result={testResults[ep.url]}
                  onMove={handleMove}
                  onTest={handleTest}
                  onDelete={handleDelete}
                />
              ))}
              {endpoints.length === 0 && (
                <div className="text-stone-500 text-xs">
                  No endpoints configured.
                </div>
              )}
            </div>
          )}

          <RpcAddForm
            newUrl={newUrl}
            setNewUrl={setNewUrl}
            newLabel={newLabel}
            setNewLabel={setNewLabel}
            newCaps={newCaps}
            newMaxRps={newMaxRps}
            setNewMaxRps={setNewMaxRps}
            saving={saving}
            source={source}
            toggleCap={toggleCap}
            onAdd={handleAdd}
            onResetToDefaults={handleResetToDefaults}
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader title="Environment overrides" />
        <CardContent>
          <div className="text-xs text-stone-400 space-y-2 leading-relaxed">
            <p>
              <code className="text-stone-200 font-mono">BASE_RPC_URLS</code>:
              comma-separated list, priority-ordered. Takes effect when the
              settings store is empty.
            </p>
          </div>
        </CardContent>
      </Card>

      <RpcHealth />
      <RpcLog />
    </div>
  );
}

export default Rpc;
