//! What is known about all stored bytes
//!
//! No Java counterpart: there every player has a copy in memory.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::sync::Arc;

use hashbrown::HashTable;

use super::space::Space;
use super::{ContentHash, Sizes, SourceHash};

/// Tables of up to this size aren't made smaller
const SMALL: usize = 1024;
const NOWHERE: u32 = u32::MAX;
/// What bytes in memory need besides themselves
const LOADED_OVERHEAD: usize = size_of::<Loaded>() + 16;

pub(super) struct Table {
    entries: Vec<Entry>,
    /// The numbers that aren't used, also the ones from the end that don't exist anymore. The
    /// smallest is used next, so that the end becomes free.
    free: BinaryHeap<Reverse<u32>>,
    by_content: HashTable<u32>,
    by_source: HashTable<u32>,
    /// What is in memory, in no order
    loaded: Vec<Loaded>,
    loaded_bytes: usize,
    /// Where [`Self::choose`] goes on
    hand: usize,
    space: Space,
    /// With more bytes in memory than this, some have to move to the file. There is none at first.
    wake_at: usize,
}

struct Loaded {
    bytes: Arc<[u8]>,
    number: u32,
    /// Since [`Table::choose`] came by
    was_read: bool,
    is_being_written: bool,
}

/// A part of the file
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub position: u32,
    pub length: u32,
}

pub(super) enum Found {
    Loaded(Arc<[u8]>),
    InFile(Place, ContentHash),
    /// The file has lost them
    Lost,
}

struct Entry {
    content: ContentHash,
    source: SourceHash,
    /// 0 if the entry isn't used
    owners: u32,
    length: u32,
    /// In the file. It stays there when the bytes are loaded again, so they are only written once.
    position: u32,
    /// The index of what is in memory
    loaded: u32,
}

impl Entry {
    /// Such bytes can't be read. Whoever stores the same again brings them back.
    fn is_lost(&self) -> bool {
        self.loaded == NOWHERE && self.position == NOWHERE
    }
}

impl Default for Table {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            free: BinaryHeap::new(),
            by_content: HashTable::new(),
            by_source: HashTable::new(),
            loaded: Vec::new(),
            loaded_bytes: 0,
            hand: 0,
            space: Space::new(0),
            wake_at: usize::MAX,
        }
    }
}

impl Table {
    /// Makes the caller an owner of these bytes if they are stored
    pub fn share(&mut self, content: ContentHash) -> Option<u32> {
        let number = self.find(content).filter(|number| !self.entry(*number).is_lost())?;
        self.add_owner(number);
        Some(number)
    }

    fn find(&self, content: ContentHash) -> Option<u32> {
        self.by_content.find(content.0[0], |number| self.entry(*number).content == content).copied()
    }

    pub fn share_source(&mut self, source: SourceHash) -> Option<u32> {
        let number = *self.by_source.find(source.0[0], |number| self.entry(*number).source == source)?;
        if self.entry(number).is_lost() {
            return None;
        }
        self.add_owner(number);
        Some(number)
    }

    /// Makes the caller the first owner, or one more if somebody else was faster
    pub fn add(&mut self, content: ContentHash, bytes: Arc<[u8]>) -> u32 {
        if let Some(number) = self.find(content) {
            self.add_owner(number);
            if self.entry(number).is_lost() {
                self.load(number, bytes);
            }
            return number;
        }
        let length = bytes.len() as u32;
        let entry =
            Entry { content, source: SourceHash::NONE, owners: 1, length, position: NOWHERE, loaded: NOWHERE };
        let number = match self.free.pop() {
            Some(Reverse(number)) if (number as usize) < self.entries.len() => {
                self.entries[number as usize] = entry;
                number
            }
            _ => {
                // All free ones are behind the end
                self.free.clear();
                if self.entries.len() == self.entries.capacity() {
                    self.entries.reserve_exact((self.entries.len() / 8).max(64));
                }
                self.entries.push(entry);
                (self.entries.len() - 1) as u32
            }
        };
        let entries = &self.entries;
        self.by_content.insert_unique(content.0[0], number, |number| entries[*number as usize].content.0[0]);
        self.load(number, bytes);
        number
    }

