import { Link } from "react-router-dom";
import type { WalletInfo } from "../../types";
import type { MorBuckets } from "../../lib/morBuckets";
import { formatMor } from "../../lib/morBuckets";
import { truncBal } from "./helpers";

interface Props {
  wallet: WalletInfo;
  walletBreakdownTitle: string;
  morBuckets: MorBuckets;
}

const bucketLine = (
  label: string,
  value: number,
  ready: boolean,
  color: string,
) => (
  <div className="min-w-0 text-center">
    <div
      className={`font-mono text-[11px] font-bold leading-tight ${ready && value > 0 ? color : "text-stone-600"}`}
    >
      {ready ? formatMor(value) : "--"}
    </div>
    <div className="text-[8px] uppercase tracking-wider text-stone-500 leading-tight">
      {label}
    </div>
  </div>
);

export function WalletCard({
  wallet,
  walletBreakdownTitle,
  morBuckets,
}: Props) {
  return (
    <Link
      to="/admin/wallet"
      className="block rounded-lg px-3 py-2.5 bg-stone-900/60 border border-stone-700/40 hover:border-green-800/50 transition-colors"
      title={walletBreakdownTitle}
    >
      <div className="flex items-center gap-2 mb-2">
        <svg
          className="w-4 h-4 text-green-500"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth={1.5}
            d="M21 12a2.25 2.25 0 00-2.25-2.25H15a3 3 0 11-6 0H5.25A2.25 2.25 0 003 12m18 0v6a2.25 2.25 0 01-2.25 2.25H5.25A2.25 2.25 0 013 18v-6m18 0V9M3 12V9m18 0a2.25 2.25 0 00-2.25-2.25H5.25A2.25 2.25 0 013 9m18 0V6a2.25 2.25 0 00-2.25-2.25H5.25A2.25 2.25 0 013 6v3"
          />
        </svg>
        <span className="text-xs font-semibold text-stone-200">Wallet</span>
        <span className="text-stone-600 text-[10px] ml-auto">&#8599;</span>
      </div>
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-1.5">
          <span className="text-green-400 font-mono text-xs font-bold">
            {truncBal(wallet.balance)}
          </span>
          <span className="text-stone-500 text-[10px]">MOR</span>
        </div>
        <div className="flex items-center gap-1.5">
          <span className="text-blue-400 font-mono text-xs font-bold">
            {(() => {
              const n = parseFloat(wallet.eth || "0");
              return isNaN(n) ? "--" : n.toFixed(4);
            })()}
          </span>
          <span className="text-stone-500 text-[10px]">ETH</span>
        </div>
      </div>
      <div className="grid grid-cols-4 gap-1.5 mt-2 pt-1.5 border-t border-stone-700/30">
        {bucketLine(
          "Staked",
          morBuckets.staked,
          morBuckets.ready.staked,
          "text-amber-400",
        )}
        {bucketLine(
          "Reclaim",
          morBuckets.reclaimable,
          morBuckets.ready.reclaimable,
          "text-blue-400",
        )}
        {bucketLine(
          "Locked",
          morBuckets.locked,
          morBuckets.ready.locked,
          "text-purple-400",
        )}
        {bucketLine(
          "Total",
          morBuckets.total,
          morBuckets.ready.total,
          "text-white",
        )}
      </div>
    </Link>
  );
}
