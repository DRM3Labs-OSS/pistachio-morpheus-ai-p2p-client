//! ABI definitions for Morpheus smart contracts on Base.
//!
//! All Solidity interface definitions live here. Used by diamond.rs, mor_token.rs,
//! and signing operations throughout the contracts module.

use alloy::sol;

pub(crate) const TX_RECEIPT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
pub(crate) const TX_SEND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Canonical Multicall3 address on Base mainnet (and all major EVM chains).
/// Used strictly for READ-ONLY `eth_call` batching — never for writes.
pub(crate) const MULTICALL3_ADDRESS: &str = "0xcA11bde05977b3631167028862bE2a173976CA11";

sol! {
    /// Canonical Multicall3 interface for read-only batching (`aggregate3` + `getEthBalance`).
    interface IMulticall3 {
        struct Call3 {
            address target;
            bool allowFailure;
            bytes callData;
        }
        struct Result {
            bool success;
            bytes returnData;
        }
        function aggregate3(Call3[] calldata calls) external payable returns (Result[] memory returnData);
        function getEthBalance(address addr) external view returns (uint256 balance);
    }
    /// SessionRouter facet - session lifecycle management
    /// Based on actual contract interface from Base mainnet
    #[sol(rpc)]
    interface ISessionRouter {
        /// Open a new session
        /// user: the user's wallet address (the one staking MOR)
        /// amount: amount of MOR to stake
        /// isDirectPaymentFromUser: true to bypass provider approval
        /// approvalEncoded: ABI encoded (bidId, chainId, user, timestamp) - provider is derived from bidId
        /// signature: provider's signature of the approval data
        /// NOTE: The provider address is extracted from the bidId in approvalEncoded, NOT passed as a param
        function openSession(
            address user,
            uint256 amount,
            bool isDirectPaymentFromUser,
            bytes calldata approvalEncoded,
            bytes calldata signature
        ) external returns (bytes32 sessionId);

        /// Close an existing session
        function closeSession(
            bytes calldata receiptEncoded,
            bytes calldata signature
        ) external;

        /// Get session by ID
        function getSession(bytes32 sessionId) external view returns (Session memory);

        /// Get sessions for a user
        function getUserSessions(address user, uint256 offset, uint256 limit)
            external view returns (bytes32[] memory sessionIds);

        /// Get total sessions count for user
        function getTotalSessions(address user) external view returns (uint256);

        /// Get sessions for a model
        function getModelSessions(bytes32 modelId, uint256 offset, uint256 limit)
            external view returns (bytes32[] memory sessionIds);

        /// Get sessions for a provider
        function getProviderSessions(address provider, uint256 offset, uint256 limit)
            external view returns (bytes32[] memory sessionIds);

        /// Get max session duration
        function getMaxSessionDuration() external view returns (uint128);

        /// Check user stakes on hold (locked after session close, claimable after 1 day)
        /// Returns: available_ = ready to withdraw now, hold_ = still locked
        function getUserStakesOnHold(address user, uint8 iterations)
            external view returns (uint256 available_, uint256 hold_);

        /// Withdraw user stakes that are no longer on hold
        /// Transfers available MOR back to the user
        function withdrawUserStakes(address user, uint8 iterations) external;

        /// Session struct returned by getSession
        /// NOTE: This must match the actual ISessionStorage.Session from the contract!
        /// provider and modelId are NOT in this struct - they come from the Bid.
        struct Session {
            address user;
            bytes32 bidId;
            uint256 stake;
            bytes closeoutReceipt;
            uint256 closeoutType;
            uint256 providerWithdrawnAmount;
            uint128 openedAt;
            uint128 endsAt;
            uint128 closedAt;
            bool isActive;
            bool isDirectPaymentFromUser;
        }
    }

    /// ProviderRegistry facet - discover and register AI providers
    #[sol(rpc)]
    interface IProviderRegistry {
        /// Get provider by address
        function getProvider(address addr) external view returns (Provider memory);

        /// Get all active providers
        function getActiveProviders(uint256 offset, uint256 limit)
            external view returns (address[] memory);

        /// Check if provider is active
        function getIsProviderActive(address addr) external view returns (bool);

        /// Register or update a provider on-chain (requires MOR stake approval)
        function providerRegister(address addr, uint256 addStake, string calldata endpoint) external;

        /// Deregister a provider and unlock stake
        function providerDeregister(address addr) external;

        /// Provider struct
        struct Provider {
            address addr;
            uint256 stake;
            string endpoint;
            uint256 createdAt;
            uint256 limitPeriodEnd;
            uint128 limitPeriodEarned;
            bool isDeleted;
        }
    }

    /// Marketplace facet - bids for model access
    #[sol(rpc)]
    interface IMarketplace {
        /// Get bids for a model
        function getModelBids(bytes32 modelId, uint256 offset, uint256 limit)
            external view returns (bytes32[] memory bidIds);

        /// Get a bid by ID
        function getBid(bytes32 bidId) external view returns (Bid memory);

        /// Post a model bid (for providers)
        function postModelBid(address provider, bytes32 modelId, uint256 pricePerSecond)
            external returns (bytes32 bidId);

        /// Delete a model bid
        function deleteModelBid(bytes32 bidId) external;

        /// Fee in MOR wei charged by Marketplace when posting a new bid (0x8dbb4647)
        function getBidFee() external view returns (uint256);

        /// Bid struct - matches IBidStorage.Bid from the contract
        /// NOTE: No id field - the id is the key used to look it up
        struct Bid {
            address provider;
            bytes32 modelId;
            uint256 pricePerSecond;
            uint256 nonce;
            uint128 createdAt;
            uint128 deletedAt;
        }
    }

    /// ModelRegistry facet - discover models
    #[sol(rpc)]
    interface IModelRegistry {
        /// Get model by ID
        function getModel(bytes32 modelId) external view returns (Model memory);

        /// Get all active model IDs
        function getActiveModelIds(uint256 offset, uint256 limit)
            external view returns (bytes32[] memory modelIds);

        /// Get model IDs (including inactive)
        function getModelIds(uint256 offset, uint256 limit)
            external view returns (bytes32[] memory modelIds);

        /// Check if model is active
        function getIsModelActive(bytes32 modelId) external view returns (bool);

        /// Model struct
        struct Model {
            bytes32 id;
            bytes32 ipfsCID;
            uint256 fee;
            uint256 stake;
            address owner;
            string name;
            string[] tags;
            uint256 createdAt;
            bool isDeleted;
        }
    }

    /// MOR Token (ERC20)
    #[sol(rpc)]
    interface IERC20 {
        function balanceOf(address account) external view returns (uint256);
        function approve(address spender, uint256 amount) external returns (bool);
        function allowance(address owner, address spender) external view returns (uint256);
        function transfer(address to, uint256 amount) external returns (bool);
    }
}
