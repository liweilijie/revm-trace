//! Optimized SharedBackend EVM creation without provider queries
//!
//! This module provides high-performance EVM creation functions that avoid
//! expensive RPC calls by accepting blockchain metadata as parameters.
//!
//! ## Performance Optimization
//!
//! The standard `create_evm_from_shared_backend` function queries the provider
//! for chain_id, block_number, and timestamp on every EVM creation, which can
//! take 2-16 seconds per call. This module eliminates that overhead by:
//!
//! - Accepting chain_id, block_number, and timestamp as parameters
//! - Using cached values from block watchers
//! - Reducing EVM creation time from seconds to milliseconds
//!
//! ## Use Cases
//!
//! - Real-time arbitrage where EVM creation speed is critical
//! - High-frequency simulation scenarios
//! - When you already have block metadata from a block watcher
//! - BSC or other chains where chain_id is constant
//!
//! ## Example Usage
//!
//! ```rust,ignore
//! // In your block watcher, cache the timestamp
//! let cached_timestamp = block.timestamp;
//! let block_number = block.number;
//! let chain_id = 56; // BSC
//!
//! // Create EVM with cached values - much faster!
//! let evm = create_evm_from_shared_backend_fast(
//!     shared_backend,
//!     chain_id,
//!     block_number,
//!     cached_timestamp,
//!     inspector,
//! ).await?;
//! ```

pub use foundry_fork_db::SharedBackend;
use crate::{errors::EvmError, TraceEvm, TraceInspector};
use revm::{
    context::Context,
    database::CacheDB,
    handler::{MainBuilder, MainContext, MainnetContext},
    inspector::NoOpInspector,
};

/// Creates an EVM instance from SharedBackend without querying provider
///
/// This function creates an EVM instance using pre-fetched blockchain metadata,
/// eliminating the expensive RPC calls that slow down EVM creation.
///
/// # Performance Benefits
///
/// - **2-16 seconds saved per EVM creation** by avoiding provider queries
/// - **Ideal for high-frequency operations** like MEV and arbitrage
/// - **Works with block watchers** that already have metadata cached
///
/// # Arguments
/// - `shared_backend`: Pre-created SharedBackend instance
/// - `chain_id`: The blockchain chain ID (e.g., 56 for BSC, 1 for Ethereum)
/// - `block_number`: The block number to use for EVM context
/// - `timestamp`: The block timestamp (Unix timestamp in seconds)
/// - `inspector`: Inspector instance for this EVM
///
/// # Returns
/// - `Ok(TraceEvm)`: EVM instance ready for execution
/// - `Err(EvmError)`: Failed to create EVM (should be rare as no network calls)
///
/// # Example
///
/// ```rust,ignore
/// use revm_trace::evm::builder::forkdb_noprovider::create_evm_from_shared_backend_fast;
/// use revm_trace::TxInspector;
///
/// // Metadata from your block watcher
/// let chain_id = 56; // BSC
/// let block_number = 67145891;
/// let timestamp = 1730820000; // Cached from block watcher
///
/// let tracer = TxInspector::new();
/// let evm = create_evm_from_shared_backend_fast(
///     shared_backend.clone(),
///     chain_id,
///     block_number,
///     timestamp,
///     tracer,
/// ).await?;
///
/// // EVM is ready - creation took milliseconds instead of seconds!
/// ```
///
/// # Note
///
/// This function assumes you have accurate block metadata. Make sure to:
/// - Use a reliable block watcher for block_number and timestamp
/// - Keep chain_id constant for the network you're working with
/// - Cache timestamp values from block headers
pub async fn create_evm_from_shared_backend_fast<INSP>(
    shared_backend: SharedBackend,
    chain_id: u64,
    block_number: u64,
    timestamp: u64,
    inspector: INSP,
) -> Result<TraceEvm<CacheDB<SharedBackend>, INSP>, EvmError>
where
    INSP: TraceInspector<MainnetContext<CacheDB<SharedBackend>>>,
{
    // Create cache layer on top of SharedBackend
    let cache_db: CacheDB<SharedBackend> = CacheDB::new(shared_backend);

    // Create and configure EVM context
    let mut ctx = Context::mainnet().with_db(cache_db);
    let cfg = &mut ctx.cfg;

    // Network configuration - using provided chain_id
    cfg.chain_id = chain_id;

    // Disable restrictions for simulation environment
    cfg.disable_eip3607 = true; // Allow zero-address transactions
    cfg.limit_contract_code_size = None; // Remove contract size limits
    cfg.disable_block_gas_limit = true; // Remove gas limit restrictions
    cfg.disable_base_fee = true; // Disable EIP-1559 base fee

    // Set block environment from provided parameters
    ctx.block.number = block_number;
    ctx.block.timestamp = timestamp;

    // Build final EVM instance with inspector
    let evm = ctx.build_mainnet_with_inspector(inspector);
    Ok(TraceEvm::new(evm))
}

/// Creates an EVM instance with no inspector from SharedBackend without querying provider
///
/// Convenience function for creating a high-performance EVM without tracing overhead.
/// This is the fastest way to create an EVM instance when you don't need transaction tracing.
///
/// # Arguments
/// - `shared_backend`: Pre-created SharedBackend instance
/// - `chain_id`: The blockchain chain ID (e.g., 56 for BSC, 1 for Ethereum)
/// - `block_number`: The block number to use for EVM context
/// - `timestamp`: The block timestamp (Unix timestamp in seconds)
///
/// # Returns
/// - `Ok(TraceEvm)`: EVM instance with NoOpInspector
/// - `Err(EvmError)`: Failed to create EVM
///
/// # Example
///
/// ```rust,ignore
/// use revm_trace::evm::builder::forkdb_noprovider::create_evm_from_shared_backend_no_trace_fast;
///
/// // For BSC arbitrage with maximum performance
/// let chain_id = 56;
/// let block_number = latest_block_number; // From your block watcher
/// let timestamp = cached_timestamp; // From your block watcher
///
/// let evm = create_evm_from_shared_backend_no_trace_fast(
///     shared_backend.clone(),
///     chain_id,
///     block_number,
///     timestamp,
/// ).await?;
///
/// // Process many transactions at maximum speed
/// for opportunity in arbitrage_opportunities {
///     let result = evm.execute_transaction(opportunity)?;
///     if result.is_profitable() {
///         execute_arbitrage(result);
///     }
/// }
/// ```
pub async fn create_evm_from_shared_backend_no_trace_fast(
    shared_backend: SharedBackend,
    chain_id: u64,
    block_number: u64,
    timestamp: u64,
) -> Result<TraceEvm<CacheDB<SharedBackend>, NoOpInspector>, EvmError> {
    create_evm_from_shared_backend_fast(
        shared_backend,
        chain_id,
        block_number,
        timestamp,
        NoOpInspector,
    )
    .await
}
