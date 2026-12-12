//! A bounded cache: a hash map that keeps at most `cap` entries, dropping
//! the least recently used quarter when it is full. Every cache of the
//! engine holds values that are functions of their keys, so an evicted
//! entry is worked out again, the same.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

use crate::eval::FastHash;

pub struct LruMap<K, V> {
    map: HashMap<K, (V, u64), FastHash>,
    tick: u64,
    cap: usize,
    hits: u64,
    misses: u64,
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
        }
    }

    pub fn get<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.tick += 1;
        let tick = self.tick;
        match self.map.get_mut(key) {
            Some((v, t)) => {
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
        if self.map.len() >= self.cap && !self.map.contains_key(&key) {
            let mut ticks: Vec<u64> = self.map.values().map(|(_, t)| *t).collect();
            let at = ticks.len() / 4;
            let (_, cut, _) = ticks.select_nth_unstable(at);
            let cut = *cut;
            self.map.retain(|_, (_, t)| *t > cut);
        }
        self.tick += 1;
        self.map.insert(key, (value, self.tick));
    }

    /// The value at `key`, made and kept by `make` when there is none.
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> V
    where
        K: Clone,
    {
        if let Some(v) = self.get(&key) {
            return v;
        }
        let v = make();
        self.insert(key, v.clone());
        v
    }

    pub fn clear(&mut self) {
        self.map.clear();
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
}
