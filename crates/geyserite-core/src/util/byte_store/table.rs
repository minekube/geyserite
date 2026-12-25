//! What is known about all stored bytes

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

use hashbrown::HashTable;

use super::{ContentHash, SourceHash};

/// Tables of up to this size aren't made smaller
const SMALL: usize = 1024;

#[derive(Default)]
pub(super) struct Table {
    entries: Vec<Entry>,
    /// The numbers that aren't used, also the ones from the end that don't exist anymore. The
    /// smallest is used next, so that the end becomes free.
    free: BinaryHeap<Reverse<u32>>,
    by_content: HashTable<u32>,
    by_source: HashTable<u32>,
}

struct Entry {
    content: ContentHash,
    source: SourceHash,
    /// 0 if the entry isn't used
    owners: u32,
    bytes: Arc<[u8]>,
}

impl Table {
    /// Makes the caller an owner of these bytes if they are stored
    pub fn share(&mut self, content: ContentHash) -> Option<u32> {
        let number = *self.by_content.find(content.0[0], |number| self.entry(*number).content == content)?;
        self.add_owner(number);
        Some(number)
    }

    pub fn share_source(&mut self, source: SourceHash) -> Option<u32> {
        let number = *self.by_source.find(source.0, |number| self.entry(*number).source == source)?;
        self.add_owner(number);
        Some(number)
    }

    /// Makes the caller the first owner, or one more if somebody else was faster
    pub fn add(&mut self, content: ContentHash, bytes: Arc<[u8]>) -> u32 {
        if let Some(number) = self.share(content) {
            return number;
        }
        let entry = Entry { content, source: SourceHash::NONE, owners: 1, bytes };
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
        number
    }

    pub fn set_source(&mut self, number: u32, source: SourceHash) {
        self.forget_source(number);
        // Somebody else may have made the same from it at the same time
        if self.by_source.find(source.0, |other| self.entry(*other).source == source).is_none() {
            self.entries[number as usize].source = source;
            let entries = &self.entries;
            self.by_source.insert_unique(source.0, number, |number| entries[*number as usize].source.0);
        }
    }

    pub fn bytes(&self, number: u32) -> Arc<[u8]> {
        self.entry(number).bytes.clone()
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
        let bytes = std::mem::take(&mut entry.bytes);
        let content = entry.content;
        if let Ok(entry) = self.by_content.find_entry(content.0[0], |other| *other == number) {
            entry.remove();
        }
        self.forget_source(number);
        self.free.push(Reverse(number));
        self.shrink();
        Some(bytes)
    }

    fn entry(&self, number: u32) -> &Entry {
        &self.entries[number as usize]
    }

    fn forget_source(&mut self, number: u32) {
        let source = std::mem::replace(&mut self.entries[number as usize].source, SourceHash::NONE);
        if source == SourceHash::NONE {
            return;
        }
        if let Ok(entry) = self.by_source.find_entry(source.0, |other| *other == number) {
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
            self.by_source.shrink_to(used, |number| entries[*number as usize].source.0);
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
                assert_eq!(*table.bytes(number), content.to_le_bytes());
                table.remove_owner(number);
            }
        }
        let mut count = HashMap::<u32, u32>::new();
        for (number, content) in &owners {
            assert_eq!(*table.bytes(*number), content.to_le_bytes());
            *count.entry(*number).or_default() += 1;
        }
        assert_eq!(table.by_content.len(), count.len());
        assert!(count.iter().all(|(number, owners)| table.entry(*number).owners == *owners));
        for (number, _) in owners {
            table.remove_owner(number);
        }
        assert_eq!((table.entries.len(), table.by_content.len(), table.by_source.len()), (0, 0, 0));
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
        assert_eq!(*table.bytes(kept[0]), 49_000u32.to_le_bytes());
        kept.iter().for_each(|number| drop(table.remove_owner(*number)));
        assert_eq!(table.entries.len(), 1);
        assert!(table.entries.capacity() <= SMALL * 2 && table.free.is_empty());
        assert!(table.by_content.capacity() <= SMALL * 4);
        assert_eq!(add(&mut table, b"another"), 1);
    }

    #[test]
    fn only_the_last_source_is_remembered() {
        let mut table = Table::default();
        let [one, other] = [SourceHash(1), SourceHash(2)];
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
