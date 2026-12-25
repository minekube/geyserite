//! The blocks of a section, which all players who see the same ones share
//!
//! No Java counterpart: Java has a copy for every player.
//! Most of the memory of a player are these blocks, and players of a server are often at the same place.

use std::hash::BuildHasher;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Weak};

use dashmap::mapref::entry::Entry;
use dashmap::DashMap;
use geyserite_protocol_java::data::chunk::DataPalette;

/// By the hash of the blocks, and only those that nobody has changed since the server sent them
static SECTIONS: LazyLock<DashMap<u64, Weak<DataPalette>>> = LazyLock::new(DashMap::new);
/// With this many it is time to forget the ones that nobody has anymore
static CLEAN_UP_AT: AtomicUsize = AtomicUsize::new(MINIMUM);
const MINIMUM: usize = 4096;

/// A copy is made for the player whose blocks change
#[derive(Debug, Clone)]
pub struct SharedSection(Arc<DataPalette>);

impl SharedSection {
    pub fn new(blocks: DataPalette) -> Self {
        let hash = SECTIONS.hasher().hash_one(&blocks);
        match SECTIONS.entry(hash) {
            Entry::Occupied(mut entry) => match entry.get().upgrade() {
                Some(known) if *known == blocks => Self(known),
                _ => {
                    let blocks = Arc::new(blocks);
                    entry.insert(Arc::downgrade(&blocks));
                    Self(blocks)
                }
            },
            Entry::Vacant(entry) => {
                let blocks = Arc::new(blocks);
                entry.insert(Arc::downgrade(&blocks));
                Self(blocks)
            }
        }
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> i32 {
        self.0.get(x, y, z)
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, state: i32) {
        if self.get(x, y, z) != state {
            Arc::make_mut(&mut self.0).set(x, y, z, state);
        }
    }
}

/// Forgets the sections that nobody has anymore. Does nothing most of the time.
pub fn clean_up() {
    if SECTIONS.len() < CLEAN_UP_AT.load(Ordering::Relaxed) {
        return;
    }
    SECTIONS.retain(|_, section| section.strong_count() > 0);
    CLEAN_UP_AT.store((SECTIONS.len() * 2).max(MINIMUM), Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(first: i32) -> DataPalette {
        let mut blocks = DataPalette::create_for_block_state(first, 30_000);
        blocks.set(1, 2, 3, first + 1);
        blocks
    }

    #[test]
    fn a_change_is_only_seen_by_its_player() {
        let mut one = SharedSection::new(section(100));
        let mut other = SharedSection::new(section(100));
        assert!(Arc::ptr_eq(&one.0, &other.0));
        one.set(1, 2, 3, 101);
        assert!(Arc::ptr_eq(&one.0, &other.0), "nothing has changed");

        one.set(0, 0, 0, 7);
        assert_eq!((one.get(0, 0, 0), other.get(0, 0, 0)), (7, 100));
        other.set(0, 0, 0, 8);
        assert_eq!((one.get(0, 0, 0), other.get(0, 0, 0)), (7, 8));
        assert_eq!((one.get(1, 2, 3), other.get(1, 2, 3)), (101, 101));

        // Who comes later gets what the server sends, not what became of it
        let later = SharedSection::new(section(100));
        assert_eq!(later.get(0, 0, 0), 100);
    }

    #[test]
    fn a_change_of_the_only_player_is_not_seen_by_the_next() {
        let mut one = SharedSection::new(section(200));
        one.set(0, 0, 0, 7);
        assert_eq!(SharedSection::new(section(200)).get(0, 0, 0), 200);
        assert_eq!(one.get(0, 0, 0), 7);
    }

    #[test]
    fn sections_are_forgotten_with_their_last_player() {
        let blocks = SharedSection::new(section(300));
        let hash = SECTIONS.hasher().hash_one(section(300));
        let weak = Arc::downgrade(&blocks.0);
        drop(blocks);
        assert_eq!(weak.strong_count(), 0);
        // Sees the ones of the other tests as well
        for first in 0..2 * MINIMUM as i32 {
            SharedSection::new(DataPalette::create_for_block_state(1000 + first, 30_000));
            clean_up();
        }
        assert!(SECTIONS.len() <= 2 * MINIMUM);
        assert!(!SECTIONS.contains_key(&hash));
    }
}
