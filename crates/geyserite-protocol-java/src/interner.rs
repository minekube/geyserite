//! Values that many players have in common are kept once
//!
//! No Java counterpart: Geyser has them once for every player, or even for every packet.

use std::collections::HashMap;
use std::fmt;
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::ops::Deref;
use std::sync::{Arc, Weak};

use parking_lot::Mutex;

/// Tables with less room stay as they are
const MIN_CAPACITY: usize = 64;

/// Gives out the same value to everybody who has an equal one. It is dropped with its place in here as
/// soon as nobody has it anymore, so there is nothing to clean up.
///
/// Values are neither compared nor dropped while the table is locked. They can be large, and they may
/// have shared values themselves.
pub struct Interner<T: 'static> {
    /// By the hash of what they are found by. Of different values with the same hash, which hardly ever
    /// happens, only one is shared.
    entries: Mutex<HashMap<u64, Weak<Entry<T>>>>,
    hasher: RandomState,
}

impl<T: 'static> Default for Interner<T> {
    fn default() -> Self {
        Self { entries: Mutex::default(), hasher: RandomState::new() }
    }
}

impl<T: 'static> Interner<T> {
    /// The value with this key, if somebody has it. `is_same` has to make sure, as different keys can
    /// have the same hash.
    pub fn find<K: Hash + ?Sized>(
        &self,
        key: &K,
        is_same: impl FnOnce(&T) -> bool,
    ) -> Option<Interned<T>> {
        let hash = self.hasher.hash_one(key);
        let known = self.entries.lock().get(&hash).and_then(Weak::upgrade);
        known.filter(|known| is_same(&known.value)).map(Interned)
    }

    /// The same value of somebody else, or this one. The key can be anything that equal values have in
    /// common, such as the bytes they were read from.
    pub fn share<K: Hash + ?Sized>(
        &'static self,
        key: &K,
        value: T,
        is_same: impl FnOnce(&T, &T) -> bool,
    ) -> Interned<T> {
        self.share_by_hash(self.hasher.hash_one(key), value, is_same)
    }

    /// The equal value of somebody else, or this one
    pub fn intern(&'static self, value: T) -> Interned<T>
    where
        T: Hash + Eq,
    {
        self.share_by_hash(self.hasher.hash_one(&value), value, T::eq)
    }

    fn share_by_hash(
        &'static self,
        hash: u64,
        value: T,
        is_same: impl FnOnce(&T, &T) -> bool,
    ) -> Interned<T> {
        let mut entries = self.entries.lock();
        let Some(known) = entries.get(&hash).and_then(Weak::upgrade) else {
            let entry = Arc::new(Entry { value, place: Some(Place { interner: self, hash }) });
            // One that is about to be dropped may still be there, see `Place::leave`
            entries.insert(hash, Arc::downgrade(&entry));
            return Interned(entry);
        };
        drop(entries);
        if is_same(&known.value, &value) {
            Interned(known)
        } else {
            Interned::own(value)
        }
    }
}

struct Entry<T: 'static> {
    value: T,
    /// Without one, nobody else can find the value
    place: Option<Place<T>>,
}

impl<T: 'static> Drop for Entry<T> {
    fn drop(&mut self) {
        if let Some(place) = &self.place {
            place.leave(&mut place.interner.entries.lock(), self);
        }
    }
}

struct Place<T: 'static> {
    interner: &'static Interner<T>,
    hash: u64,
}

impl<T: 'static> Place<T> {
    /// Removes an entry from the table, unless another one has its place by now.
    fn leave(&self, entries: &mut HashMap<u64, Weak<Entry<T>>>, entry: &Entry<T>) {
        if entries.get(&self.hash).is_some_and(|known| std::ptr::eq(known.as_ptr(), entry)) {
            entries.remove(&self.hash);
        }
        if entries.capacity() > MIN_CAPACITY && entries.len() < entries.capacity() / 4 {
            let capacity = entries.len() * 2;
            entries.shrink_to(capacity);
        }
    }
}

/// A value that others may have as well
pub struct Interned<T: 'static>(Arc<Entry<T>>);

impl<T> Interned<T> {
    /// A value that is only shared with clones of this
    pub fn own(value: T) -> Self {
        Self(Arc::new(Entry { value, place: None }))
    }

    pub fn ptr_eq(this: &Self, other: &Self) -> bool {
        Arc::ptr_eq(&this.0, &other.0)
    }

    /// Lets the value be changed for this owner only. It is copied if anybody else has it.
    pub fn make_mut(this: &mut Self) -> &mut T
    where
        T: Clone,
    {
        if let Some(place) = &this.0.place {
            let mut entries = place.interner.entries.lock();
            // Others only get it from the table, or from somebody who has it
            if Arc::strong_count(&this.0) == 1 {
                place.leave(&mut entries, &this.0);
            }
        }
        if Arc::get_mut(&mut this.0).is_none() {
            *this = Self::own(T::clone(this));
        }
        let entry = Arc::get_mut(&mut this.0).expect("nobody else has it");
        // It has left the table, so dropping it needs no lock anymore
        entry.place = None;
        &mut entry.value
    }
}

