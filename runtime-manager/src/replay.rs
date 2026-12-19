//! Bounded, thread-safe nonce replay cache for authenticated IPC requests.
//!
//! A nonce is remembered for [`DEFAULT_TTL_MS`] after its first accepted use.
//! The cache holds at most [`DEFAULT_CAPACITY`] live entries. When the cache is
//! full of unexpired entries, new nonces are rejected (`CapacityFull`) rather
//! than accepted: the cache never fails open. A nonce that has been purged for
//! age may be reused; replay protection is therefore bounded by the retention
//! window, which is the documented policy.
//!
//! The single mutex makes check-and-insert atomic, so two threads presenting
//! the same nonce can never both be accepted.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Maximum number of live nonce entries retained by the helper.
///
/// 4096 entries is far above expected local development traffic for a
/// five-minute window and keeps worst-case memory well under 1 MiB.
pub const DEFAULT_CAPACITY: usize = 4096;

/// Retention window for an accepted nonce, in milliseconds (5 minutes).
pub const DEFAULT_TTL_MS: u64 = 300_000;

/// Process-wide monotonic clock origin.
///
/// Replay retention is measured exclusively with [`Instant`] deltas, so wall
/// clock adjustments (NTP steps, manual changes, VM restore) cannot expire
/// entries early (which would reopen a replay window) or keep them alive
/// unexpectedly. The origin is per process, matching the cache's lifetime.
static MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Milliseconds elapsed on the helper's monotonic clock.
///
/// This is intentionally *not* `SystemTime`: the value is only meaningful
/// relative to earlier calls in the same process.
pub fn monotonic_now_ms() -> u64 {
    let elapsed = MONOTONIC_ORIGIN.get_or_init(Instant::now).elapsed();
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

/// Result of an atomic check-and-insert operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayDecision {
    /// The nonce had not been seen within the retention window; it is now
    /// recorded as accepted.
    Accepted,
    /// The nonce is already recorded and still inside the retention window.
    Replay,
    /// The cache is full of unexpired entries. The nonce was not recorded and
    /// the caller must reject the request (fail closed).
    CapacityFull,
}

/// Thread-safe replay cache with a fixed capacity and retention window.
pub struct ReplayCache {
    capacity: usize,
    ttl_ms: u64,
    entries: Mutex<HashMap<String, u64>>,
}

