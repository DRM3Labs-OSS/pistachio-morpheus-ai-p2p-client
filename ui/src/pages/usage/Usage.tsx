import { useEffect, useState } from "react";
import { PageHeader } from "../../components/PageHeader";
import { ApiKeysIcon } from "../../components/nav/icons";
import type { UsageData } from "./types";
import { SummaryCards } from "./SummaryCards";
import { ByKeyTable, BySourceTable, ByModelTable } from "./UsageTables";

export function Usage() {
  const [data, setData] = useState<UsageData | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    fetch("/admin/api/usage")
      .then((r) => r.json())
      .then((d) => {
        setData(d);
        setLoading(false);
      })
      .catch((e) => {
        setError(e.message);
        setLoading(false);
      });
  }, []);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <div className="text-stone-400 font-medium">Loading usage data...</div>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="border border-red-500/30 bg-red-950/20 p-4">
        <div className="text-red-400 text-sm">
          {error ||
            "No usage data available. Usage is tracked in gateway mode only."}
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6 max-w-full overflow-hidden">
      <PageHeader icon={<ApiKeysIcon />} title="Usage" />
      <SummaryCards data={data} />
      <ByKeyTable data={data} />
      <BySourceTable data={data} />
      <ByModelTable data={data} />
    </div>
  );
}