impl<T: Default> Default for Interned<T> {
    fn default() -> Self {
        Self::own(T::default())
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
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn interner<T: 'static>() -> &'static Interner<T> {
        Box::leak(Box::default())
    }

    /// Different values with equal hashes
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct SameHash(u32);

    impl Hash for SameHash {
        fn hash<H: Hasher>(&self, _: &mut H) {}
    }

    #[test]
    fn equal_values_are_there_once_until_nobody_has_them() {
        let interner = interner::<String>();
        let first = interner.intern("a value".into());
        assert!(Interned::ptr_eq(&first, &interner.intern("a value".into())));
        assert_eq!(*interner.intern("another value".into()), "another value");
        assert_eq!(interner.entries.lock().len(), 1, "nobody has the other one");
        drop(first);
        assert!(interner.entries.lock().is_empty());
        assert_eq!(*interner.intern("a value".into()), "a value");
    }

    #[test]
    fn dropped_values_leave_nothing_behind() {
        let interner = interner::<u32>();
        let values: Vec<_> = (0..10_000).map(|value| interner.intern(value)).collect();
        assert_eq!(interner.entries.lock().len(), 10_000);
        drop(values);
        let entries = interner.entries.lock();
        assert!(entries.is_empty() && entries.capacity() <= 2 * MIN_CAPACITY, "{}", entries.capacity());
    }

    #[test]
    fn values_with_the_same_hash_stay_apart() {
        let interner = interner();
        let first = interner.intern(SameHash(1));
        let second = interner.intern(SameHash(2));
        assert_eq!((&*first, &*second), (&SameHash(1), &SameHash(2)));
        drop(second);
        assert!(Interned::ptr_eq(&first, &interner.intern(SameHash(1))), "it still has its place");
        drop(first);
        let second = interner.intern(SameHash(2));
        assert!(Interned::ptr_eq(&second, &interner.intern(SameHash(2))));
    }

    /// Floats have no hash, and something that takes long to read should not be read again
    #[test]
    fn values_are_found_by_what_they_were_read_from() {
        let interner = interner::<(Vec<u8>, f32)>();
        let bytes = 1.5f32.to_be_bytes();
        let find = || interner.find(&bytes, |known| known.0 == bytes);
        let share = || interner.share(&bytes, (bytes.to_vec(), 1.5), |known, value| known == value);
        assert!(find().is_none());
        let read = share();
        assert_eq!(read.1, 1.5);
        assert!(Interned::ptr_eq(&read, &find().unwrap()));
        assert!(Interned::ptr_eq(&read, &share()));
        assert!(interner.find(&bytes, |_| false).is_none(), "it only has the same hash");
        drop(read);
        assert!(find().is_none());
    }

    #[test]
    fn nobody_waits_while_values_are_compared() {
        let interner = interner::<u32>();
        let _first = interner.intern(1);
        assert!(interner.find(&1, |_| interner.entries.try_lock().is_some()).is_some());
        interner.share(&1, 1, |_, _| interner.entries.try_lock().map(|_| true).unwrap());
    }

    #[test]
    fn values_can_have_shared_values_themselves() {
        #[derive(PartialEq, Eq, Hash)]
        struct Link(u32, Option<Interned<Link>>);
        let interner = interner();
        let chain = || (0..100).fold(None, |next, number| Some(interner.intern(Link(number, next))));
        let (one, other) = (chain(), chain());
        assert!(Interned::ptr_eq(one.as_ref().unwrap(), other.as_ref().unwrap()));
        assert_eq!(interner.entries.lock().len(), 100);
        drop((one, other));
        assert!(interner.entries.lock().is_empty());
    }

    #[test]
    fn a_change_is_only_for_one_owner() {
        let interner = interner::<String>();
        let first = interner.intern("a value".into());
        let mut changed = interner.intern("a value".into());
        Interned::make_mut(&mut changed).push_str(" of mine");
        assert_eq!((&**first, &**changed), ("a value", "a value of mine"));
        assert!(Interned::ptr_eq(&first, &interner.intern("a value".into())));

        // Clones of what isn't in the table share it as well
        let clone = changed.clone();
        Interned::make_mut(&mut changed).push('!');
        assert_eq!((&**clone, &**changed), ("a value of mine", "a value of mine!"));
    }

    #[test]
    fn the_last_owner_changes_a_value_without_a_copy() {
        static COPIES: AtomicUsize = AtomicUsize::new(0);
        #[derive(PartialEq, Eq, Hash)]
        struct Counted(u32);
        impl Clone for Counted {
            fn clone(&self) -> Self {
                COPIES.fetch_add(1, Ordering::Relaxed);
                Self(self.0)
            }
        }
        let interner = interner();
        let mut value = interner.intern(Counted(1));
        Interned::make_mut(&mut value).0 = 2;
        Interned::make_mut(&mut value).0 += 1;
        assert_eq!(((*value).0, COPIES.load(Ordering::Relaxed)), (3, 0));
        assert!(interner.find(&Counted(1), |_| true).is_none(), "nobody may find it anymore");

        // What it was can come back, and stays when the changed one goes
        let again = interner.intern(Counted(1));
        drop(value);
        assert!(Interned::ptr_eq(&again, &interner.intern(Counted(1))));
    }

    #[test]
    fn many_threads_share_change_and_drop_the_same_values() {
        let numbers = interner();
        let same_hash = interner();
        std::thread::scope(|scope| {
            for thread in 0..8 {
                scope.spawn(move || {
                    for index in 0..20_000 {
                        let number = (index * 7 + thread) % 5;
                        let mut value = numbers.intern(number);
                        // Also if somebody else drops the last one before this at the same time
                        assert!(Interned::ptr_eq(&value, &numbers.intern(number)));
                        if index % 3 == 0 {
                            *Interned::make_mut(&mut value) += 100;
                            assert_eq!(*numbers.intern(number), number);
                            assert_eq!(*value, number + 100);
                        }
                        assert_eq!(*same_hash.intern(SameHash(number)), SameHash(number));
                    }
                });
            }
        });
        assert!(numbers.entries.lock().is_empty());
        assert!(same_hash.entries.lock().is_empty());
    }
}
