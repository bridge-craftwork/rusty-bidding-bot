//! A bounded cache: a hash map that keeps at most `cap` entries, dropping
//! the least recently used quarter when it is full. Every cache of the
//! engine holds values that are functions of their keys, so an evicted
//! entry is worked out again, the same.
//!
//! A cache may also share a byte [`Budget`] with others (an engine's caches
//! and its variant engines' share one): each entry is charged its size
//! (`insert_sized`), and while the caches together hold more than the
//! budget, the one inserting drops its least recently used quarter. So an
//! engine's memory levels off at its budget, whatever the entries weigh
//! (`RBB_CACHE_MB`, default [`DEFAULT_CACHE_MB`]).

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::eval::FastHash;

/// The bytes a group of caches hold together, and the most they may.
#[derive(Debug)]
pub struct Budget {
    limit: usize,
    used: AtomicUsize,
}

/// The default byte budget of an engine's caches, in MB (`RBB_CACHE_MB`).
pub const DEFAULT_CACHE_MB: usize = 512;

impl Budget {
    /// A budget of `limit` bytes.
    pub fn new(limit: usize) -> Arc<Budget> {
        Arc::new(Budget {
            limit,
            used: AtomicUsize::new(0),
        })
    }

    /// The budget `RBB_CACHE_MB` sets (MB; default [`DEFAULT_CACHE_MB`]).
    pub fn from_env() -> Arc<Budget> {
        let mb = std::env::var("RBB_CACHE_MB")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(DEFAULT_CACHE_MB);
        Budget::new(mb.saturating_mul(1 << 20))
    }

    /// The bytes charged now.
    pub fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }

    /// The most the caches may hold.
    pub fn limit(&self) -> usize {
        self.limit
    }

    fn over(&self) -> bool {
        self.used() > self.limit
    }

    fn charge(&self, n: usize) {
        self.used.fetch_add(n, Ordering::Relaxed);
    }

    fn release(&self, n: usize) {
        // Never below zero, whatever the order of charges and releases.
        let _ = self
            .used
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |u| {
                Some(u.saturating_sub(n))
            });
    }
}

/// Entries a cache keeps however far over its budget the group is: the
/// one inserting cannot free what the others hold.
const MIN_KEEP: usize = 8;

pub struct LruMap<K, V> {
    /// Value, last use, bytes charged.
    map: HashMap<K, (V, u64, usize), FastHash>,
    tick: u64,
    cap: usize,
    hits: u64,
    misses: u64,
    /// Bytes charged for the entries held.
    bytes: usize,
    budget: Option<Arc<Budget>>,
}

/// The entry cap of the candidate-list cache, and the unit the engine's
/// other caches are sized by (see `Caps`): `RBB_CAND_CACHE` overrides it.
pub const DEFAULT_CAP: usize = 3_000;

/// Variant engines kept (`Engine::variant`).
pub const VARIANT_LIMIT: usize = 4;

pub fn base_cap() -> usize {
    std::env::var("RBB_CAND_CACHE")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_CAP)
}

impl<K: Hash + Eq, V: Clone> LruMap<K, V> {
    pub fn with_cap(cap: usize) -> LruMap<K, V> {
        LruMap {
            map: HashMap::default(),
            tick: 0,
            cap: cap.max(4),
            hits: 0,
            misses: 0,
            bytes: 0,
            budget: None,
        }
    }

    /// At most `cap` entries, and charged to `budget` with the caches that
    /// share it.
    pub fn with_budget(cap: usize, budget: &Arc<Budget>) -> LruMap<K, V> {
        let mut m = LruMap::with_cap(cap);
        m.budget = Some(budget.clone());
        m
    }

    /// What an entry costs besides what `insert_sized` is told: its slot.
    const SLOT: usize = std::mem::size_of::<K>() + std::mem::size_of::<(V, u64, usize)>() + 8;

