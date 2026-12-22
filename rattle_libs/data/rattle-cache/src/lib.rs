//! rattle-cache — a dependency-free generic LRU cache with optional TTL.
//!
//! Written in plain Rust (std only, zero external crates) so the logic can be
//! compiled and tested with `rustc` today, and kept compatible with the
//! Rust-like dialect used by Rattle (anthropics/rattle, research preview).
//!
//! Status: logic tested with rustc (plain Rust, std only); not yet
//! compiled/verified with the Rattle compiler.
//!
//! # Time is supplied by the caller
//! This library never reads a clock. Every operation that needs the current
//! time takes `now_ms: u64` (milliseconds, any epoch the caller likes).
//! That makes expiry fully deterministic and trivially testable: the same
//! sequence of calls with the same timestamps always behaves the same way.
//!
//! # Semantics in one place
//! - Ordering is least-recently-used first. [`LruCache::get`] and
//!   [`LruCache::get_mut`] promote the entry to most-recently-used;
//!   [`LruCache::peek`] and [`LruCache::contains_key`] do not.
//! - [`LruCache::put`] of a new key into a full cache first prunes expired
//!   entries, then evicts the least-recently-used entry if still full.
//! - TTL boundary: an entry put at time `t` with TTL `d` is live while
//!   `now_ms < t + d` and expired at `now_ms == t + d`. A TTL of `0`
//!   therefore expires immediately. Entries put without a TTL never expire.
//! - An expired entry is a miss and is removed on the spot (counted in
//!   [`Stats::expirations`]), whichever operation notices it first.
//! - Capacity `0` is legal: the cache stores nothing and every lookup
//!   misses. `put` into it drops the value and counts no eviction.
//! - Hit/miss counters are touched only by `get` / `get_mut`.
//!
//! Storage is a plain `Vec` kept in LRU→MRU order, so lookups are O(n).
//! That is deliberate: simple, deterministic, no hashing of keys (keys only
//! need `PartialEq`), and plenty for small/medium caches. For a huge hot
//! cache, use a hash-indexed implementation instead.
//!
//! # Contracts note
//! Some functions carry Rattle-style `requires:` / `ensures:` lines in their
//! doc comments. These are documentation only — they are **not** proved by
//! rustc and have **not** been verified by the Rattle compiler.
//!
//! # Example
//! ```
//! // (illustrative; see examples/basic.rs for a runnable program)
//! // let mut cache = rattle_cache::LruCache::new(2);
//! // cache.put("a", 1, 0);
//! // cache.put_with_ttl("b", 2, 500, 0);   // expires at t=500
//! // assert_eq!(cache.get(&"a", 100), Some(&1));
//! // assert_eq!(cache.get(&"b", 500), None); // boundary: expired
//! ```

/// Counters describing what the cache has done since creation (or since the
/// last [`LruCache::reset_stats`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// `get` / `get_mut` calls that found a live entry.
    pub hits: u64,
    /// `get` / `get_mut` calls that found nothing (absent or expired).
    pub misses: u64,
    /// Live entries pushed out by `put` to make room for a new key.
    pub evictions: u64,
    /// Expired entries removed, by whichever operation noticed them.
    pub expirations: u64,
}

impl Stats {
    /// Total lookups counted (`hits + misses`).
    pub fn lookups(&self) -> u64 {
        self.hits + self.misses
    }

    /// Hit ratio in `0.0..=1.0`; `0.0` when there have been no lookups.
    pub fn hit_ratio(&self) -> f64 {
        let total = self.lookups();
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }
}

/// One stored entry. `expires_at_ms == None` means "never expires".
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry<K, V> {
    key: K,
    value: V,
    expires_at_ms: Option<u64>,
}

impl<K, V> Entry<K, V> {
    fn is_expired(&self, now_ms: u64) -> bool {
        match self.expires_at_ms {
            Some(deadline) => now_ms >= deadline,
            None => false,
        }
    }
}

/// A generic least-recently-used cache with a fixed capacity and optional
/// per-entry TTL. See the crate docs for the exact semantics.
///
/// Keys only need `PartialEq` (no `Hash`/`Eq` requirement); values are
/// unrestricted.
#[derive(Debug, Clone)]
pub struct LruCache<K, V> {
    capacity: usize,
    /// Entries in LRU → MRU order: index 0 is evicted first.
    entries: Vec<Entry<K, V>>,
    stats: Stats,
}

