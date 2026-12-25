//! Things that are the same for many players, which exist only once
//!
//! No Java counterpart: Geyser has a copy for every player.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::sync::{Arc, Weak};

use parking_lot::Mutex;

/// Finds what somebody already has. It is forgotten once nobody has it anymore.
pub struct Shared<K, V: ?Sized>(Mutex<State<K, V>>);

struct State<K, V: ?Sized> {
    known: HashMap<K, Weak<V>>,
    /// With this many it is time to look for the ones that nobody has anymore
    clean_up_at: usize,
}

const MINIMUM: usize = 64;

impl<K, V: ?Sized> Default for Shared<K, V> {
    fn default() -> Self {
        Self(Mutex::new(State { known: HashMap::new(), clean_up_at: MINIMUM }))
    }
}

impl<K: Eq + Hash, V: ?Sized> Shared<K, V> {
    pub fn get(&self, key: &K) -> Option<Arc<V>> {
        self.0.lock().known.get(key)?.upgrade()
    }

    /// Returns what the key already stands for, if there is something
    pub fn insert(&self, key: K, value: Arc<V>) -> Arc<V> {
        self.insert_if(key, value, |_, _| true)
    }

    /// Like `insert`, but the new value takes the place of one that isn't the same
    fn insert_if(&self, key: K, value: Arc<V>, is_same: impl FnOnce(&V, &V) -> bool) -> Arc<V> {
        let mut state = self.0.lock();
        if let Some(known) = state.known.get(&key).and_then(Weak::upgrade).filter(|known| is_same(known, &value)) {
            return known;
        }
        state.known.insert(key, Arc::downgrade(&value));
        if state.known.len() >= state.clean_up_at {
            state.known.retain(|_, value| value.strong_count() > 0);
            state.known.shrink_to_fit();
            state.clean_up_at = (state.known.len() * 2).max(MINIMUM);
        }
        value
    }
}

impl<V: Eq + Hash + ?Sized> Shared<u64, V> {
    /// The one that is equal to this, which can be this one
    pub fn share(&self, value: impl Into<Arc<V>> + std::borrow::Borrow<V>) -> Arc<V> {
        let hash = self.hash(value.borrow());
        // Looks first, because this one may not be in an `Arc` yet
        if let Some(known) = self.get(&hash).filter(|known| **known == *value.borrow()) {
            return known;
        }
        self.insert_if(hash, value.into(), |known, value| known == value)
    }

    fn hash(&self, value: &V) -> u64 {
        // The keys of the map are these hashes, but its hasher is as good as any
        let hasher = self.0.lock().known.hasher().clone();
        hasher.hash_one(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_values_exist_once() {
        let shared = Shared::<u64, str>::default();
        let one = shared.share("one".to_string());
        assert!(Arc::ptr_eq(&one, &shared.share("one")));
        let other = shared.share("other");
        assert_eq!((&*one, &*other), ("one", "other"));
    }

    #[test]
    fn values_with_the_same_hash_stay_apart() {
        #[derive(Debug, PartialEq, Eq)]
        struct Number(i32);
        impl Hash for Number {
            fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
        }
        let shared = Shared::<u64, Number>::default();
        let one = shared.share(Number(1));
        let two = shared.share(Number(2));
        assert_eq!((&*one, &*two), (&Number(1), &Number(2)));
        assert!(Arc::ptr_eq(&two, &shared.share(Number(2))));
    }

    #[test]
    fn what_nobody_has_is_forgotten() {
        let shared = Shared::<i32, i32>::default();
        let kept = shared.insert(-1, Arc::new(5));
        assert_eq!(shared.insert(-1, Arc::new(6)), kept);
        for key in 0..1000 {
            shared.insert(key, Arc::new(key));
            assert_eq!(shared.get(&key), None);
        }
        assert!(shared.0.lock().known.len() < MINIMUM);
        assert_eq!(shared.get(&-1), Some(kept));
    }
}
