import { PageHeader } from "../../components/PageHeader";
import { DocsIcon } from "../../components/nav/icons";
import { TcpProtocolSpec } from "./TcpProtocolSpec";
import { TcpPistachioConfig } from "./TcpPistachioConfig";

export function TcpProtocol() {
  return (
    <div className="space-y-4 max-w-4xl">
      <PageHeader icon={<DocsIcon />} title="MOR-RPC TCP Protocol" />
      <p className="text-xs text-stone-400">
        Wire protocol reference. Every field, every error code, every
        connection. From proxy-router source and live Morpheus mainnet testing.
      </p>

      <TcpProtocolSpec />

      <p className="text-[10px] text-stone-600 text-center pt-6 pb-2">
        Source: proxy-router (Go) + live Morpheus mainnet. DRM3 Labs, 2026.
      </p>

      <TcpPistachioConfig />
    </div>
  );
}
