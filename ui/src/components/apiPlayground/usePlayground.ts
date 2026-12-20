/** State + side effects + request handlers for the API Playground. */
import { useState, useEffect, useCallback } from "react";
import { ENDPOINTS, CATEGORY_NAMES, type Endpoint } from "./endpoints";
import { csrfHeaders } from "../../api/client/csrf";
import type { PlaygroundMetadata } from "./MetadataPanel";

interface Args {
  apiKey: string;
  isGateway: boolean;
  apiFormat: "openai" | "anthropic";
  categories?: string[];
  modelProp?: string;
}

export function usePlayground({
  apiKey,
  isGateway,
  apiFormat,
  categories,
  modelProp,
}: Args) {
  const filteredEndpoints = categories
    ? ENDPOINTS.filter((g) => categories.includes(g.group))
    : ENDPOINTS;
  const filteredCategoryNames = filteredEndpoints.map((g) => g.group);
  const [activeCategory, setActiveCategory] = useState(
    filteredCategoryNames[0] || CATEGORY_NAMES[0],
  );
  const [selected, setSelected] = useState<Endpoint>(
    filteredEndpoints[0]?.items[0] || ENDPOINTS[0].items[0],
  );
  const [requestBody, setRequestBody] = useState("");
  const [responseBody, setResponseBody] = useState("");
  const [walletOverride, setWalletOverride] = useState("");
  const [responseHeaders, setResponseHeaders] = useState("");
  const [responseStatus, setResponseStatus] = useState("");
  const [responseTime, setResponseTime] = useState("");
  const [responseSize, setResponseSize] = useState("");
  const [metadata, setMetadata] = useState<PlaygroundMetadata | null>(null);
  const [running, setRunning] = useState(false);
  // Default model pulled from the user's own staked sessions so the hardcoded
  // 'kimi-k2.5:web' in example bodies doesn't fail with "no session" when the
  // user has staked a different model.
  const [defaultModel, setDefaultModel] = useState<string>(
    modelProp || "kimi-k2.5:web",
  );

  // Sync model from parent prop
  useEffect(() => {
    if (modelProp) setDefaultModel(modelProp);
  }, [modelProp]);

  // Reset category when categories prop changes (tab switch)
  useEffect(() => {
    if (filteredCategoryNames.length > 0) {
      setActiveCategory(filteredCategoryNames[0]);
      const first = filteredEndpoints[0]?.items[0];
      if (first) setSelected(first);
    }
  }, [categories?.join(",")]);

  // Fetch wallet address and a staked model to use as the default in examples.
  useEffect(() => {
    fetch("/admin/api/wallet")
      .then((r) => r.json())
      .then((d) => {
        if (d.address && !walletOverride) setWalletOverride(d.address);
      })
      .catch(() => {});
    fetch("/admin/api/sessions")
      .then((r) => r.json())
      .then((d) => {
        const sessions = d.sessions || [];
        // Prefer available, fall back to any staked model
        const working =
          sessions.find((s: any) => s.status === "available" && s.model) ||
          sessions.find((s: any) => s.model);
        if (working?.model) setDefaultModel(working.model);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    let body = selected.body
      ? selected.body.replace(/"kimi-k2\.5:web"/g, `"${defaultModel}"`)
      : "";
    // When Anthropic format is selected, transform OpenAI body to Anthropic format
    if (
      apiFormat === "anthropic" &&
      body &&
      selected.path.includes("/chat/completions")
    ) {
      try {
        const parsed = JSON.parse(body);
        const messages = parsed.messages || [];
        const systemMsg = messages.find((m: any) => m.role === "system");
        const userMsgs = messages.filter((m: any) => m.role !== "system");
        const anthropicBody: any = {
          model: parsed.model,
          max_tokens: parsed.max_tokens || 5000,
          messages: userMsgs,
        };
        if (systemMsg) anthropicBody.system = systemMsg.content;
        body = JSON.stringify(anthropicBody, null, 2);
      } catch {}
    }
    setRequestBody(body);
    setResponseBody("");
    setResponseHeaders("");
    setResponseStatus("");
    setResponseTime("");
    setResponseSize("");
    setMetadata(null);
  }, [selected, defaultModel, apiFormat]);

  const baseUrl = window.location.origin;

  // Compute effective path based on API format toggle
  const effectivePath =
    apiFormat === "anthropic" && selected.path.includes("/chat/completions")
      ? selected.path.replace("/v1/chat/completions", "/v1/messages")
      : selected.path;
  const isAnthropicEndpoint = effectivePath.includes("/messages");

  const buildCurl = useCallback(
    (curlFormat: "raw" | "jq" | "python") => {
      const url = `${baseUrl}${effectivePath}`;
      let cmd = `curl -s "${url}"`;
      if (selected.auth && apiKey && isGateway)
        cmd += ` \\\n  -H "Authorization: Bearer ${apiKey}"`;
      if (selected.method === "POST") {
        cmd += ` \\\n  -H "Content-Type: application/json"`;
        if (isAnthropicEndpoint)
          cmd += ` \\\n  -H "anthropic-version: 2023-06-01"`;
        if (requestBody) cmd += ` \\\n  -d '${requestBody}'`;
      }
      if (curlFormat === "jq") cmd += ` | jq .`;
      else if (curlFormat === "python") cmd += ` | python3 -m json.tool`;
      return cmd;
    },
    [selected, apiKey, requestBody, baseUrl, isGateway, isAnthropicEndpoint],
  );

  const run = async () => {
    setRunning(true);
    setResponseBody("");
    setResponseHeaders("");
    const start = performance.now();
    try {
      const headers: Record<string, string> = { Accept: "application/json" };
      if (selected.auth && apiKey && isGateway)
        headers["Authorization"] = `Bearer ${apiKey}`;
      if (selected.method === "POST") {
        headers["Content-Type"] = "application/json";
        if (isAnthropicEndpoint) headers["anthropic-version"] = "2023-06-01";
      }

      const resolvedPath = effectivePath
        .replace(":wallet", walletOverride || "0x0")
        .replace("{wallet}", walletOverride || "0x0");
      // An admin write needs the server's CSRF token, as the dashboard sends.
      Object.assign(headers, await csrfHeaders(resolvedPath, selected.method));
      const resp = await fetch(`${baseUrl}${resolvedPath}`, {
        method: selected.method,
        headers,
        body: selected.method === "POST" ? requestBody : undefined,
      });

      const elapsed = Math.round(performance.now() - start);
      const text = await resp.text();
      const size = new Blob([text]).size;

      setResponseStatus(`${resp.status} ${resp.statusText}`);
      setResponseTime(`${elapsed}ms`);
      setResponseSize(size > 1024 ? `${(size / 1024).toFixed(1)}KB` : `${size}B`);

      // Response headers
      const hdrs: string[] = [];
      resp.headers.forEach((v, k) => hdrs.push(`${k}: ${v}`));
      setResponseHeaders(hdrs.join("\n"));

      // Pretty-print JSON and extract metadata
      try {
        const parsed = JSON.parse(text);
        // Extract metadata fields for the metadata panel
        const meta: PlaygroundMetadata = {};
        if (parsed._pistachio || parsed.morpheus_meta)
          meta.pistachio = parsed._pistachio || parsed.morpheus_meta;
        if (parsed._provenance) meta.provenance = parsed._provenance;
        if (parsed._provenance_aggregate)
          meta.provenance_aggregate = parsed._provenance_aggregate;
        if (meta.pistachio || meta.provenance || meta.provenance_aggregate)
          setMetadata(meta);
        else setMetadata(null);
        setResponseBody(JSON.stringify(parsed, null, 2));
      } catch {
        setResponseBody(text);
        setMetadata(null);
      }
    } catch (e: any) {
      setResponseStatus("ERROR");
      setResponseBody(e.message || "Request failed");
    }
    setRunning(false);
  };

  const isOk = responseStatus.startsWith("2");
  const isErr = responseStatus && !isOk;

  return {
    filteredEndpoints,
    filteredCategoryNames,
    activeCategory,
    setActiveCategory,
    selected,
    setSelected,
    requestBody,
    setRequestBody,
    responseBody,
    walletOverride,
    setWalletOverride,
    responseHeaders,
    responseStatus,
    responseTime,
    responseSize,
    metadata,
    running,
    baseUrl,
    effectivePath,
    buildCurl,
    run,
    isOk,
    isErr,
  };
}
