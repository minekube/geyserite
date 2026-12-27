//! Which parts of the file are free
//!
//! Only whole pages that nobody uses are written. If something else was on them, the system would
//! have to read them first, which takes much longer than the writing itself on a slow disk.
//!
//! No Java counterpart: there every player has a copy in memory.

use std::collections::{BTreeMap, BTreeSet};

pub(super) const PAGE: u32 = 4096;
/// Shorter ends of the file aren't worth to be cut off
const WORTH_CUTTING: u32 = 4 * 1024 * 1024;
/// As long as there are no free parts of this length, the file gets longer instead, as the disk
/// needs more time for many short parts
const WORTH_FILLING: u32 = 16 * PAGE;

#[derive(Debug)]
pub(super) struct Space {
    /// The length of each free part by its start. Two of them never touch.
    lengths: BTreeMap<u32, u32>,
    /// The same parts, as the length of their whole pages and the start. Only the ones that have any.
    by_pages: BTreeSet<(u32, u32)>,
    /// How much is free before the end
    free: u32,
    /// Nothing is used from here on
    end: u32,
    file_length: u32,
    maximum: u32,
    /// How long the file may get with what is free on the disk
    allowed: u32,
}

/// The length of the whole pages in this part of the file
fn whole_pages(start: u32, length: u32) -> u32 {
    (start + length).saturating_sub(start.next_multiple_of(PAGE)) / PAGE * PAGE
}

impl Space {
    pub fn new(maximum: u32) -> Self {
        // The end of the last page is a number as well
        let maximum = maximum / PAGE * PAGE;
        let allowed = maximum;
        Self { lengths: BTreeMap::new(), by_pages: BTreeSet::new(), free: 0, end: 0, file_length: 0, maximum, allowed }
    }

    /// Tells how long the file may get. What is behind that stays.
    pub fn allow(&mut self, length: u64) {
        self.allowed = u32::try_from(length).unwrap_or(u32::MAX).min(self.maximum) / PAGE * PAGE;
    }

    /// Takes a part for as many of these lengths as fit there, one after the other. It starts with a
    /// page, and nobody uses the rest of its last page before it was written. Returns the start and
    /// how many fit. `None` if the file would get too large.
    pub fn take(&mut self, lengths: impl Iterator<Item = u32> + Clone) -> Option<(u32, usize)> {
        let longest = self.by_pages.last().map(|&(room, start)| (start.next_multiple_of(PAGE), room));
        let end = self.end.next_multiple_of(PAGE);
        let at_end = (end, self.allowed.saturating_sub(end));
        let is_worth_filling = longest.is_some_and(|(_, room)| room >= WORTH_FILLING) || self.free > self.end / 2;
        let parts = if is_worth_filling { [longest, Some(at_end)] } else { [Some(at_end), longest] };
        parts.into_iter().flatten().find_map(|(start, room)| {
            let mut length = 0;
            let mut count = 0;
            for next in lengths.clone() {
                if next > room - length {
                    break;
                }
                length += next;
                count += 1;
            }
            (count > 0).then(|| {
                self.use_part(start, length);
                (start, count)
            })
        })
    }

    fn use_part(&mut self, start: u32, length: u32) {
        if start >= self.end {
            if start > self.end {
                self.insert(self.end, start - self.end);
            }
            self.end = start + length;
            self.file_length = self.file_length.max(self.end.next_multiple_of(PAGE));
            return;
        }
        let Some((&before, &free)) = self.lengths.range(..=start).next_back() else { return };
        self.remove(before, free);
        if start > before {
            self.insert(before, start - before);
        }
        let after = before + free - (start + length);
        if after > 0 {
            self.insert(start + length, after);
        }
    }

    pub fn give_back(&mut self, mut start: u32, mut length: u32) {
        if let Some((&before, &free)) = self.lengths.range(..start).next_back() {
            if before + free == start {
                self.remove(before, free);
                start = before;
                length += free;
            }
        }
        if let Some(&free) = self.lengths.get(&(start + length)) {
            self.remove(start + length, free);
            length += free;
        }
        if start + length == self.end {
            self.end = start;
        } else {
            self.insert(start, length);
        }
    }

    pub fn is_worth_cutting(&self) -> bool {
        self.file_length - self.end >= WORTH_CUTTING
    }

    /// The length that the file gets now
    pub fn cut(&mut self) -> u32 {
        self.file_length = self.end.next_multiple_of(PAGE);
        self.file_length
    }

    pub fn file_length(&self) -> u32 {
        self.file_length
    }

    fn insert(&mut self, start: u32, length: u32) {
        self.lengths.insert(start, length);
        self.free += length;
        let pages = whole_pages(start, length);
        if pages > 0 {
            self.by_pages.insert((pages, start));
        }
    }

    fn remove(&mut self, start: u32, length: u32) {
        self.lengths.remove(&start);
        self.free -= length;
        self.by_pages.remove(&(whole_pages(start, length), start));
    }
}

#[cfg(test)]
mod tests {
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    use super::*;

    fn take(space: &mut Space, lengths: &[u32]) -> Option<(u32, usize)> {
        space.take(lengths.iter().copied())
    }

