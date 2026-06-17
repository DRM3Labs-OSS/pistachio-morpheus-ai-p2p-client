import { useEffect } from "react";
import { Route, Routes, Navigate, useLocation } from "react-router-dom";
import { Layout } from "./components/Layout";
import { Dashboard } from "./pages/dashboard";
import { Chat } from "./pages/chat";
import { Models } from "./pages/models";
import { Sessions } from "./pages/sessions";
import { Wallet } from "./pages/wallet";
import { Logs } from "./pages/logs";
import { Marketplace } from "./pages/marketplace";
import { StakePlans } from "./pages/stake-plans";
import { Usage } from "./pages/usage";
import { ModelGuide } from "./pages/model-guide";
import { ApiDocs } from "./pages/api-docs";
import { TcpProtocol } from "./pages/docs";
import { Claims } from "./pages/claims";
import { Settings } from "./pages/settings";
import { Rpc } from "./pages/rpc";
import { SessionTracer } from "./pages/session-tracer";
import { ModelHealth } from "./pages/model-health";
import { Docs, DocsLanding, Providers } from "./pages/docs";
import { Telemetry } from "./pages/telemetry";
import { useDataStore } from "./stores/dataStore";

// ─── Utility components ─────────────────────────────────────────────────────

function RootRedirect() {
  const viewMode = useDataStore((s) => s.viewMode);
  return <Navigate to={`/${viewMode}`} replace />;
}

export function ScrollToTop() {
  const { pathname } = useLocation();
  useEffect(() => {
    window.scrollTo(0, 0);
    document
      .querySelectorAll(".overflow-auto")
      .forEach((el) => el.scrollTo(0, 0));
  }, [pathname]);
  return null;
}

export function AppRoutes({ onReady }: { onReady: () => void }) {
  const location = useLocation();
  useEffect(() => {
    onReady();
  }, [onReady]);

  return (
    <Layout>
      <Routes location={location}>
        <Route path="/" element={<RootRedirect />} />

        {/* Inference routes */}
        <Route path="/inference" element={<Dashboard />} />
        <Route path="/inference/chat" element={<Chat />} />
        <Route path="/inference/models" element={<Models />} />
        <Route path="/inference/api" element={<ApiDocs />} />

        {/* Admin routes */}
        <Route path="/admin" element={<Dashboard />} />
        <Route path="/admin/chat" element={<Chat />} />
        <Route path="/admin/sessions" element={<Sessions />} />
        <Route path="/admin/stake-plans" element={<StakePlans />} />
        <Route path="/admin/models" element={<Models />} />
        <Route path="/admin/marketplace" element={<Marketplace />} />
        <Route path="/admin/model-health" element={<ModelHealth />} />
        <Route path="/admin/logs" element={<Logs />} />
        <Route path="/admin/session-tracer" element={<SessionTracer />} />
        <Route path="/admin/wallet" element={<Wallet />} />
        <Route
          path="/admin/api-keys"
          element={<Navigate to="/admin/settings" replace />}
        />
        <Route path="/admin/usage" element={<Usage />} />
        <Route path="/admin/model-guide" element={<ModelGuide />} />
        <Route path="/admin/api" element={<ApiDocs />} />
        <Route path="/admin/rpc" element={<Rpc />} />
        <Route path="/admin/docs-home" element={<DocsLanding />} />
        <Route path="/admin/docs" element={<Docs />} />
        <Route path="/admin/providers" element={<Providers />} />
        <Route path="/admin/telemetry" element={<Telemetry />} />
        <Route path="/admin/tcp-protocol" element={<TcpProtocol />} />
        <Route path="/admin/claims" element={<Claims />} />
        <Route path="/admin/settings" element={<Settings />} />
      </Routes>
    </Layout>
  );
}