    pub fn set_source(&mut self, number: u32, source: SourceHash) {
        self.forget_source(number);
        // Somebody else may have made the same from it at the same time
        if self.by_source.find(source.0[0], |other| self.entry(*other).source == source).is_none() {
            self.entries[number as usize].source = source;
            let entries = &self.entries;
            self.by_source.insert_unique(source.0[0], number, |number| entries[*number as usize].source.0[0]);
        }
    }

    pub fn read(&mut self, number: u32) -> Found {
        let Entry { content, length, position, loaded, .. } = *self.entry(number);
        if let Some(loaded) = self.loaded.get_mut(loaded as usize) {
            loaded.was_read = true;
            Found::Loaded(loaded.bytes.clone())
        } else if position == NOWHERE {
            Found::Lost
        } else {
            Found::InFile(Place { position, length }, content)
        }
    }

    /// Keeps bytes in memory that were read from the file, unless somebody else was faster
    pub fn load(&mut self, number: u32, bytes: Arc<[u8]>) {
        if self.entry(number).loaded != NOWHERE {
            return;
        }
        self.entries[number as usize].loaded = self.loaded.len() as u32;
        self.loaded_bytes += bytes.len() + LOADED_OVERHEAD;
        if self.loaded.len() == self.loaded.capacity() {
            self.loaded.reserve_exact((self.loaded.len() / 8).max(64));
        }
        self.loaded.push(Loaded { bytes, number, was_read: true, is_being_written: false });
    }

    /// The bytes stay in the file, if they are there
    fn unload(&mut self, number: u32) -> Option<Arc<[u8]>> {
        let index = std::mem::replace(&mut self.entries[number as usize].loaded, NOWHERE) as usize;
        if index >= self.loaded.len() {
            return None;
        }
        let loaded = self.loaded.swap_remove(index);
        if let Some(moved) = self.loaded.get(index) {
            self.entries[moved.number as usize].loaded = index as u32;
        }
        self.loaded_bytes -= loaded.bytes.len() + LOADED_OVERHEAD;
        if self.loaded.capacity() > SMALL && self.loaded.capacity() / 2 > self.loaded.len() {
            self.loaded.shrink_to(self.loaded.len() + self.loaded.len() / 8);
        }
        Some(loaded.bytes)
    }

    /// How large the bytes with these numbers are, and all the others
    pub fn sizes(&self, numbers: &HashSet<u32>) -> [Sizes; 2] {
        let mut sizes = [Sizes::default(); 2];
        for (number, entry) in (0..).zip(&self.entries).filter(|(_, entry)| entry.owners > 0 && !entry.is_lost()) {
            let sizes = &mut sizes[usize::from(!numbers.contains(&number))];
            let place = if entry.loaded == NOWHERE { &mut sizes.in_file } else { &mut sizes.in_memory };
            *place += entry.length as usize;
        }
        sizes
    }

    pub fn is_loaded(&self, number: u32) -> bool {
        self.entry(number).loaded != NOWHERE
    }

    /// The file doesn't have them anymore, or something else instead. Nothing else gets this place.
    pub fn lose(&mut self, number: u32) {
        self.entries[number as usize].position = NOWHERE;
    }

    /// Frees memory until only this many bytes are left. What isn't in the file yet is returned, with
    /// the caller as one more owner until [`Self::set_written`]. What was read lately comes last.
    pub fn choose(&mut self, target: usize, maximum: usize) -> Vec<(u32, Arc<[u8]>)> {
        let mut chosen = Vec::new();
        let mut left = self.loaded_bytes;
        for _ in 0..self.loaded.len() * 2 {
            if left <= target || chosen.len() == maximum || self.loaded.is_empty() {
                break;
            }
            self.hand %= self.loaded.len();
            let loaded = &mut self.loaded[self.hand];
            let was_read = std::mem::take(&mut loaded.was_read);
            if was_read || loaded.is_being_written || loaded.bytes.is_empty() {
                self.hand += 1;
                continue;
            }
            let number = loaded.number;
            left -= loaded.bytes.len() + LOADED_OVERHEAD;
            if self.entries[number as usize].position != NOWHERE {
                // Another one takes its place
                self.unload(number);
                continue;
            }
            loaded.is_being_written = true;
            chosen.push((number, loaded.bytes.clone()));
            self.entries[number as usize].owners += 1;
            self.hand += 1;
        }
        chosen
    }

