export function CompatBadge({
  provider,
  color,
}: {
  provider: string;
  color: string;
}) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-bold border ${color}`}
    >
      {provider}
    </span>
  );
}

export function EndpointRow({
  method,
  path,
  description,
}: {
  method: string;
  path: string;
  description: string;
}) {
  const methodColors: Record<string, string> = {
    GET: "text-green-400 bg-green-500/10",
    POST: "text-blue-400 bg-blue-500/10",
    DELETE: "text-red-400 bg-red-500/10",
    WS: "text-purple-400 bg-purple-500/10",
  };
  return (
    <div className="flex items-center gap-3 py-2.5 border-b border-stone-800/50 last:border-0">
      <span
        className={`px-2 py-0.5 rounded text-[10px] font-bold ${methodColors[method] || "text-stone-400"}`}
      >
        {method}
      </span>
      <code className="text-green-400 text-sm font-mono flex-shrink-0">
        {path}
      </code>
      <span className="text-stone-500 text-sm ml-auto text-right">
        {description}
      </span>
    </div>
  );
}
