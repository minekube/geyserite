//! Values that many sessions have in common are kept once
//!
//! No Java counterpart: Geyser has them once for every player.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, RandomState};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;

/// Gives out the same `Arc` for equal values, for as long as anybody has it.
pub struct Interner<T: ?Sized> {
    state: Mutex<State<T>>,
    hasher: RandomState,
}

struct State<T: ?Sized> {
    /// By the hash of the value
    values: HashMap<u64, Vec<Weak<T>>>,
    /// Where dropped values are looked for the next time
    clean_at: usize,
}

const MIN_CLEAN_AT: usize = 64;

/// Gives back what was only needed for players who left. What is shared is cleaned when something new
/// comes, but after the last player left there may be nothing new for a long time.
pub(crate) async fn clean_shared_memory() {
    let mut interval = tokio::time::interval(Duration::from_secs(5 * 60));
    loop {
        interval.tick().await;
        crate::session::cache::advancements::clean_shared();
        crate::skin::provider::clean_caches();
        crate::entity::clean_shared_profiles();
    }
}

impl<T: ?Sized> Default for Interner<T> {
    fn default() -> Self {
        let state = State { values: HashMap::new(), clean_at: MIN_CLEAN_AT };
        Self { state: Mutex::new(state), hasher: RandomState::new() }
    }
}

impl<T: Hash + Eq + ?Sized> Interner<T> {
    pub fn intern(&self, value: impl Into<Arc<T>> + Borrow<T>) -> Arc<T> {
        let hash = self.hasher.hash_one(value.borrow());
        let mut state = self.state.lock();
        if state.values.len() >= state.clean_at {
            state.clean();
        }
        let same_hash = state.values.entry(hash).or_default();
        if let Some(known) = same_hash.iter().filter_map(Weak::upgrade).find(|known| **known == *value.borrow()) {
            return known;
        }
        same_hash.retain(|known| known.strong_count() > 0);
        let value = value.into();
        same_hash.push(Arc::downgrade(&value));
        value
    }

    /// Gives back what dropped values still need here, which is little
    pub fn clean(&self) {
        self.state.lock().clean();
    }
}

impl<T: ?Sized> State<T> {
    fn clean(&mut self) {
        self.values.retain(|_, values| {
            values.retain(|value| value.strong_count() > 0);
            !values.is_empty()
        });
        self.values.shrink_to(MIN_CLEAN_AT);
        self.clean_at = (self.values.len() * 2).max(MIN_CLEAN_AT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_values_are_there_once_until_nobody_has_them() {
        let interner = Interner::<str>::default();
        let first = interner.intern("a value");
        assert!(Arc::ptr_eq(&first, &interner.intern("a value".to_string())));
        assert!(!Arc::ptr_eq(&first, &interner.intern("another value")));
        drop(first);
        interner.clean();
        assert!(interner.state.lock().values.is_empty());
        assert_eq!(&*interner.intern("a value"), "a value");
    }

    #[test]
    fn dropped_values_do_not_pile_up() {
        let interner = Interner::<str>::default();
        let kept: Vec<_> = (0..100).map(|index| interner.intern(format!("kept {index}"))).collect();
        for index in 0..10_000 {
            interner.intern(index.to_string());
        }
        assert!(interner.state.lock().values.len() <= 2 * kept.len());
        assert!(kept.iter().enumerate().all(|(index, value)| Arc::ptr_eq(value, &interner.intern(format!("kept {index}")))));
    }
}
