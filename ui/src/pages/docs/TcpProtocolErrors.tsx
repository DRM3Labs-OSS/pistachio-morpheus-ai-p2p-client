import { Card, CardContent, CardHeader } from "../../components/Card";
import { Table, Warn, Code } from "./docsPrimitives";

export function TcpProtocolErrors() {
  return (
    <>
      {/* Error Constants */}
      <Card>
        <CardHeader
          title="Error Constants"
          subtitle="From morrpcmessage/mor_rpc.go + controller_morrpc.go"
        />
        <CardContent className="space-y-3">
          <h4 className="text-xs font-semibold text-stone-300">
            Named Constants (mor_rpc.go)
          </h4>
          <Table
            headers={["Constant", "String"]}
            rows={[
              ["AuthError", "Failed to authenticate signature"],
              ["OutOfCapacityError", "Provider at capacity"],
              ["SessionClosedError", "Session is closed"],
              ["SpendLimitError", "Over spend limit"],
            ]}
          />
          <h4 className="text-xs font-semibold text-stone-300 mt-3">
            Runtime Errors (controller_morrpc.go)
          </h4>
          <Table
            headers={["Error", "Trigger"]}
            rows={[
              ["unknown method: {method}", "Method not in dispatch table"],
              ["request validation failed", "Missing required fields"],
              ["failed to unmarshal request", "Malformed JSON"],
              ["invalid signature", "Signature verification fails"],
              ["session expired", "timestamp >= session.EndsAt × 1000"],
              ["session cannot be loaded", "Session not in provider storage"],
              ["user not found", "Address not registered via session.request"],
              [
                "request cancelled while waiting in queue",
                "Per-session semaphore timeout",
              ],
              [
                "no capacity",
                "ConcurrentSlots exhausted (proxy_receiver.go:422)",
              ],
            ]}
          />
        </CardContent>
      </Card>

      {/* On-Chain Errors */}
      <Card>
        <CardHeader title="On-Chain Errors (Diamond Contract)" />
        <CardContent>
          <Table
            headers={["Selector", "Name", "Meaning"]}
            rows={[
              [
                "0xe9fb372e",
                "SessionAlreadyClosed()",
                "Session already closed",
              ],
              ["0x63e209ea", "SessionStakeTooLow()", "Stake below minimum"],
              [
                "0x453ede6a",
                "SessionProviderSignatureMismatch()",
                "Wrong approval signer",
              ],
              ["0x1de03f33", "SessionBidNotFound()", "Bid doesn't exist"],
              [
                "0x69edda4d",
                "SessionApprovalExpired()",
                "Approval TTL exceeded",
              ],
              [
                "0x2e980d14",
                "InsufficientRightsForOperation()",
                "User-signed close rejected",
              ],
            ]}
          />
        </CardContent>
      </Card>

      {/* Capacity Model */}
      <Card>
        <CardHeader
          title="Provider Capacity Model"
          subtitle="From capacity_manager.go + models-config.json"
        />
        <CardContent className="space-y-3">
          <Table
            headers={["Setting", "Type", "Effect"]}
            rows={[
              [
                "ConcurrentSlots",
                "int",
                "Max active sessions per model. 0 = unlimited.",
              ],
              [
                "CapacityPolicy",
                "string",
                '"simple" = count active sessions. "idle_timeout" = count active within 15 min.',
              ],
              [
                "apiType",
                "string",
                '"openai", "prodia-v2", "hyperbolic-sd", "claudeai"',
              ],
            ]}
          />
          <Warn>
            The capacity manager guards session.request
            (proxy_receiver.go:419-426). Consumer has already connected and
            signed before learning the provider is full. No slot count, no
            occupancy, no retry-after in the rejection.
          </Warn>
          <Warn>
            With idle_timeout policy, a session idle for 15 minutes no longer
            counts against ConcurrentSlots. The provider may accept a new
            session that displaces the idle holder. The idle consumer is not
            notified.
          </Warn>
        </CardContent>
      </Card>

      {/* Session as Lock */}
      <Card>
        <CardHeader title="Session as Lock" />
        <CardContent className="space-y-3">
          <Table
            headers={["What exists", "Where enforced", "Consumer sees"]}
            rows={[
              [
                "Per-session semaphore (1 concurrent)",
                "session_semaphore.go",
                "Request blocks or times out",
              ],
              [
                "ConcurrentSlots (max sessions/model)",
                "capacity_manager.go",
                '"Provider at capacity" on rejection',
              ],
              [
                "CapacityPolicy (simple vs idle_timeout)",
                "Provider config",
                "Nothing",
              ],
              ["Active session count per model", "Provider memory", "Nothing"],
            ]}
          />
          <Warn>
            Consumer stakes MOR to acquire a lock but cannot query availability
            before staking. After acquiring, cannot query lock state (active,
            idle-evicted, position).
          </Warn>
        </CardContent>
      </Card>

      {/* Signature + ECIES */}
      <Card>
        <CardHeader title="Signature & ECIES" />
        <CardContent className="space-y-3">
          <h4 className="text-xs font-semibold text-stone-300">
            Signature Construction
          </h4>
          <Code>{`1. Serialize unsigned params as JSON (field order per tables above)
2. hash = keccak256(json_bytes)
3. signature = ecdsaSign(hash, wallet_private_key) → 65-byte recoverable
4. Prepend "signature" field to the signed params JSON`}</Code>

          <h4 className="text-xs font-semibold text-stone-300 mt-3">
            ECIES (go-ethereum compatible)
          </h4>
          <Code>{`1. Generate ephemeral secp256k1 keypair
2. ECDH: shared = eph_priv × receiverPubKey
3. KDF: key_material = concatKDF(SHA-256, shared.x, "", 32)
4. Split: Ke = key_material[0:16], Km = SHA-256(key_material[16:32])
5. IV = random(16)
6. ciphertext = AES-128-CTR(Ke, IV, plaintext)
7. tag = HMAC-SHA-256(Km, IV || ciphertext)  ← IV INCLUDED
8. output = eph_pub(65) || IV(16) || ciphertext(N) || tag(32)`}</Code>
          <Warn>
            Step 7 HMACs over IV || ciphertext, not just ciphertext. Matches
            go-ethereum. Differs from some ECIES libraries.
          </Warn>
        </CardContent>
      </Card>
    </>
  );
}
