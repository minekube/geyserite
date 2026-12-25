//! Values that many sessions have in common are kept once
//!
//! No Java counterpart: Geyser has them once for every player.

use std::collections::HashMap;
use std::fmt;
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::ops::Deref;
use std::sync::{Arc, Weak};

use parking_lot::Mutex;

/// Tables with fewer entries stay as they are
const MIN_CAPACITY: usize = 64;

/// Gives out the same value to everybody who has an equal one. It is dropped with its entry here as soon
/// as nobody has it anymore.
pub struct Interner<T: 'static> {
    /// By the hash of the value
    values: Mutex<HashMap<u64, Vec<Weak<Entry<T>>>>>,
    hasher: RandomState,
}

struct Entry<T: 'static> {
    value: T,
    hash: u64,
    interner: &'static Interner<T>,
}

impl<T: 'static> Drop for Entry<T> {
    fn drop(&mut self) {
        let mut values = self.interner.values.lock();
        if let Some(same_hash) = values.get_mut(&self.hash) {
            // Without this one, which can't be upgraded anymore
            same_hash.retain(|value| value.strong_count() > 0);
            if same_hash.is_empty() {
                values.remove(&self.hash);
            }
        }
        if values.capacity() > MIN_CAPACITY && values.len() < values.capacity() / 4 {
            let capacity = values.len() * 2;
            values.shrink_to(capacity);
        }
    }
}

/// A value of an [`Interner`]
pub struct Interned<T: 'static>(Arc<Entry<T>>);

impl<T: 'static> Default for Interner<T> {
    fn default() -> Self {
        Self { values: Mutex::default(), hasher: RandomState::new() }
    }
}

impl<T: Hash + Eq + 'static> Interner<T> {
    pub fn intern(&'static self, value: T) -> Interned<T> {
        let hash = self.hasher.hash_one(&value);
        // Dropped after the lock: others may drop theirs at this moment, and the last one needs the lock
        let mut others = Vec::new();
        let mut values = self.values.lock();
        let same_hash = values.entry(hash).or_default();
        for other in same_hash.iter().filter_map(Weak::upgrade) {
            if other.value == value {
                drop(values);
                return Interned(other);
            }
            others.push(other);
        }
        let entry = Arc::new(Entry { value, hash, interner: self });
        same_hash.push(Arc::downgrade(&entry));
        drop(values);
        Interned(entry)
    }
}

impl<T> Interned<T> {
    pub fn ptr_eq(this: &Self, other: &Self) -> bool {
        Arc::ptr_eq(&this.0, &other.0)
    }
}

impl<T> Clone for Interned<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Deref for Interned<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0.value
    }
}

impl<T: PartialEq> PartialEq for Interned<T> {
    fn eq(&self, other: &Self) -> bool {
        Self::ptr_eq(self, other) || **self == **other
    }
}

impl<T: Eq> Eq for Interned<T> {}

impl<T: Hash> Hash for Interned<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl<T: fmt::Debug> fmt::Debug for Interned<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interner<T: 'static>() -> &'static Interner<T> {
        Box::leak(Box::default())
    }

    #[test]
    fn equal_values_are_there_once_until_nobody_has_them() {
        let interner = interner::<String>();
        let first = interner.intern("a value".into());
        assert!(Interned::ptr_eq(&first, &interner.intern("a value".into())));
        assert_eq!(*interner.intern("another value".into()), "another value");
        assert_eq!(interner.values.lock().len(), 1, "nobody has the other one");
        drop(first);
        assert!(interner.values.lock().is_empty());
        assert_eq!(*interner.intern("a value".into()), "a value");
    }

    /// Without somebody who cleans, and without anything new
    #[test]
    fn dropped_values_leave_nothing_behind() {
        let interner = interner::<Vec<u8>>();
        let values: Vec<_> = (0..10_000u32).map(|index| interner.intern(index.to_be_bytes().to_vec())).collect();
        assert_eq!(interner.values.lock().len(), 10_000);
        drop(values);
        let values = interner.values.lock();
        assert!(values.is_empty() && values.capacity() <= 2 * MIN_CAPACITY, "{}", values.capacity());
    }

    #[test]
    fn many_threads_share_and_drop_the_same_values() {
        /// Equal hashes are the hard case
        #[derive(PartialEq, Eq)]
        struct SameHash(u32);
        impl Hash for SameHash {
            fn hash<H: Hasher>(&self, _: &mut H) {}
        }
        let interner = interner();
        std::thread::scope(|scope| {
            for thread in 0..8 {
                scope.spawn(move || {
                    for index in 0..5000 {
                        let number = (index * 7 + thread) % 5;
                        assert_eq!((*interner.intern(SameHash(number))).0, number);
                    }
                });
            }
        });
        assert!(interner.values.lock().is_empty());
    }
}
