//! Items that are equal share their components
//!
//! Many players see the same menus, and the same equipment on many entities. Java keeps the
//! components of every stack that it reads.

use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};

use super::component::{DataComponents, Entry};

static SHARED: LazyLock<Mutex<SharedComponents>> = LazyLock::new(Mutex::default);
static HASHER: LazyLock<RandomState> = LazyLock::new(RandomState::new);

/// What some item still has, by the hash of the bytes that it was read from
#[derive(Default)]
struct SharedComponents {
    by_hash: HashMap<u64, Weak<Vec<Entry>>>,
    /// With so many of them, those that no item has anymore are removed.
    limit: usize,
}

const MIN_LIMIT: usize = 256;

impl SharedComponents {
    /// Returns the known components with this hash, or adds these.
    fn find_or_add(&mut self, hash: u64, components: &Arc<Vec<Entry>>) -> Option<Arc<Vec<Entry>>> {
        let known = self.by_hash.get(&hash).and_then(Weak::upgrade);
        if known.is_none() {
            if self.by_hash.len() >= self.limit.max(MIN_LIMIT) {
                self.forget_unused();
            }
            self.by_hash.insert(hash, Arc::downgrade(components));
        }
        known
    }

    fn forget_unused(&mut self) {
        self.by_hash.retain(|_, components| components.strong_count() > 0);
        self.limit = self.by_hash.len() * 2;
        self.by_hash.shrink_to(self.limit);
    }
}

fn shared() -> MutexGuard<'static, SharedComponents> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Forgets the components that no item has anymore. That also happens when there are more and more of them, but
/// nothing would be left to do it after the last player.
pub fn forget_unused_components() {
    shared().forget_unused();
}

impl DataComponents {
    /// Takes the components of another item instead of these if they are equal. `bytes` is what they
    /// were read from.
    pub(super) fn shared(self, bytes: &[u8]) -> Self {
        let Some(own) = &self.entries else { return self };
        // The hash of a large item takes a while, so nobody else waits for it
        let hash = HASHER.hash_one(bytes);
        let known = shared().find_or_add(hash, own);
        match known {
            Some(known) if known == *own => Self { entries: Some(known) },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::{Bytes, BytesMut};

    use super::*;
    use crate::data::{
        read_data_component_patch, write_data_component_patch, DataComponentType, DataComponentValue,
    };

    fn read(damage: i32) -> DataComponents {
        let mut patch = DataComponents::new();
        patch.set_damage(damage);
        patch.put(DataComponentType::Lore, DataComponentValue::StringList(vec![r#""a line""#.to_string()]));
        patch.mark_removed(DataComponentType::Unbreakable);
        let mut buf = BytesMut::new();
        write_data_component_patch(&mut buf, &patch, false);
        buf.extend([1, 2, 3]);
        let mut buf = buf.freeze();
        let components = read_data_component_patch(&mut buf).unwrap();
        assert_eq!(buf, Bytes::from_static(&[1, 2, 3]));
        assert_eq!(components, patch);
        components
    }

    fn is_same(one: &DataComponents, other: &DataComponents) -> bool {
        Arc::ptr_eq(one.entries.as_ref().unwrap(), other.entries.as_ref().unwrap())
    }

    #[test]
    fn equal_items_share_their_components_until_one_changes() {
        let (one, mut other) = (read(-5), read(-5));
        assert!(is_same(&one, &other));
        assert!(!is_same(&one, &read(-6)));

        other.set_damage(-7);
        assert_eq!(one.get_int(DataComponentType::Damage), Some(-5));
        assert!(is_same(&one, &read(-5)));
        assert_eq!(read(-7), other);
    }

    #[test]
    fn components_that_no_item_has_are_forgotten() {
        let mut shared = SharedComponents::default();
        let kept: Vec<_> = (0..400i32).map(|number| (number, read(number).entries.unwrap())).collect();
        for (number, components) in &kept {
            assert!(shared.find_or_add(*number as u64, components).is_none());
        }
        for number in 1000..11_000i32 {
            assert!(shared.find_or_add(number as u64, &read(number).entries.unwrap()).is_none());
        }
        assert!(shared.by_hash.len() <= 800, "{}", shared.by_hash.len());
        for (number, components) in &kept {
            let known = shared.find_or_add(*number as u64, components);
            assert!(known.is_some_and(|known| Arc::ptr_eq(&known, components)));
        }
        shared.forget_unused();
        assert_eq!(shared.by_hash.len(), 400);
        drop(kept);
        shared.forget_unused();
        assert_eq!(shared.by_hash.capacity(), 0);
    }
}