    #[test]
    fn every_part_starts_with_a_page() {
        let mut space = Space::new(5 * PAGE + 1);
        assert_eq!(take(&mut space, &[100, 200, 300]), Some((0, 3)));
        assert_eq!(take(&mut space, &[PAGE + 1]), Some((PAGE, 1)));
        assert_eq!((space.end, space.file_length()), (2 * PAGE + 1, 3 * PAGE));
        // Only the first two fit, and nothing after them
        assert_eq!(take(&mut space, &[PAGE, PAGE - 1, 2]), Some((3 * PAGE, 2)));
        assert_eq!(take(&mut space, &[1]), None);
    }

    #[test]
    fn parts_that_touch_become_one() {
        let mut space = Space::new(4 * PAGE);
        assert_eq!(take(&mut space, &[PAGE / 2, PAGE, PAGE, PAGE / 2, PAGE]), Some((0, 5)));
        // Half of two pages is still used
        space.give_back(PAGE / 2, PAGE);
        assert_eq!(take(&mut space, &[1]), None);
        space.give_back(PAGE * 3 / 2, PAGE);
        assert_eq!(space.lengths, BTreeMap::from([(PAGE / 2, 2 * PAGE)]));
        assert_eq!(take(&mut space, &[PAGE + 1]), None);
        assert_eq!(take(&mut space, &[10, 20]), Some((PAGE, 2)));
        assert_eq!(space.lengths, BTreeMap::from([(PAGE / 2, PAGE / 2), (PAGE + 30, PAGE * 3 / 2 - 30)]));
        space.give_back(PAGE, 10);
        space.give_back(PAGE + 10, 20);
        space.give_back(0, PAGE / 2);
        space.give_back(PAGE * 5 / 2, PAGE / 2);
        space.give_back(3 * PAGE, PAGE);
        assert_eq!((space.end, space.free, space.lengths.len(), space.by_pages.len()), (0, 0, 0, 0));
    }

    #[test]
    fn short_parts_are_filled_when_there_are_many() {
        let mut space = Space::new(u32::MAX);
        take(&mut space, &[PAGE; 100]).unwrap();
        for page in (0..100).step_by(2) {
            space.give_back(page * PAGE, PAGE);
        }
        assert_eq!(take(&mut space, &[PAGE]), Some((100 * PAGE, 1)));
        space.give_back(PAGE, PAGE);
        space.give_back(5 * PAGE, PAGE);
        assert_eq!(take(&mut space, &[PAGE; 9]), Some((4 * PAGE, 3)));
        // A long one always
        let mut space = Space::new(u32::MAX);
        take(&mut space, &[PAGE; 100]).unwrap();
        space.give_back(PAGE, WORTH_FILLING);
        assert_eq!(take(&mut space, &[PAGE]), Some((PAGE, 1)));
    }

    #[test]
    fn the_file_gets_shorter_when_its_end_is_free() {
        let mut space = Space::new(u32::MAX);
        let (start, count) = take(&mut space, &[1000, WORTH_CUTTING]).unwrap();
        assert_eq!((start, count, space.is_worth_cutting()), (0, 2, false));
        space.give_back(1000, WORTH_CUTTING);
        assert!(space.is_worth_cutting());
        assert_eq!((space.cut(), space.file_length()), (PAGE, PAGE));
        assert!(!space.is_worth_cutting());
    }

    /// Players walk around for a long time: as many chunks come as go, each with another size
    #[test]
    fn the_file_does_not_grow_while_players_walk() {
        const CHUNKS: usize = 5000;
        const BATCH: usize = 200;
        let mut random = StdRng::seed_from_u64(1);
        let mut space = Space::new(u32::MAX);
        let mut used: Vec<(u32, u32)> = Vec::new();
        let mut parts = 0;
        let mut add = |space: &mut Space, used: &mut Vec<(u32, u32)>, count: usize| {
            let mut lengths: &[u32] = &(0..count).map(|_| random.gen_range(1500..3900)).collect::<Vec<_>>();
            while !lengths.is_empty() {
                let (mut start, count) = space.take(lengths.iter().copied()).unwrap();
                assert_eq!(start % PAGE, 0);
                // Nobody else is on the last page either
                let length: u32 = lengths[..count].iter().sum();
                let page_end = (start + length).next_multiple_of(PAGE);
                assert!(
                    start + length == space.end
                        || page_end == start + length
                        || space.lengths[&(start + length)] >= page_end - start - length
                );
                for length in &lengths[..count] {
                    used.push((start, *length));
                    start += length;
                }
                lengths = &lengths[count..];
                parts += 1;
            }
        };
        add(&mut space, &mut used, CHUNKS);
        let mut random = StdRng::seed_from_u64(2);
        for _ in 0..CHUNKS * 40 / BATCH {
            for _ in 0..BATCH {
                let (start, length) = used.swap_remove(random.gen_range(0..used.len()));
                space.give_back(start, length);
            }
            add(&mut space, &mut used, BATCH);
        }
        // Nothing is used twice
        used.sort_unstable();
        assert!(used.windows(2).all(|pair| pair[0].0 + pair[0].1 <= pair[1].0));
        let bytes: u32 = used.iter().map(|(_, length)| length).sum();
        assert_eq!((bytes + space.free, space.lengths.values().sum::<u32>()), (space.end, space.free));
        println!("{} holes, file {} for {bytes}, {parts} parts", space.lengths.len(), space.file_length());
        assert!(space.file_length() < bytes / 10 * 23, "{} for {bytes}", space.file_length());

        used.drain(..).for_each(|(start, length)| space.give_back(start, length));
        assert_eq!((space.end, space.free, space.lengths.len(), space.by_pages.len()), (0, 0, 0, 0));
    }
}