    /// Like [`Self::choose`], but only these and even if they were just read
    #[cfg(test)]
    pub fn choose_one(&mut self, number: u32) -> Vec<(u32, Arc<[u8]>)> {
        let entry = &mut self.entries[number as usize];
        if entry.position != NOWHERE {
            self.unload(number);
            return Vec::new();
        }
        entry.owners += 1;
        let loaded = &mut self.loaded[entry.loaded as usize];
        loaded.is_being_written = true;
        vec![(number, loaded.bytes.clone())]
    }

    /// `None` if there was no space for them
    pub fn set_written(&mut self, number: u32, place: Option<Place>) {
        let entry = &mut self.entries[number as usize];
        if let Some(place) = place {
            entry.position = place.position;
            self.unload(number);
        } else if let Some(loaded) = self.loaded.get_mut(entry.loaded as usize) {
            loaded.is_being_written = false;
        }
        self.remove_owner(number);
    }

    pub fn use_file(&mut self, wake_at: usize, maximum_length: u32) {
        self.space = Space::new(maximum_length);
        self.wake_at = wake_at;
    }

    /// Places for the first ones of these lengths, see [`Space::take`]. None if the file is full.
    pub fn take_places(&mut self, lengths: impl Iterator<Item = usize> + Clone) -> Vec<Place> {
        let lengths = lengths.map(|length| u32::try_from(length).unwrap_or(u32::MAX));
        let Some((mut position, count)) = self.space.take(lengths.clone()) else { return Vec::new() };
        let places = lengths.take(count).map(|length| {
            let place = Place { position, length };
            position += length;
            place
        });
        places.collect()
    }

    /// If nothing is there after all
    pub fn give_place_back(&mut self, place: Place) {
        self.space.give_back(place.position, place.length);
    }

    pub fn set_wake_at(&mut self, bytes: usize) {
        self.wake_at = bytes;
    }

    #[cfg(test)]
    pub fn numbers(&self) -> usize {
        self.entries.len()
    }

    pub fn loaded_bytes(&self) -> usize {
        self.loaded_bytes
    }

    pub fn file_length(&self) -> u32 {
        self.space.file_length()
    }

    pub fn allow_file(&mut self, length: u64) {
        self.space.allow(length);
    }

    pub fn has_too_much_loaded(&self) -> bool {
        self.loaded_bytes > self.wake_at
    }

    /// Whether the thread of the file has something to do
    pub fn has_work(&self) -> bool {
        self.has_too_much_loaded() || self.space.is_worth_cutting()
    }

    /// The new length of the file if it should get smaller. Until then nothing must be written.
    pub fn cut_file(&mut self) -> Option<u32> {
        self.space.is_worth_cutting().then(|| self.space.cut())
    }

    pub fn add_owner(&mut self, number: u32) {
        self.entries[number as usize].owners += 1;
    }

    /// Returns the bytes if nobody has them anymore
    pub fn remove_owner(&mut self, number: u32) -> Option<Arc<[u8]>> {
        let entry = &mut self.entries[number as usize];
        entry.owners -= 1;
        if entry.owners > 0 {
            return None;
        }
        let Entry { content, position, length, .. } = *entry;
        let bytes = self.unload(number);
        if position != NOWHERE {
            self.space.give_back(position, length);
        }
        if let Ok(entry) = self.by_content.find_entry(content.0[0], |other| *other == number) {
            entry.remove();
        }
        self.forget_source(number);
        self.free.push(Reverse(number));
        self.shrink();
        bytes
    }

    fn entry(&self, number: u32) -> &Entry {
        &self.entries[number as usize]
    }

    fn forget_source(&mut self, number: u32) {
        let source = std::mem::replace(&mut self.entries[number as usize].source, SourceHash::NONE);
        if source == SourceHash::NONE {
            return;
        }
        if let Ok(entry) = self.by_source.find_entry(source.0[0], |other| *other == number) {
            entry.remove();
        }
    }

