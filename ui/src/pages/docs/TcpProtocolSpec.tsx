import { Card, CardContent, CardHeader } from "../../components/Card";
import { Mermaid } from "../../components/Mermaid";
import { Table, Code } from "./docsPrimitives";
import { TcpProtocolErrors } from "./TcpProtocolErrors";

export function TcpProtocolSpec() {
  return (
    <>
      {/* Transport */}
      <Card>
        <CardHeader title="Transport" />
        <CardContent>
          <Table
            headers={["Property", "Value"]}
            rows={[
              ["Layer", "Raw TCP (not HTTP, not WebSocket)"],
              ["Default port", "3333"],
              ["TLS", "None"],
              ["Framing", "JSON object + \\n + TCP write-shutdown"],
              ["Read completion", "Read until valid JSON or timeout"],
              [
                "Connection reuse",
                "None — each method opens a NEW TCP connection",
              ],
              ["Keepalive", "TCP keepalive 10s (optional, client-side)"],
            ]}
          />
          <Code>{`Connect → Write JSON\\n → Shutdown(Write) → Read response → Close`}</Code>
        </CardContent>
      </Card>

      {/* Full Lifecycle */}
      <Card>
        <CardHeader
          title="Connection Lifecycle"
          subtitle="Each step is a separate TCP connection"
        />
        <CardContent>
          <Mermaid
            id="tcp-lifecycle"
            chart={`sequenceDiagram
    participant C as Consumer
    participant P as Provider
    participant D as Diamond (Base L2)

    rect rgb(26, 46, 26)
    Note over C,P: TCP #1
    C->>P: session.request (bidId, stake, pubkey)
    P-->>P: Check capacity (ConcurrentSlots)
    P-->>C: approval + sig + providerPubKey
    Note over C,P: Connection closed
    end

    C->>D: openSession(stake, approval, sig)
    D-->>C: SessionOpened(sessionId)
    Note over C: 30s cooldown

    rect rgb(38, 38, 26)
    Note over C,P: TCP #2
    C->>P: session.prompt (sessionId, message)
    P-->>P: Per-session semaphore (1 concurrent)
    P-->>C: AI response (plain or ECIES)
    Note over C,P: Connection closed
    end

    rect rgb(26, 38, 46)
    Note over C,P: TCP #3
    C->>P: session.report (sessionId)
    P-->>C: Signed receipt (TPS, TTFT, tokens)
    Note over C,P: Connection closed
    end

    C->>D: closeSession(receipt)
    D-->>C: MOR returned`}
          />
        </CardContent>
      </Card>

      {/* Core Methods */}
      <Card>
        <CardHeader
          title="Core Methods"
          subtitle="Session lifecycle — approval, inference, close"
        />
        <CardContent className="space-y-4">
          <div>
            <h4 className="text-sm font-semibold text-violet-400 mb-2">
              session.request — Provider Approval
            </h4>
            <p className="text-xs text-stone-400 mb-2">
              TCP #1. Consumer requests permission to stake. Field order is
              critical — must match Go struct serialization.
            </p>
            <Table
              headers={["#", "Field", "Type", "Description"]}
              rows={[
                ["1", "user", "string", "Wallet address, lowercase 0x"],
                [
                  "2",
                  "key",
                  "string",
                  "Uncompressed secp256k1 pubkey (130 hex)",
                ],
                ["3", "spend", "string", "Stake in wei"],
                ["4", "timestamp", "number", "Unix ms"],
                ["5", "bidid", "string", "Provider bid ID (bytes32)"],
              ]}
            />
            <p className="text-[10px] text-stone-500 mt-2">
              Response: approval (ABI: bidId, chainId, user, timestamp) +
              approvalSig + providerPubKey
            </p>
          </div>

          <div className="border-t border-stone-800 pt-4">
            <h4 className="text-sm font-semibold text-green-400 mb-2">
              session.prompt — Inference
            </h4>
            <p className="text-xs text-stone-400 mb-2">
              TCP #2. After openSession on-chain + 30s cooldown.
            </p>
            <Table
              headers={["#", "Field", "Type", "Description"]}
              rows={[
                ["1", "sessionid", "string", "On-chain session ID (bytes32)"],
                ["2", "message", "string", "JSON-stringified OpenAI chat body"],
                ["3", "timestamp", "number", "Unix ms"],
              ]}
            />
            <p className="text-[10px] text-stone-500 mt-2">
              Response: plaintext JSON or ECIES encrypted (secp256k1,
              AES-128-CTR, HMAC-SHA-256 over IV||ciphertext)
            </p>
          </div>

          <div className="border-t border-stone-800 pt-4">
            <h4 className="text-sm font-semibold text-blue-400 mb-2">
              session.report — Close Receipt
            </h4>
            <p className="text-xs text-stone-400 mb-2">
              TCP #3. Get provider-signed receipt for clean close
              (closeoutType=0).
            </p>
            <Table
              headers={["#", "Field", "Type", "Description"]}
              rows={[
                ["1", "message", "string", "Session ID (bytes32)"],
                ["2", "timestamp", "number", "Unix ms"],
              ]}
            />
          </div>

          <div className="border-t border-stone-800 pt-4">
            <h4 className="text-xs font-semibold text-stone-300 mb-2">
              Close Receipt ABI (in session.report response)
            </h4>
            <Table
              headers={["Type", "Field", "Description"]}
              rows={[
                ["bytes32", "sessionId", "On-chain session ID"],
                ["uint256", "chainId", "Base L2 (8453)"],
                ["uint128", "timestamp", "Provider timestamp (ms)"],
                ["uint32", "tpsScaled1000", "Tokens/sec × 1000, averaged"],
                ["uint32", "ttftMs", "Time-to-first-token (ms), averaged"],
                ["uint32", "inputTokens", "Total input tokens"],
                ["uint32", "outputTokens", "Total output tokens"],
              ]}
            />
          </div>
        </CardContent>
      </Card>

      {/* Extended Methods */}
      <Card>
        <CardHeader
          title="Extended Methods"
          subtitle="Agent tooling, audio streaming, health"
        />
        <CardContent className="space-y-3">
          <div>
            <h4 className="text-xs font-semibold text-stone-300">
              network.ping
            </h4>
            <p className="text-[10px] text-stone-500">
              Health probe. Returns provider software version + nonce echo.
            </p>
          </div>
          <div>
            <h4 className="text-xs font-semibold text-stone-300">
              agent.get_tools
            </h4>
            <p className="text-[10px] text-stone-500">
              Discover agent capabilities for a session. Returns JSON array of
              tool definitions.
            </p>
          </div>
          <div>
            <h4 className="text-xs font-semibold text-stone-300">
              agent.call_tool
            </h4>
            <p className="text-[10px] text-stone-500">
              Invoke a provider-hosted agent tool. Fields: sessionid, toolname,
              message, timestamp.
            </p>
          </div>
          <div>
            <h4 className="text-xs font-semibold text-stone-300">
              session.prompt.stream.start / .chunk / .end
            </h4>
            <p className="text-[10px] text-stone-500">
              Chunked audio upload. Start declares totalchunks + filesize +
              contenttype. Chunks are base64, must arrive in order. End triggers
              inference.
            </p>
          </div>
        </CardContent>
      </Card>

      <TcpProtocolErrors />
    </>
  );
}
