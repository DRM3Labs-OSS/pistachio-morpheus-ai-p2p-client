import { SettingsIcon } from "../../components/nav/icons";
import { QuickConnectCard } from "../../components/QuickConnectCard";
import { Blacklist } from "./Blacklist";
import { useDataStore } from "../../stores/dataStore";
import {
  LocalDatabase,
  Maintenance,
  RpcSection,
  ApiKeysSection,
} from "./sections";

export function Settings() {
  const sdkStatusData = useDataStore((s) => s.sdkStatus);
  const isGateway = sdkStatusData?.isGateway;

  return (
    <div className="space-y-4 max-w-5xl mx-auto">
      <div>
        <h1 className="text-2xl font-bold text-white flex items-center gap-3">
          <span className="text-stone-400">
            <SettingsIcon />
          </span>
          Settings
        </h1>
        <p className="text-sm text-stone-400 mt-1">
          RPC endpoints, model blacklist, database management, and maintenance.
        </p>
      </div>
      <QuickConnectCard />
      <RpcSection />
      <Blacklist />
      {isGateway && <ApiKeysSection />}
      <LocalDatabase />
      <Maintenance />
    </div>
  );
}
