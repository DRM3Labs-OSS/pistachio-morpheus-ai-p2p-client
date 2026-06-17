import type { SdkStatus } from "./useSdkHealth";

interface Props {
  sdkStatus: SdkStatus;
  autoReclaimEnabled: boolean;
}

export function ChainStatus({ sdkStatus, autoReclaimEnabled }: Props) {
  return (
    <div
      className={`rounded-lg px-3 py-1.5 ${
        sdkStatus === "offline"
          ? "bg-red-950/50 border border-red-500/20"
          : sdkStatus === "degraded"
            ? "bg-yellow-950/50 border border-yellow-500/20"
            : "bg-green-950/50 border border-green-500/20"
      }`}
    >
      <div className="flex items-center gap-2">
        <span
          className={`w-1.5 h-1.5 rounded-full ${
            sdkStatus === "offline"
              ? "bg-red-500"
              : sdkStatus === "degraded"
                ? "bg-yellow-500 animate-pulse"
                : sdkStatus === "checking"
                  ? "bg-stone-500 animate-pulse"
                  : "bg-green-500"
          }`}
        />
        <span
          className={`text-[10px] font-medium ${
            sdkStatus === "offline"
              ? "text-red-400"
              : sdkStatus === "degraded"
                ? "text-yellow-400"
                : sdkStatus === "checking"
                  ? "text-stone-400"
                  : "text-green-400"
          }`}
        >
          {sdkStatus === "offline"
            ? "Server Offline"
            : sdkStatus === "degraded"
              ? "Server Busy"
              : sdkStatus === "checking"
                ? "Connecting..."
                : "Online"}
        </span>
        <span
          className={`text-[10px] ml-auto ${autoReclaimEnabled ? "text-green-400/60" : "text-stone-600"}`}
        >
          {autoReclaimEnabled ? "Auto-reclaim" : ""}
        </span>
      </div>
    </div>
  );
}
