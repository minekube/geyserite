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
    max_size: usize,
    size_of: fn(&K, &V) -> usize,
    state: Mutex<State<K, V>>,
}

struct State<K, V> {
    entries: HashMap<K, (V, Instant)>,
    /// Of all entries together
    size: usize,
    cleaned: Instant,
}

impl<K: Eq + Hash + Clone, V: Clone> ExpiringCache<K, V> {
    pub fn new(keep: Duration) -> Self {
        Self::with_limit(keep, usize::MAX)
    }

    pub fn with_limit(keep: Duration, limit: usize) -> Self {
        let state = State { entries: HashMap::new(), size: 0, cleaned: Instant::now() };
        Self { keep, limit, max_size: usize::MAX, size_of: |_, _| 0, state: Mutex::new(state) }
    }

    /// Also forgets what wasn't used the longest once everything together has more than this many
    /// bytes. `size_of` only has to count what isn't the same for each entry. The last value that came
    /// is always kept.
    pub fn with_max_size(mut self, max_size: usize, size_of: fn(&K, &V) -> usize) -> Self {
        self.max_size = max_size;
        self.size_of = size_of;
        self
    }

    fn entry_size(&self, key: &K, value: &V) -> usize {
        (self.size_of)(key, value) + size_of::<(K, V, Instant)>()
    }

    fn remove_from(&self, state: &mut State<K, V>, key: &K) {
        if let Some((value, _)) = state.entries.remove(key) {
            state.size -= self.entry_size(key, &value);
        }
    }

    /// Forgets what wasn't used for too long. This also happens every now and then when something new
    /// comes.
    pub fn clean(&self) {
        self.clean_state(&mut self.state.lock());
    }

    fn clean_state(&self, state: &mut State<K, V>) {
        state.entries.retain(|_, (_, used)| used.elapsed() < self.keep);
        state.entries.shrink_to_fit();
        state.size = state.entries.iter().map(|(key, (value, _))| self.entry_size(key, value)).sum();
        state.cleaned = Instant::now();
    }

    pub fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let mut state = self.state.lock();
        let (value, used) = state.entries.get_mut(key)?;
        if used.elapsed() >= self.keep {
            if let Some((key, (value, _))) = state.entries.remove_entry(key) {
                state.size -= self.entry_size(&key, &value);
            }
            return None;
        }
        *used = Instant::now();
        Some(value.clone())
    }

    pub fn remove(&self, key: &K) {
        self.remove_from(&mut self.state.lock(), key);
    }

    pub fn insert(&self, key: K, value: V) {
        let mut state = self.state.lock();
        if state.cleaned.elapsed() >= self.keep / 10 {
            self.clean_state(&mut state);
        }
        self.remove_from(&mut state, &key);
        state.size += self.entry_size(&key, &value);
        state.entries.insert(key, (value, Instant::now()));
        while state.entries.len() > self.limit || (state.size > self.max_size && state.entries.len() > 1) {
            let oldest = state.entries.iter().min_by_key(|(_, (_, used))| *used);
            let Some(key) = oldest.map(|(key, _)| key.clone()) else { return };
            self.remove_from(&mut state, &key);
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
    fn drops_the_least_recently_used_over_the_size() {
        let empty = size_of::<(i32, usize, Instant)>();
        let cache = ExpiringCache::new(Duration::from_secs(60)).with_max_size(1000 + 3 * empty, |_, value| *value);
        cache.insert(1, 400);
        cache.insert(2, 400);
        cache.insert(2, 300);
        cache.get(&1);
        cache.insert(3, 300);
        assert_eq!(cache.state.lock().size, 1000 + 3 * empty);
        // 2 has to go, and 1 as well because that is not enough for the fourth
        cache.insert(4, 301);
        assert_eq!([1, 2, 3, 4].map(|key| cache.get(&key)), [None, None, Some(300), Some(301)]);
        cache.insert(5, 5000);
        assert_eq!([3, 4, 5].map(|key| cache.get(&key)), [None, None, Some(5000)]);
    }

    #[test]
    fn forgets_without_anything_new() {
        let cache = ExpiringCache::new(Duration::from_millis(50)).with_max_size(1000, |_, _| 1);
        cache.insert(1, "old");
        cache.clean();
        assert_eq!(cache.state.lock().entries.len(), 1);
        std::thread::sleep(Duration::from_millis(60));
        cache.clean();
        let state = cache.state.lock();
        assert_eq!((state.entries.len(), state.entries.capacity(), state.size), (0, 0, 0));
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
