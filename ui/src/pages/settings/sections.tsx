import { useState } from "react";
import { CardContent } from "../../components/Card";
import { ApiKeysIcon } from "../../components/nav/icons";
import { Rpc } from "../rpc";
import { ApiKeys } from "../api-keys";
import {
  ICON_COLORS,
  SectionCard,
  CollapsibleHeader,
  rpcIcon,
} from "./settings-ui";

export { LocalDatabase, Maintenance } from "./data-sections";

export function RpcSection() {
  const [open, setOpen] = useState(false);
  return (
    <SectionCard>
      <CollapsibleHeader
        title="RPC Endpoints"
        subtitle="Base L2 RPC configuration and failover"
        icon={rpcIcon}
        iconColor={ICON_COLORS.rpc}
        open={open}
        onToggle={() => setOpen(!open)}
      />
      {open && (
        <CardContent>
          <Rpc embedded />
        </CardContent>
      )}
    </SectionCard>
  );
}

export function ApiKeysSection() {
  const [open, setOpen] = useState(false);
  return (
    <SectionCard>
      <CollapsibleHeader
        title="API Keys"
        subtitle="Gateway bearer tokens for authenticated access"
        icon={<ApiKeysIcon />}
        iconColor={ICON_COLORS.apikeys}
        open={open}
        onToggle={() => setOpen(!open)}
      />
      {open && (
        <CardContent className="p-0">
          <ApiKeys embedded />
        </CardContent>
      )}
    </SectionCard>
  );
}
