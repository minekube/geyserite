//! A cache that forgets what nobody asked for in a while, like Guava's `expireAfterAccess`
//!
//! No Java counterpart: Geyser gets this from the library Guava.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::time::Instant;

pub struct ExpiringCache<K, V> {
    keep: Duration,
    limit: usize,
    state: Mutex<State<K, V>>,
}

struct State<K, V> {
    entries: HashMap<K, (V, Instant)>,
    cleaned: Instant,
}

impl<K: Eq + Hash + Clone, V: Clone> ExpiringCache<K, V> {
    pub fn new(keep: Duration) -> Self {
        Self::with_limit(keep, usize::MAX)
    }

    pub fn with_limit(keep: Duration, limit: usize) -> Self {
        let state = State { entries: HashMap::new(), cleaned: Instant::now() };
        Self { keep, limit, state: Mutex::new(state) }
    }

    pub fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let mut state = self.state.lock();
        let (value, used) = state.entries.get_mut(key)?;
        if used.elapsed() >= self.keep {
            state.entries.remove(key);
            return None;
        }
        *used = Instant::now();
        Some(value.clone())
    }

    pub fn remove(&self, key: &K) {
        self.state.lock().entries.remove(key);
    }

    pub fn insert(&self, key: K, value: V) {
        let mut state = self.state.lock();
        if state.cleaned.elapsed() >= self.keep / 10 {
            state.entries.retain(|_, (_, used)| used.elapsed() < self.keep);
            state.cleaned = Instant::now();
        }
        state.entries.insert(key, (value, Instant::now()));
        if state.entries.len() > self.limit {
            let oldest = state.entries.iter().min_by_key(|(_, (_, used))| *used);
            if let Some(key) = oldest.map(|(key, _)| key.clone()) {
                state.entries.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn keeps_what_is_used() {
        let cache = ExpiringCache::new(Duration::from_secs(200));
        cache.insert("used", 1);
        cache.insert("unused", 2);
        for _ in 0..3 {
            tokio::time::advance(Duration::from_secs(80)).await;
            assert_eq!(cache.get("used"), Some(1));
        }
        assert_eq!(cache.get("unused"), None);
        cache.remove(&"used");
        assert_eq!(cache.get("used"), None);
    }

    #[test]
    fn drops_the_least_recently_used_over_the_limit() {
        let cache = ExpiringCache::with_limit(Duration::from_secs(60), 2);
        cache.insert(1, 1);
        cache.insert(2, 2);
        cache.get(&1);
        cache.insert(3, 3);
        assert_eq!((cache.get(&1), cache.get(&2), cache.get(&3)), (Some(1), None, Some(3)));
    }
}
