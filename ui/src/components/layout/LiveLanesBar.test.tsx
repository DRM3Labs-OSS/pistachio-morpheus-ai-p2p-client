import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it } from "vitest";
import type { WalletInfo } from "../../types";
import { LiveLanesBarView } from "./LiveLanesBar";

const BASE_WALLET: WalletInfo = {
  address: "0x1111111111111111111111111111111111111111",
  balance: "0.5008",
  eth: "0.001617",
  stakesOnHold: "0.0000",
  stakesAvailable: "0.0000",
};

describe("LiveLanesBarView", () => {
  it("renders open, active, model chips, and expanded live monitor table", () => {
    const futureExpiry = Math.floor(Date.now() / 1000) + 4200;
    const html = renderToStaticMarkup(
      <MemoryRouter>
        <LiveLanesBarView
          sessions={[
            {
              id: "sess-1",
              model: "deepseek-v4-flash",
              modelId: "0xc2c4",
              status: "active",
              lanes: 3,
              lanesUsable: 2,
              lanesInUse: 1,
              expiresAt: futureExpiry,
              stakeAmount: "9.0000 MOR",
              provider: "0x666e...4666",
              providerEndpoint: "bartly.eth64.de:56432",
            },
          ]}
          wallet={BASE_WALLET}
          expiredSessions={[]}
          expiredReclaimableMor="0"
          sessionsHydrated={true}
          expiredHydrated={true}
          chainAccounting={null}
          plan={{
            state: "running",
            planName: "Fly Live",
            targetTotal: 2,
            actualTotal: 2,
            waitingForMor: false,
            nextTickAt: Date.now() + 30_000,
          }}
          defaultExpanded={true}
        />
      </MemoryRouter>,
    );

    expect(html).toContain('data-testid="live-lanes-bar"');
    expect(html).toContain(">2</span>");
    expect(html).toContain(">Open</span>");
    expect(html).toContain(">1</span>");
    expect(html).toContain(">Active</span>");
    expect(html).toContain("deepseek-v4-flash");
    expect(html).toContain("bartly.eth64.de:56432");
    expect(html).toContain("2/2");
    expect(html).toContain("Live Lane &amp; Session Monitor");
    expect(html).toContain("2 ready");
    expect(html).toContain("1 busy");
  });

  it("renders 0 open lanes, reclaim badge, closed 24h hold MOR, and Auto-Staker WAIT state", () => {
    const html = renderToStaticMarkup(
      <MemoryRouter>
        <LiveLanesBarView
          sessions={[]}
          wallet={BASE_WALLET}
          expiredSessions={[
            {
              sessionId: "0xexp1",
              modelId: "0xc2c4",
              modelName: "deepseek-v4-flash",
              stakeMor: "3.0000",
              expiredHoursAgo: 0,
            },
          ]}
          expiredReclaimableMor="3.0000"
          sessionsHydrated={true}
          expiredHydrated={true}
          chainAccounting={{
            wallet_mor: "0.5008",
            staked_mor: "0.0000",
            reclaimable_mor: "3.0000",
            locked_mor: "11.9992",
            total_mor: "15.5000",
            active_count: 0,
            expired_count: 1,
            closed_count: 4,
            as_of_block: 72551263,
            partial: false,
          }}
          plan={{
            state: "running",
            planName: "Fly Live",
            targetTotal: 2,
            actualTotal: 0,
            waitingForMor: true,
            nextTickAt: Date.now() + 30_000,
          }}
          defaultExpanded={true}
        />
      </MemoryRouter>,
    );

    expect(html).toContain(">0</span>");
    expect(html).toContain("Reclaim");
    expect(html).toContain("Closed Hold");
    expect(html).toContain("11.9992 MOR");
    expect(html).toContain("0/2 WAIT");
    expect(html).toContain("No active lanes open right now");
  });

  it("highlights unlocked MOR ready to withdraw from hold", () => {
    const html = renderToStaticMarkup(
      <MemoryRouter>
        <LiveLanesBarView
          sessions={[]}
          wallet={{ ...BASE_WALLET, stakesAvailable: "6.0000" }}
          expiredSessions={[]}
          expiredReclaimableMor="0"
          sessionsHydrated={true}
          expiredHydrated={true}
          chainAccounting={null}
          plan={{
            state: "stopped",
            planName: null,
            targetTotal: 0,
            actualTotal: 0,
            waitingForMor: false,
            nextTickAt: null,
          }}
        />
      </MemoryRouter>,
    );

    expect(html).toContain("Unlocked");
    expect(html).toContain("6.0000 MOR");
    expect(html).toContain(">OFF</span>");
  });
});
