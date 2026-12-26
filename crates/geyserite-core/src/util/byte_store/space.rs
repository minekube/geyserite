//! Which parts of the file are free

use std::collections::{BTreeMap, BTreeSet};

/// Shorter ends of the file aren't worth to be cut off
const WORTH_CUTTING: u32 = 4 * 1024 * 1024;

#[derive(Debug)]
pub(super) struct Space {
    /// The length of each free part by its start. Two of them never touch.
    lengths: BTreeMap<u32, u32>,
    /// The same parts, as length and start
    by_length: BTreeSet<(u32, u32)>,
    /// Nothing is used from here on
    end: u32,
    file_length: u32,
    maximum: u32,
    /// How long the file may get with what is free on the disk
    allowed: u32,
}

impl Space {
    pub fn new(maximum: u32) -> Self {
        Self { lengths: BTreeMap::new(), by_length: BTreeSet::new(), end: 0, file_length: 0, maximum, allowed: maximum }
    }

    /// Tells how long the file may get. What is behind that stays.
    pub fn allow(&mut self, length: u64) {
        self.allowed = u32::try_from(length).unwrap_or(u32::MAX).min(self.maximum);
    }

    /// The start of a part that is used from now on: the smallest one that is large enough, or the
    /// end of the file. `None` if the file would get too large.
    pub fn take(&mut self, length: u32) -> Option<u32> {
        if let Some(&(free, start)) = self.by_length.range((length, 0)..).next() {
            self.remove(start, free);
            if free > length {
                self.insert(start + length, free - length);
            }
            return Some(start);
        }
        let start = self.end;
        self.end = start.checked_add(length).filter(|end| *end <= self.allowed)?;
        self.file_length = self.file_length.max(self.end);
        Some(start)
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
        self.file_length = self.end;
        self.end
    }

    pub fn file_length(&self) -> u32 {
        self.file_length
    }

    fn insert(&mut self, start: u32, length: u32) {
        self.lengths.insert(start, length);
        self.by_length.insert((length, start));
    }

    fn remove(&mut self, start: u32, length: u32) {
        self.lengths.remove(&start);
        self.by_length.remove(&(length, start));
    }
}

#[cfg(test)]
mod tests {
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    use super::*;

    #[test]
    fn parts_that_touch_become_one() {
        let mut space = Space::new(1000);
        let [first, second, third, last] = [100, 200, 300, 400].map(|length| space.take(length).unwrap());
        assert_eq!([first, second, third, last], [0, 100, 300, 600]);
        assert_eq!(space.take(1), None);
        space.give_back(first, 100);
        space.give_back(third, 300);
        assert_eq!(space.take(301), None);
        space.give_back(second, 200);
        assert_eq!(space.lengths, BTreeMap::from([(0, 600)]));
        assert_eq!(space.take(600), Some(0));
    }

    #[test]
    fn the_smallest_part_that_fits_is_used() {
        let mut space = Space::new(1000);
        let parts = [50, 1, 30, 1, 40, 1].map(|length| (space.take(length).unwrap(), length));
        parts.iter().step_by(2).for_each(|(start, length)| space.give_back(*start, *length));
        assert_eq!(space.take(35), Some(parts[4].0));
        assert_eq!(space.take(5), Some(parts[4].0 + 35));
        assert_eq!(space.take(30), Some(parts[2].0));
    }

    #[test]
    fn the_file_gets_shorter_when_its_end_is_free() {
        let mut space = Space::new(u32::MAX);
        let kept = space.take(1000).unwrap();
        let large = space.take(WORTH_CUTTING).unwrap();
        assert!(!space.is_worth_cutting());
        space.give_back(large, WORTH_CUTTING);
        assert!(space.is_worth_cutting());
        assert_eq!((kept, space.cut(), space.file_length()), (0, 1000, 1000));
        assert!(!space.is_worth_cutting());
    }

    /// Players walk around for a long time: as many chunks come as go, each with another size
    #[test]
    fn the_file_does_not_grow_while_players_walk() {
        const CHUNKS: usize = 5000;
        let mut random = StdRng::seed_from_u64(1);
        let mut space = Space::new(u32::MAX);
        let mut used = Vec::new();
        let mut take = |space: &mut Space| {
            let length = random.gen_range(1500..3900);
            (space.take(length).unwrap(), length)
        };
        used.resize_with(CHUNKS, || take(&mut space));
        let mut random = StdRng::seed_from_u64(2);
        for _ in 0..CHUNKS * 40 {
            let (start, length) = used.swap_remove(random.gen_range(0..CHUNKS));
            space.give_back(start, length);
            used.push(take(&mut space));
        }
        // Nothing is used twice
        used.sort_unstable();
        assert!(used.windows(2).all(|pair| pair[0].0 + pair[0].1 <= pair[1].0));
        let bytes: u32 = used.iter().map(|(_, length)| length).sum();
        let free: u32 = space.lengths.values().sum();
        assert_eq!(bytes + free, space.end);
        println!("{} holes, file {} for {bytes}", space.lengths.len(), space.file_length());
        assert!(space.file_length() < bytes / 10 * 13, "{} for {bytes}", space.file_length());

        used.drain(..).for_each(|(start, length)| space.give_back(start, length));
        assert_eq!((space.end, space.lengths.len(), space.by_length.len()), (0, 0, 0));
    }
}
