/**
 * Interactive API Playground — test Pistachio endpoints live in the browser.
 * Layout: sidebar endpoints, request/response panels, and copyable cURL snippets.
 *
 * Sub-pieces live in ./apiPlayground:
 * - endpoints           : endpoint catalog + categories
 * - usePlayground       : state, side effects, request handlers
 * - highlight           : JSON syntax highlighter
 * - EndpointsReference  : static reference views (EndpointsOnly, EndpointsTab)
 * - Sidebar             : category tabs + endpoint list
 * - PlaygroundPanel     : request/response panel
 * - MetadataPanel       : provider/provenance metadata
 * - CurlPanel           : cURL tab
 */
import { useState, useMemo } from "react";
import { highlight } from "../pages/api-docs/CodeBlock";
import { EndpointsOnly, EndpointsTab } from "./apiPlayground/EndpointsReference";
import { CurlPanel, type CurlFormat } from "./apiPlayground/CurlPanel";
import { Sidebar } from "./apiPlayground/Sidebar";
import { PlaygroundPanel } from "./apiPlayground/PlaygroundPanel";
import { usePlayground } from "./apiPlayground/usePlayground";

interface Props {
  apiKey: string;
  isGateway?: boolean;
  apiFormat?: "openai" | "anthropic";
  categories?: string[];
  model?: string;
  showEndpointsOnly?: boolean;
}

export function ApiPlayground({
  apiKey,
  isGateway = false,
  apiFormat = "openai",
  categories,
  model: modelProp,
  showEndpointsOnly = false,
}: Props) {
  const pg = usePlayground({ apiKey, isGateway, apiFormat, categories, modelProp });
  const [topTab, setTopTab] = useState<"explore" | "endpoints">("explore");
  const [tab, setTab] = useState<"playground" | "curl">("playground");
  const [curlFormat, setCurlFormat] = useState<CurlFormat>("jq");

  const curlCommand = pg.buildCurl(curlFormat);
  const curlHighlighted = useMemo(
    () => highlight(curlCommand, "bash"),
    [curlCommand],
  );

  if (showEndpointsOnly) {
    return <EndpointsOnly />;
  }

  return (
    <div>
      {/* Top-level tabs: Explore (playground+curl) | Endpoints (reference) */}
      <div className="flex gap-1 mb-4">
        <button
          onClick={() => setTopTab("explore")}
          className={`px-5 py-2 text-xs font-bold uppercase tracking-wider transition-colors ${
            topTab === "explore"
              ? "bg-green-500/10 text-green-400 border border-green-500/30"
              : "text-stone-400 hover:text-stone-300 border border-stone-700/30"
          }`}
        >
          Playground
        </button>
        <button
          onClick={() => setTopTab("endpoints")}
          className={`px-5 py-2 text-xs font-bold uppercase tracking-wider transition-colors ${
            topTab === "endpoints"
              ? "bg-blue-500/10 text-blue-400 border border-blue-500/30"
              : "text-stone-400 hover:text-stone-300 border border-stone-700/30"
          }`}
        >
          All Endpoints
        </button>
      </div>

      {topTab === "endpoints" ? (
        <EndpointsTab
          onTry={(ep) => {
            pg.setSelected(ep);
            setTab("playground");
            setTopTab("explore");
          }}
        />
      ) : (
        <div className="flex gap-4 min-h-[600px]">
          <Sidebar
            filteredEndpoints={pg.filteredEndpoints}
            filteredCategoryNames={pg.filteredCategoryNames}
            activeCategory={pg.activeCategory}
            selected={pg.selected}
            onSelectCategory={(cat) => {
              pg.setActiveCategory(cat);
              const group = pg.filteredEndpoints.find((g) => g.group === cat);
              if (group) pg.setSelected(group.items[0]);
            }}
            onSelect={pg.setSelected}
          />

          {/* Main panel */}
          <div className="flex-1 min-w-0">
            {/* Description */}
            <div className="text-xs text-stone-400 border border-stone-700/50 bg-stone-800/30 px-3 py-2 mb-3">
              {pg.selected.description}
              {pg.selected.auth && isGateway && (
                <span className="ml-2 text-[10px] text-amber-500 font-semibold">
                  REQUIRES API KEY
                </span>
              )}
            </div>

            {/* Sub-tabs: Playground | cURL */}
            <div className="flex gap-1 mb-3">
              <button
                onClick={() => setTab("playground")}
                className={`px-4 py-1.5 text-xs font-bold uppercase tracking-wider transition-colors ${
                  tab === "playground"
                    ? "bg-green-500/10 text-green-400 border border-green-500/30"
                    : "text-stone-400 hover:text-stone-300 border border-stone-700/30"
                }`}
              >
                Playground
              </button>
              <button
                onClick={() => setTab("curl")}
                className={`px-4 py-1.5 text-xs font-bold uppercase tracking-wider transition-colors ${
                  tab === "curl"
                    ? "bg-amber-500/10 text-amber-400 border border-amber-500/30"
                    : "text-stone-400 hover:text-stone-300 border border-stone-700/30"
                }`}
              >
                cURL
              </button>
            </div>

            {tab === "playground" ? (
              <PlaygroundPanel
                selected={pg.selected}
                baseUrl={pg.baseUrl}
                effectivePath={pg.effectivePath}
                apiKey={apiKey}
                isGateway={isGateway}
                walletOverride={pg.walletOverride}
                setWalletOverride={pg.setWalletOverride}
                requestBody={pg.requestBody}
                setRequestBody={pg.setRequestBody}
                running={pg.running}
                run={pg.run}
                responseStatus={pg.responseStatus}
                responseTime={pg.responseTime}
                responseSize={pg.responseSize}
                responseHeaders={pg.responseHeaders}
                responseBody={pg.responseBody}
                metadata={pg.metadata}
                isOk={pg.isOk}
                isErr={pg.isErr}
              />
            ) : (
              <CurlPanel
                method={pg.selected.method}
                effectivePath={pg.effectivePath}
                curlHighlighted={curlHighlighted}
                curlCommand={curlCommand}
                curlFormat={curlFormat}
                setCurlFormat={setCurlFormat}
              />
            )}
          </div>
        </div>
      )}
    </div>
  );
}
