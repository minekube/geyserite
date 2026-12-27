//! The resource packs in the order in which Java Geyser offers them
//!
//! No Java counterpart in Geyser: it keeps them in the `Object2ObjectOpenHashMap` of fastutil. Which pack of two with
//! the same priority wins depends on the order of that map, so a server that moves to Geyserite would look different
//! with any other one. It isn't only the order of the hashes: whoever comes later to a place that is taken goes on to
//! the next one.

use std::sync::Arc;

use uuid::Uuid;

use super::ResourcePackHolder;

/// `HashCommon.arraySize(Hash.DEFAULT_INITIAL_SIZE, Hash.DEFAULT_LOAD_FACTOR)`
const LEAST_PLACES: usize = 32;

/// Copies share the packs
#[derive(Clone)]
pub struct ResourcePacks {
    /// Always a power of two, and at least a quarter of them is free
    places: Vec<Option<Arc<ResourcePackHolder>>>,
    len: usize,
}

impl Default for ResourcePacks {
    fn default() -> Self {
        Self { places: vec![None; LEAST_PLACES], len: 0 }
    }
}

impl ResourcePacks {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// In the order in which players are offered them. The other way around it is the one of a Java stream.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Arc<ResourcePackHolder>> {
        self.places.iter().rev().flatten()
    }

    pub fn get(&self, uuid: &Uuid) -> Option<&Arc<ResourcePackHolder>> {
        self.places[self.place(uuid)].as_ref()
    }

    /// Whoever got the pack before keeps it as it was
    pub fn get_mut(&mut self, uuid: &Uuid) -> Option<&mut ResourcePackHolder> {
        let place = self.place(uuid);
        self.places[place].as_mut().map(Arc::make_mut)
    }

    pub fn contains_key(&self, uuid: &Uuid) -> bool {
        self.get(uuid).is_some()
    }

    /// A pack with the same UUID is replaced
    ///
    /// Ported from: `Object2ObjectOpenHashMap.put`
    pub fn insert(&mut self, pack: impl Into<Arc<ResourcePackHolder>>) {
        let pack = pack.into();
        let place = self.place(&pack.uuid());
        if self.places[place].replace(pack).is_some() {
            return;
        }
        let was_full = self.len >= self.most();
        self.len += 1;
        if was_full {
            self.rehash(((self.len + 1) * 4).div_ceil(3).next_power_of_two());
        }
    }

    /// Ported from: `Object2ObjectOpenHashMap.removeEntry`
    pub fn remove(&mut self, uuid: &Uuid) -> Option<Arc<ResourcePackHolder>> {
        let place = self.place(uuid);
        let removed = self.places[place].take()?;
        self.len -= 1;
        self.fill(place);
        if self.places.len() > LEAST_PLACES && self.len < self.most() / 4 {
            self.rehash(self.places.len() / 2);
        }
        Some(removed)
    }

    /// Where the pack is, or else the free place for it
    fn place(&self, uuid: &Uuid) -> usize {
        let mut place = self.first_place(uuid);
        while self.places[place].as_ref().is_some_and(|pack| pack.uuid() != *uuid) {
            place = self.next(place);
        }
        place
    }

    fn first_place(&self, uuid: &Uuid) -> usize {
        // `UUID.hashCode` and `HashCommon.mix`
        let (high, low) = uuid.as_u64_pair();
        let both = high ^ low;
        let hash = ((both >> 32) as u32 ^ both as u32).wrapping_mul(0x9E37_79B9);
        (hash ^ hash >> 16) as usize & (self.places.len() - 1)
    }

    fn next(&self, place: usize) -> usize {
        (place + 1) & (self.places.len() - 1)
    }

    /// How many packs there can be before there have to be more places
    fn most(&self) -> usize {
        self.places.len() / 4 * 3
    }

    /// Moves packs that had to go on because of the place that is free now
    ///
    /// Ported from: `Object2ObjectOpenHashMap.shiftKeys`
    fn fill(&mut self, mut free: usize) {
        let mut place = self.next(free);
        while let Some(pack) = &self.places[place] {
            let first = self.first_place(&pack.uuid());
            // Not if its first place is between the free one and its own
            let stays = if free <= place { free < first && first <= place } else { free < first || first <= place };
            if !stays {
                self.places.swap(free, place);
                free = place;
            }
            place = self.next(place);
        }
    }

    /// Ported from: `Object2ObjectOpenHashMap.rehash`
    fn rehash(&mut self, places: usize) {
        let before = std::mem::replace(&mut self.places, vec![None; places]);
        for pack in before.into_iter().rev().flatten() {
            let place = self.place(&pack.uuid());
            self.places[place] = Some(pack);
        }
    }
}

#[cfg(test)]
impl FromIterator<ResourcePackHolder> for ResourcePacks {
    fn from_iter<T: IntoIterator<Item = ResourcePackHolder>>(packs: T) -> Self {
        let mut result = Self::default();
        packs.into_iter().for_each(|pack| result.insert(pack));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{GeyserPathPackCodec, GeyserResourcePack, GeyserResourcePackManifest};

    fn pack(uuid: Uuid) -> ResourcePackHolder {
        let mut manifest = GeyserResourcePackManifest::default();
        manifest.header.uuid = uuid;
        ResourcePackHolder::of(GeyserResourcePack::new(
            Arc::new(GeyserPathPackCodec::new("".into())),
            manifest,
            String::new(),
        ))
    }

    fn uuids<'a>(packs: impl Iterator<Item = &'a Arc<ResourcePackHolder>>) -> Vec<Uuid> {
        packs.map(|pack| pack.uuid()).collect()
    }

    /// Each case in the file has the packs in the order they were registered in, `-` before those that were
    /// unregistered, and then how the session event of Java lists them. Written by the fastutil in a jar of Geyser
    /// Standalone 2.12.1-b1325: `new Object2ObjectLinkedOpenHashMap<>(map).values()`.
    #[test]
    fn the_order_is_the_one_of_java() {
        let mut cases = 0;
        for case in include_str!("resource_packs_orders.txt").split("case ").skip(1) {
            let (steps, expected) = case.split_once("offered\n").unwrap();
            let (name, steps) = steps.split_once('\n').unwrap();
            let mut packs = ResourcePacks::default();
            for step in steps.lines() {
                match step.strip_prefix('-') {
                    Some(uuid) => assert!(packs.remove(&uuid.parse().unwrap()).is_some(), "{name}"),
                    None => packs.insert(pack(step.parse().unwrap())),
                }
            }
            let expected: Vec<Uuid> = expected.lines().map(|uuid| uuid.parse().unwrap()).collect();
            assert_eq!(uuids(packs.iter()), expected, "{name}");
            assert_eq!(packs.len(), expected.len(), "{name}");
            assert!(expected.iter().all(|uuid| packs.get(uuid).is_some_and(|pack| pack.uuid() == *uuid)), "{name}");
            cases += 1;
        }
        assert_eq!(cases, 7);
    }

    #[test]
    fn a_pack_is_replaced_where_it_is() {
        let ids = [1, 2, 3].map(Uuid::from_u128);
        let mut packs: ResourcePacks = ids.map(pack).into_iter().collect();
        let (before, order) = (packs.get(&ids[1]).unwrap().clone(), uuids(packs.iter()));
        packs.insert(pack(ids[1]));
        assert!(!Arc::ptr_eq(&before, packs.get(&ids[1]).unwrap()));
        assert_eq!((packs.len(), uuids(packs.iter())), (3, order));
        assert!(packs.remove(&Uuid::from_u128(4)).is_none());
        assert_eq!(packs.len(), 3);
    }
}