impl ReplayCache {
    /// Creates a cache with explicit bounds. Both arguments must be non-zero;
    /// zero would make the cache either useless or silently unbounded, so the
    /// constructor clamps to one.
    pub fn new(capacity: usize, ttl_ms: u64) -> Self {
        Self {
            capacity: capacity.max(1),
            ttl_ms: ttl_ms.max(1),
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Creates a cache with the documented production defaults.
    pub fn with_defaults() -> Self {
        Self::new(DEFAULT_CAPACITY, DEFAULT_TTL_MS)
    }

    /// Atomically purges expired entries, checks for a replay, and records a
    /// new nonce when capacity allows.
    ///
    /// An entry expires once `now_ms - accepted_ms >= ttl_ms`. The production
    /// caller supplies [`monotonic_now_ms`]; unit tests pass explicit values,
    /// so expiry is deterministic and unaffected by wall-clock changes. The
    /// saturating subtraction is defensive only: a non-monotonic input can
    /// only extend retention, never reap an entry early.
    pub fn check_and_insert(&self, nonce: &str, now_ms: u64) -> ReplayDecision {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        entries.retain(|_, accepted_ms| now_ms.saturating_sub(*accepted_ms) < self.ttl_ms);

        if entries.contains_key(nonce) {
            return ReplayDecision::Replay;
        }
        if entries.len() >= self.capacity {
            return ReplayDecision::CapacityFull;
        }
        entries.insert(nonce.to_string(), now_ms);
        ReplayDecision::Accepted
    }

    /// Number of live (unexpired at the last operation) entries. Intended for
    /// assertions and diagnostics only.
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn ttl_ms(&self) -> u64 {
        self.ttl_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};
    use std::thread;

    fn nonce(value: u8) -> String {
        format!("{value:02x}").repeat(16)
    }

    #[test]
    fn first_use_is_accepted_and_reuse_is_rejected() {
        let cache = ReplayCache::new(8, 1_000);
        let n = nonce(0x11);
        assert_eq!(cache.check_and_insert(&n, 100), ReplayDecision::Accepted);
        assert_eq!(cache.check_and_insert(&n, 101), ReplayDecision::Replay);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn different_nonces_are_accepted() {
        let cache = ReplayCache::new(8, 1_000);
        assert_eq!(
            cache.check_and_insert(&nonce(0x21), 100),
            ReplayDecision::Accepted
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x22), 100),
            ReplayDecision::Accepted
        );
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn entries_expire_after_the_retention_window() {
        let cache = ReplayCache::new(8, 1_000);
        let n = nonce(0x31);
        assert_eq!(cache.check_and_insert(&n, 5_000), ReplayDecision::Accepted);
        assert_eq!(
            cache.check_and_insert(&n, 5_999),
            ReplayDecision::Replay,
            "entry must survive while younger than the TTL"
        );
        assert_eq!(
            cache.check_and_insert(&n, 6_000),
            ReplayDecision::Accepted,
            "entry at exactly the TTL must be purged and eligible again"
        );
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn expired_entries_free_capacity() {
        let cache = ReplayCache::new(2, 1_000);
        assert_eq!(
            cache.check_and_insert(&nonce(0x41), 0),
            ReplayDecision::Accepted
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x42), 0),
            ReplayDecision::Accepted
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x43), 500),
            ReplayDecision::CapacityFull,
            "full cache must reject rather than evict a live entry"
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x43), 1_000),
            ReplayDecision::Accepted,
            "expired entries are purged before the capacity check"
        );
    }

    #[test]
    fn capacity_is_enforced_without_silently_accepting() {
        let cache = ReplayCache::new(2, 60_000);
        assert_eq!(
            cache.check_and_insert(&nonce(0x51), 1),
            ReplayDecision::Accepted
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x52), 1),
            ReplayDecision::Accepted
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x53), 1),
            ReplayDecision::CapacityFull
        );
        assert_eq!(
            cache.check_and_insert(&nonce(0x51), 1),
            ReplayDecision::Replay,
            "existing entries stay protected when the cache is full"
        );
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn concurrent_same_nonce_has_exactly_one_winner() {
        let cache = Arc::new(ReplayCache::new(64, 60_000));
        let barrier = Arc::new(Barrier::new(8));
        let n = nonce(0x61);
        let mut handles = Vec::new();
        for _ in 0..8 {
            let cache = Arc::clone(&cache);
            let barrier = Arc::clone(&barrier);
            let n = n.clone();
            handles.push(thread::spawn(move || {
                barrier.wait();
                cache.check_and_insert(&n, 42)
            }));
        }
        let decisions: Vec<ReplayDecision> = handles
            .into_iter()
            .map(|h| h.join().expect("worker"))
            .collect();
        assert_eq!(
            decisions
                .iter()
                .filter(|d| **d == ReplayDecision::Accepted)
                .count(),
            1
        );
        assert_eq!(
            decisions
                .iter()
                .filter(|d| **d == ReplayDecision::Replay)
                .count(),
            7
        );
    }

    #[test]
    fn ttl_is_independent_of_absolute_clock_offsets() {
        // Two caches receive the same relative sequence but different absolute
        // origins, imitating a wall-clock jump. Decisions must be identical
        // because retention depends only on the supplied monotonic deltas.
        let low = ReplayCache::new(8, 1_000);
        let high = ReplayCache::new(8, 1_000);
        let offset = 1_700_000_000_000u64;
        let n = nonce(0x71);

        assert_eq!(low.check_and_insert(&n, 0), ReplayDecision::Accepted);
        assert_eq!(high.check_and_insert(&n, offset), ReplayDecision::Accepted);
        assert_eq!(
            low.check_and_insert(&n, 999),
            ReplayDecision::Replay,
            "entry must survive inside the TTL"
        );
        assert_eq!(
            high.check_and_insert(&n, offset + 999),
            ReplayDecision::Replay,
            "absolute offset must not affect retention"
        );
        assert_eq!(
            low.check_and_insert(&n, 1_000),
            ReplayDecision::Accepted,
            "entry expires at exactly the TTL"
        );
        assert_eq!(
            high.check_and_insert(&n, offset + 1_000),
            ReplayDecision::Accepted,
            "expiry is relative to the process clock origin"
        );
    }

    #[test]
    fn monotonic_clock_is_non_decreasing() {
        let first = monotonic_now_ms();
        let second = monotonic_now_ms();
        assert!(
            second >= first,
            "monotonic clock moved backwards: {} then {}",
            first,
            second
        );
    }

    #[test]
    fn replayed_nonce_is_rejected_for_read_only_commands() {
        let cache = ReplayCache::with_defaults();
        let n = nonce(0x91);
        assert_eq!(cache.check_and_insert(&n, 100), ReplayDecision::Accepted);
        assert_eq!(cache.check_and_insert(&n, 101), ReplayDecision::Replay);
        let other = nonce(0x92);
        assert_eq!(
            cache.check_and_insert(&other, 102),
            ReplayDecision::Accepted
        );
    }
}