impl<K: PartialEq, V> LruCache<K, V> {
    /// Create an empty cache holding at most `capacity` entries.
    /// `capacity == 0` is allowed and stores nothing.
    ///
    /// requires: true
    /// ensures: result.len() == 0 && result.capacity() == capacity
    pub fn new(capacity: usize) -> Self {
        LruCache {
            capacity,
            entries: Vec::new(),
            stats: Stats::default(),
        }
    }

    /// Maximum number of entries this cache can hold.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of stored entries. This counts entries that have expired but
    /// have not been noticed yet (expiry is lazy; see
    /// [`LruCache::prune_expired`]).
    ///
    /// ensures: result <= self.capacity()
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing is stored (same lazy-expiry caveat as [`LruCache::len`]).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Snapshot of the counters.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Zero all counters. Stored entries are untouched.
    pub fn reset_stats(&mut self) {
        self.stats = Stats::default();
    }

    /// Keys in eviction order: least-recently-used first. Includes
    /// not-yet-pruned expired entries; call [`LruCache::prune_expired`]
    /// first if that matters.
    pub fn keys_lru_to_mru(&self) -> Vec<&K> {
        self.entries.iter().map(|e| &e.key).collect()
    }

    fn position(&self, key: &K) -> Option<usize> {
        self.entries.iter().position(|e| &e.key == key)
    }

