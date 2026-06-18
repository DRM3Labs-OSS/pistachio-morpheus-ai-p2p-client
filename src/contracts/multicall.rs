//! Multicall3 — REMOVED for write operations (openSession/closeSession).
//!
//! Multicall3 does NOT work for openSession because the Diamond contract
//! validates that msg.sender matches the approval signer. When Multicall3
//! calls openSession, msg.sender is the Multicall3 contract address
//! (0xcA11...) instead of the user's wallet. Every inner call reverts
//! silently (allowFailure=true swallows the revert). The receipt has
//! 0 logs and 0 events — no sessions are created.
//!
//! Proven 2026-05-06: batch tx 0x53404fbb... confirmed with status=1
//! but eth_getTransactionReceipt showed 0 logs. All inner openSession
//! calls reverted due to msg.sender mismatch.
//!
//! The correct approach is concurrent individual transactions. Each gets
//! its own nonce from CachedNonceManager, all hit the mempool within
//! ~100ms, and mine in 1-2 Base blocks. See docs/architecture/nonce-strategy.md.
//!
//! This file is kept as documentation. The encode/test functions below
//! verify the ABI encoding was correct — the failure is at the contract
//! authorization level, not the encoding level.

// No executable code. Multicall3 ABI and batch_open_sessions have been
// removed. See docs/architecture/blockchain-stack.md for the postmortem.