    pub fn get<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.tick += 1;
        let tick = self.tick;
        match self.map.get_mut(key) {
            Some((v, t, _)) => {
                *t = tick;
                self.hits += 1;
                Some(v.clone())
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    pub fn insert(&mut self, key: K, value: V) {
        self.insert_sized(key, value, 0);
    }

    /// Keep `value` at `key`, charged `heap` bytes beyond its slot (what
    /// the key and value own on the heap, as near as the caller can say).
    pub fn insert_sized(&mut self, key: K, value: V, heap: usize) {
        if let Some((_, _, b)) = self.map.remove(&key) {
            self.release(b);
        }
        if self.map.len() >= self.cap {
            self.drop_oldest_quarter();
        }
        self.tick += 1;
        let b = heap + Self::SLOT;
        self.bytes += b;
        if let Some(budget) = &self.budget {
            budget.charge(b);
        }
        self.map.insert(key, (value, self.tick, b));
        while self.map.len() > MIN_KEEP && self.budget.as_ref().is_some_and(|b| b.over()) {
            self.drop_oldest_quarter();
        }
    }

    fn drop_oldest_quarter(&mut self) {
        if self.map.is_empty() {
            return;
        }
        let mut ticks: Vec<u64> = self.map.values().map(|(_, t, _)| *t).collect();
        let at = ticks.len() / 4;
        let (_, cut, _) = ticks.select_nth_unstable(at);
        let cut = *cut;
        let mut freed = 0;
        self.map.retain(|_, (_, t, b)| {
            let keep = *t > cut;
            if !keep {
                freed += *b;
            }
            keep
        });
        self.release(freed);
    }

    fn release(&mut self, b: usize) {
        self.bytes = self.bytes.saturating_sub(b);
        if let Some(budget) = &self.budget {
            budget.release(b);
        }
    }

    /// The value at `key`, made and kept by `make` when there is none;
    /// `make` also tells the bytes to charge (`insert_sized`).
    pub fn get_or_insert_sized(&mut self, key: K, make: impl FnOnce() -> (V, usize)) -> V
    where
        K: Clone,
    {
        if let Some(v) = self.get(&key) {
            return v;
        }
        let (v, heap) = make();
        self.insert_sized(key, v.clone(), heap);
        v
    }

    pub fn clear(&mut self) {
        self.map.clear();
        let b = self.bytes;
        self.release(b);
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// (hits, misses) of `get`.
    pub fn stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }

    /// The bytes charged for the entries held.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

impl<K, V> Drop for LruMap<K, V> {
    fn drop(&mut self) {
        if let Some(budget) = &self.budget {
            budget.release(self.bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_budget_holds_the_group_under_it() {
        let budget = Budget::new(100_000);
        let mut a: LruMap<u32, u32> = LruMap::with_budget(1_000, &budget);
        let mut b: LruMap<u32, u32> = LruMap::with_budget(1_000, &budget);
        for i in 0..500 {
            a.insert_sized(i, i, 1_000);
            b.insert_sized(i, i, 1_000);
            assert!(budget.used() <= 100_000 + 2 * 1_100, "{}", budget.used());
        }
        assert_eq!(budget.used(), a.bytes() + b.bytes());
        // The newest are kept.
        assert_eq!(a.get(&499), Some(499));
        drop(a);
        assert_eq!(budget.used(), b.bytes());
        b.clear();
        assert_eq!(budget.used(), 0);
    }

    #[test]
    fn replacing_an_entry_charges_it_once() {
        let budget = Budget::new(1 << 30);
        let mut a: LruMap<u32, u32> = LruMap::with_budget(10, &budget);
        a.insert_sized(1, 1, 500);
        a.insert_sized(1, 2, 500);
        assert_eq!(a.len(), 1);
        assert_eq!(budget.used(), a.bytes());
        assert!(a.bytes() < 1_000);
    }

    #[test]
    fn the_entry_cap_still_holds() {
        let mut a: LruMap<u32, u32> = LruMap::with_cap(8);
        for i in 0..100 {
            a.insert(i, i);
            assert!(a.len() <= 8);
        }
    }
}