    /// Remove every entry expired at `now_ms`; returns how many were
    /// removed (also added to `stats.expirations`).
    ///
    /// ensures: no stored entry is expired at now_ms
    pub fn prune_expired(&mut self, now_ms: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| !e.is_expired(now_ms));
        let removed = before - self.entries.len();
        self.stats.expirations += removed as u64;
        removed
    }

    /// Insert or update `key` with no expiry. See [`LruCache::put_with_ttl`]
    /// for the full contract; this is `put_with_ttl` without a TTL.
    pub fn put(&mut self, key: K, value: V, now_ms: u64) -> Option<V> {
        self.insert(key, value, None, now_ms)
    }

    /// Insert or update `key`, expiring `ttl_ms` milliseconds after
    /// `now_ms` (live while `now < now_ms + ttl_ms`, expired at equality;
    /// `ttl_ms == 0` expires immediately). The deadline uses saturating
    /// addition, so an overflowing deadline clamps to `u64::MAX`.
    ///
    /// - Updating a live key replaces value and TTL, promotes it to
    ///   most-recently-used, evicts nothing, and returns the old value.
    /// - Updating an expired key counts one expiration and is treated as a
    ///   fresh insert (returns `None`).
    /// - Inserting a new key into a full cache prunes expired entries
    ///   first, then evicts the least-recently-used entry if still full
    ///   (counted in `stats.evictions`).
    /// - With capacity `0` nothing is stored and `None` is returned.
    ///
    /// ensures: self.len() <= self.capacity()
    pub fn put_with_ttl(&mut self, key: K, value: V, ttl_ms: u64, now_ms: u64) -> Option<V> {
        self.insert(key, value, Some(now_ms.saturating_add(ttl_ms)), now_ms)
    }

    fn insert(
        &mut self,
        key: K,
        value: V,
        expires_at_ms: Option<u64>,
        now_ms: u64,
    ) -> Option<V> {
        if self.capacity == 0 {
            return None;
        }
        if let Some(idx) = self.position(&key) {
            if self.entries[idx].is_expired(now_ms) {
                self.entries.remove(idx);
                self.stats.expirations += 1;
                // fall through to the fresh-insert path below
            } else {
                let mut entry = self.entries.remove(idx);
                let old = std::mem::replace(&mut entry.value, value);
                entry.expires_at_ms = expires_at_ms;
                self.entries.push(entry); // promote to MRU
                return Some(old);
            }
        }
        if self.entries.len() >= self.capacity {
            // Prefer reclaiming expired entries over evicting a live one.
            self.prune_expired(now_ms);
        }
        if self.entries.len() >= self.capacity {
            self.entries.remove(0); // evict LRU
            self.stats.evictions += 1;
        }
        self.entries.push(Entry {
            key,
            value,
            expires_at_ms,
        });
        None
    }

    /// Look up `key` at `now_ms`, promoting it to most-recently-used on a
    /// hit. Counts one hit or one miss. An expired entry is removed,
    /// counted as an expiration, and reported as a miss.
    ///
    /// ensures: on Some(..), key is the most-recently-used entry
    pub fn get(&mut self, key: &K, now_ms: u64) -> Option<&V> {
        match self.position(key) {
            Some(idx) if !self.entries[idx].is_expired(now_ms) => {
                let entry = self.entries.remove(idx);
                self.entries.push(entry);
                self.stats.hits += 1;
                self.entries.last().map(|e| &e.value)
            }
            Some(idx) => {
                self.entries.remove(idx);
                self.stats.expirations += 1;
                self.stats.misses += 1;
                None
            }
            None => {
                self.stats.misses += 1;
                None
            }
        }
    }

    /// Like [`LruCache::get`], but returns a mutable reference so the caller
    /// can update the value in place. Promotion and stats behave as in
    /// `get`. Note: mutating the value does not change its TTL.
    pub fn get_mut(&mut self, key: &K, now_ms: u64) -> Option<&mut V> {
        match self.position(key) {
            Some(idx) if !self.entries[idx].is_expired(now_ms) => {
                let entry = self.entries.remove(idx);
                self.entries.push(entry);
                self.stats.hits += 1;
                self.entries.last_mut().map(|e| &mut e.value)
            }
            Some(idx) => {
                self.entries.remove(idx);
                self.stats.expirations += 1;
                self.stats.misses += 1;
                None
            }
            None => {
                self.stats.misses += 1;
                None
            }
        }
    }

    /// Look up `key` at `now_ms` **without** promoting it and without
    /// touching hit/miss counters. An expired entry is still removed and
    /// counted as an expiration.
    ///
    /// ensures: eviction order is unchanged (apart from removing an
    ///          expired entry, if the peeked key had expired)
    pub fn peek(&mut self, key: &K, now_ms: u64) -> Option<&V> {
        match self.position(key) {
            Some(idx) if !self.entries[idx].is_expired(now_ms) => {
                Some(&self.entries[idx].value)
            }
            Some(idx) => {
                self.entries.remove(idx);
                self.stats.expirations += 1;
                None
            }
            None => None,
        }
    }

    /// Whether a live entry for `key` exists at `now_ms`. No promotion, no
    /// hit/miss counting; an expired entry is removed and counted as an
    /// expiration.
    pub fn contains_key(&mut self, key: &K, now_ms: u64) -> bool {
        self.peek(key, now_ms).is_some()
    }

    /// Remove `key` and return its value. If the entry had already expired
    /// at `now_ms` it is counted as an expiration and `None` is returned.
    /// Removing an absent key returns `None` and changes no counters.
    pub fn remove(&mut self, key: &K, now_ms: u64) -> Option<V> {
        match self.position(key) {
            Some(idx) if !self.entries[idx].is_expired(now_ms) => {
                Some(self.entries.remove(idx).value)
            }
            Some(idx) => {
                self.entries.remove(idx);
                self.stats.expirations += 1;
                None
            }
            None => None,
        }
    }

    /// Drop all entries. Counters are preserved (see
    /// [`LruCache::reset_stats`]); cleared entries count as neither
    /// evictions nor expirations.
    ///
    /// ensures: self.is_empty()
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eviction_order_is_least_recently_used_first() {
        let mut c = LruCache::new(3);
        c.put("a", 1, 0);
        c.put("b", 2, 0);
        c.put("c", 3, 0);
        assert_eq!(c.keys_lru_to_mru(), vec![&"a", &"b", &"c"]);
        c.put("d", 4, 0); // evicts a
        assert_eq!(c.keys_lru_to_mru(), vec![&"b", &"c", &"d"]);
        c.put("e", 5, 0); // evicts b
        assert_eq!(c.keys_lru_to_mru(), vec![&"c", &"d", &"e"]);
        assert_eq!(c.len(), 3);
        assert_eq!(c.stats().evictions, 2);
    }

    #[test]
    fn get_promotion_saves_entry_from_eviction() {
        let mut c = LruCache::new(2);
        c.put("a", 1, 0);
        c.put("b", 2, 0);
        assert_eq!(c.get(&"a", 0), Some(&1)); // a becomes MRU, b now LRU
        c.put("c", 3, 0); // must evict b, not a
        assert_eq!(c.peek(&"a", 0), Some(&1));
        assert_eq!(c.peek(&"b", 0), None);
        assert_eq!(c.peek(&"c", 0), Some(&3));
    }

    #[test]
    fn peek_does_not_promote() {
        let mut c = LruCache::new(2);
        c.put("a", 1, 0);
        c.put("b", 2, 0);
        assert_eq!(c.peek(&"a", 0), Some(&1));
        assert_eq!(c.peek(&"a", 0), Some(&1));
        c.put("c", 3, 0); // a is still LRU, so a goes
        assert_eq!(c.peek(&"a", 0), None);
        assert_eq!(c.peek(&"b", 0), Some(&2));
    }

    #[test]
    fn ttl_expiry_boundary() {
        let mut c = LruCache::new(4);
        c.put_with_ttl("k", 10, 500, 1_000); // live <1500, expired at 1500
        assert_eq!(c.get(&"k", 1_499), Some(&10));
        assert_eq!(c.get(&"k", 1_500), None);
        assert_eq!(c.len(), 0); // expired entry was removed
        assert_eq!(c.stats().expirations, 1);
    }

    #[test]
    fn ttl_zero_expires_immediately_and_no_ttl_never_expires() {
        let mut c = LruCache::new(4);
        c.put_with_ttl("zero", 1, 0, 100);
        assert_eq!(c.get(&"zero", 100), None);
        c.put("forever", 2, 100);
        assert_eq!(c.get(&"forever", u64::MAX - 1), Some(&2));
    }

    #[test]
    fn expired_entries_are_pruned_before_evicting_live_ones() {
        let mut c = LruCache::new(2);
        c.put("live", 1, 0); // LRU, never expires
        c.put_with_ttl("dead", 2, 100, 0); // MRU, expires at 100
        // At t=200 the cache is "full" but one entry is expired: putting a
        // new key must reclaim the expired slot, not evict "live".
        c.put("new", 3, 200);
        assert_eq!(c.peek(&"live", 200), Some(&1));
        assert_eq!(c.peek(&"new", 200), Some(&3));
        assert_eq!(c.stats().expirations, 1);
        assert_eq!(c.stats().evictions, 0);
    }

    #[test]
    fn stats_counts_hits_misses_evictions_expirations() {
        let mut c = LruCache::new(2);
        c.put("a", 1, 0);
        c.put_with_ttl("b", 2, 100, 0);
        assert_eq!(c.get(&"a", 0), Some(&1)); // hit; a promoted, b is LRU
        assert_eq!(c.get(&"missing", 0), None); // miss
        assert_eq!(c.peek(&"a", 0), Some(&1)); // peek: no counter change
        assert!(c.contains_key(&"a", 0)); // contains: no counter change
        c.put("c", 3, 0); // evicts b (LRU, still live at t=0)
        c.put_with_ttl("d", 4, 50, 0); // evicts a (now LRU)
        assert_eq!(c.get(&"d", 50), None); // expired at boundary: miss+expiry
        let s = c.stats();
        assert_eq!(s.hits, 1);
        assert_eq!(s.misses, 2);
        assert_eq!(s.evictions, 2);
        assert_eq!(s.expirations, 1);
        assert_eq!(s.lookups(), 3);
        assert!((s.hit_ratio() - (1.0 / 3.0)).abs() < 1e-12);
    }

    #[test]
    fn update_existing_key_replaces_promotes_and_returns_old() {
        let mut c = LruCache::new(2);
        assert_eq!(c.put("a", 1, 0), None);
        assert_eq!(c.put("b", 2, 0), None);
        assert_eq!(c.put("a", 10, 0), Some(1)); // update: a becomes MRU
        assert_eq!(c.len(), 2);
        assert_eq!(c.stats().evictions, 0);
        c.put("c", 3, 0); // evicts b, not the refreshed a
        assert_eq!(c.get(&"a", 0), Some(&10));
        assert_eq!(c.peek(&"b", 0), None);
    }

    #[test]
    fn update_can_change_ttl_both_ways() {
        let mut c = LruCache::new(2);
        c.put_with_ttl("k", 1, 100, 0);
        c.put("k", 2, 50); // update without TTL: no longer expires
        assert_eq!(c.get(&"k", 10_000), Some(&2));
        c.put_with_ttl("k", 3, 100, 10_000); // update with TTL: expires 10100
        assert_eq!(c.get(&"k", 10_099), Some(&3));
        assert_eq!(c.get(&"k", 10_100), None);
    }

    #[test]
    fn update_of_expired_key_counts_expiration_and_inserts_fresh() {
        let mut c = LruCache::new(2);
        c.put_with_ttl("k", 1, 100, 0);
        // Expired at t=100, so this is a fresh insert, not an update.
        assert_eq!(c.put("k", 2, 100), None);
        assert_eq!(c.stats().expirations, 1);
        assert_eq!(c.get(&"k", 100), Some(&2));
    }

    #[test]
    fn capacity_one() {
        let mut c = LruCache::new(1);
        c.put("a", 1, 0);
        assert_eq!(c.get(&"a", 0), Some(&1));
        c.put("b", 2, 0); // evicts the only entry
        assert_eq!(c.len(), 1);
        assert_eq!(c.peek(&"a", 0), None);
        assert_eq!(c.peek(&"b", 0), Some(&2));
        assert_eq!(c.put("b", 20, 0), Some(2)); // update in place
        assert_eq!(c.stats().evictions, 1);
        assert_eq!(c.get(&"b", 0), Some(&20));
    }

    #[test]
    fn capacity_zero_stores_nothing() {
        let mut c: LruCache<&str, i32> = LruCache::new(0);
        assert_eq!(c.put("a", 1, 0), None);
        assert_eq!(c.put_with_ttl("b", 2, 1_000, 0), None);
        assert_eq!(c.len(), 0);
        assert!(c.is_empty());
        assert_eq!(c.get(&"a", 0), None);
        assert_eq!(c.stats().evictions, 0);
        assert_eq!(c.stats().misses, 1);
    }

    #[test]
    fn remove_and_clear() {
        let mut c = LruCache::new(3);
        c.put("a", 1, 0);
        c.put_with_ttl("b", 2, 100, 0);
        c.put("c", 3, 0);
        assert_eq!(c.remove(&"a", 0), Some(1));
        assert_eq!(c.remove(&"a", 0), None); // already gone
        assert_eq!(c.remove(&"b", 100), None); // expired: counts expiration
        assert_eq!(c.stats().expirations, 1);
        assert_eq!(c.len(), 1);
        c.clear();
        assert!(c.is_empty());
        assert_eq!(c.peek(&"c", 0), None);
        // clear preserves counters and counts nothing itself
        assert_eq!(c.stats().expirations, 1);
        assert_eq!(c.stats().evictions, 0);
    }

    #[test]
    fn prune_expired_removes_only_expired() {
        let mut c = LruCache::new(5);
        c.put_with_ttl("a", 1, 100, 0);
        c.put("b", 2, 0);
        c.put_with_ttl("c", 3, 300, 0);
        assert_eq!(c.prune_expired(100), 1); // only a (boundary)
        assert_eq!(c.keys_lru_to_mru(), vec![&"b", &"c"]);
        assert_eq!(c.prune_expired(1_000), 1); // now c
        assert_eq!(c.keys_lru_to_mru(), vec![&"b"]);
        assert_eq!(c.stats().expirations, 2);
    }

    #[test]
    fn get_mut_promotes_and_mutates() {
        let mut c = LruCache::new(2);
        c.put("a", vec![1], 0);
        c.put("b", vec![2], 0);
        c.get_mut(&"a", 0).unwrap().push(99); // a promoted
        c.put("c", vec![3], 0); // evicts b
        assert_eq!(c.peek(&"a", 0), Some(&vec![1, 99]));
        assert_eq!(c.peek(&"b", 0), None);
        assert_eq!(c.stats().hits, 1);
    }

    #[test]
    fn peek_and_contains_remove_expired_without_hit_miss_counters() {
        let mut c = LruCache::new(2);
        c.put_with_ttl("a", 1, 100, 0);
        c.put_with_ttl("b", 2, 100, 0);
        assert_eq!(c.peek(&"a", 100), None);
        assert!(!c.contains_key(&"b", 100));
        assert_eq!(c.len(), 0);
        let s = c.stats();
        assert_eq!((s.hits, s.misses, s.expirations), (0, 0, 2));
    }

    #[test]
    fn reset_stats_and_empty_hit_ratio() {
        let mut c = LruCache::new(2);
        assert_eq!(c.stats().hit_ratio(), 0.0);
        c.put("a", 1, 0);
        let _ = c.get(&"a", 0);
        let _ = c.get(&"nope", 0);
        assert_eq!(c.stats().hit_ratio(), 0.5);
        c.reset_stats();
        assert_eq!(c.stats(), Stats::default());
        assert_eq!(c.len(), 1); // entries untouched
    }

    #[test]
    fn generic_keys_and_values() {
        // Keys need only PartialEq — here a tuple key, String values.
        let mut c: LruCache<(u32, u32), String> = LruCache::new(2);
        c.put((1, 2), "one-two".to_string(), 0);
        c.put((3, 4), "three-four".to_string(), 0);
        assert_eq!(c.get(&(1, 2), 0).map(|s| s.as_str()), Some("one-two"));
        c.put((5, 6), "five-six".to_string(), 0); // evicts (3,4)
        assert_eq!(c.peek(&(3, 4), 0), None);
        assert_eq!(c.capacity(), 2);
    }
}
