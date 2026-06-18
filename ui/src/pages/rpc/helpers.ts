import type { RpcCapability } from "./types";

// Common capability checkboxes for the add-endpoint form. Kept short on
// purpose — operators who need method-level granularity can drop down to
// config files.
export const COMMON_CAPABILITIES: { id: RpcCapability; label: string }[] = [
  { id: "eth_call", label: "eth_call" },
  { id: "eth_get_logs", label: "eth_getLogs" },
  { id: "eth_block_number", label: "eth_blockNumber" },
  { id: "eth_chain_id", label: "eth_chainId" },
  { id: "eth_get_balance", label: "eth_getBalance" },
  { id: "eth_get_transaction_receipt", label: "eth_getTransactionReceipt" },
  { id: "eth_send_raw_transaction", label: "eth_sendRawTransaction" },
];

export function capabilityEquals(a: RpcCapability, b: RpcCapability): boolean {
  if (typeof a === "string" && typeof b === "string") return a === b;
  if (typeof a === "object" && typeof b === "object")
    return a.other === b.other;
  return false;
}

export const PAGE_SIZES = [25, 50, 100, 200];