    /// Gives memory back after many players have left
    fn shrink(&mut self) {
        while self.entries.last().is_some_and(|entry| entry.owners == 0) {
            self.entries.pop();
        }
        let used = self.by_content.len().max(SMALL);
        let entries = &self.entries;
        if entries.capacity() > SMALL * 2 && entries.capacity() / 2 > entries.len() {
            let length = entries.len();
            self.free.retain(|Reverse(number)| (*number as usize) < length);
            self.free.shrink_to_fit();
            self.entries.shrink_to(length + length / 8);
        }
        let entries = &self.entries;
        if self.by_content.capacity() / 4 > used {
            self.by_content.shrink_to(used, |number| entries[*number as usize].content.0[0]);
        }
        if self.by_source.capacity() / 4 > used {
            self.by_source.shrink_to(used, |number| entries[*number as usize].source.0[0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    use super::*;

    fn add(table: &mut Table, bytes: &[u8]) -> u32 {
        table.add(ContentHash::of(bytes), bytes.into())
    }

    fn bytes(table: &mut Table, number: u32) -> Arc<[u8]> {
        let Found::Loaded(bytes) = table.read(number) else { panic!("{number} isn't in memory") };
        bytes
    }

    #[test]
    fn owners_get_what_they_have_stored() {
        let mut random = StdRng::seed_from_u64(1);
        let mut table = Table::default();
        let mut owners: Vec<(u32, u32)> = Vec::new();
        for round in 0..200_000 {
            // At first many come, later more leave
            if random.gen_bool(if round < 100_000 { 0.6 } else { 0.4 }) || owners.is_empty() {
                let content: u32 = random.gen_range(0..20_000);
                let bytes = content.to_le_bytes();
                let source = SourceHash::of(&[&bytes, b"source"]);
                let number = table.share_source(source).unwrap_or_else(|| add(&mut table, &bytes));
                if random.gen_bool(0.7) {
                    table.set_source(number, source);
                }
                owners.push((number, content));
            } else {
                let (number, content) = owners.swap_remove(random.gen_range(0..owners.len()));
                assert_eq!(*bytes(&mut table, number), content.to_le_bytes());
                table.remove_owner(number);
            }
        }
        let mut count = HashMap::<u32, u32>::new();
        for (number, content) in &owners {
            assert_eq!(*bytes(&mut table, *number), content.to_le_bytes());
            *count.entry(*number).or_default() += 1;
        }
        assert_eq!(table.by_content.len(), count.len());
        assert!(count.iter().all(|(number, owners)| table.entry(*number).owners == *owners));
        for (number, _) in owners {
            table.remove_owner(number);
        }
        assert_eq!((table.entries.len(), table.by_content.len(), table.by_source.len()), (0, 0, 0));
        assert_eq!((table.loaded.len(), table.loaded_bytes), (0, 0));
    }

    #[test]
    fn the_table_gets_smaller_when_players_leave() {
        let mut table = Table::default();
        let numbers: Vec<_> = (0..50_000u32).map(|content| add(&mut table, &content.to_le_bytes())).collect();
        assert!(table.entries.capacity() < 57_000);
        let (gone, kept) = numbers.split_at(49_000);
        gone.iter().for_each(|number| drop(table.remove_owner(*number)));
        // The last ones are still at the end. Whoever comes now gets the first places.
        assert_eq!(add(&mut table, b"new"), 0);
        assert_eq!(*bytes(&mut table, kept[0]), 49_000u32.to_le_bytes());
        kept.iter().for_each(|number| drop(table.remove_owner(*number)));
        assert_eq!(table.entries.len(), 1);
        assert!(table.entries.capacity() <= SMALL * 2 && table.free.is_empty());
        assert!(table.by_content.capacity() <= SMALL * 4);
        assert_eq!(add(&mut table, b"another"), 1);
    }

    #[test]
    fn only_the_last_source_is_remembered() {
        let mut table = Table::default();
        let [one, other] = [SourceHash([1, 1]), SourceHash([1, 2])];
        let number = add(&mut table, b"bytes");
        table.set_source(number, one);
        table.set_source(number, other);
        assert_eq!((table.share_source(one), table.share_source(other)), (None, Some(number)));
        // Two made different bytes from the same
        let second = add(&mut table, b"other bytes");
        table.set_source(second, other);
        assert_eq!(table.share_source(other), Some(number));
    }

    #[test]
    fn an_entry_is_small() {
        assert_eq!(size_of::<Entry>(), 48);
    }
}
