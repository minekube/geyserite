//! A queue of bits
//!
//! Ported from: org/cloudburstmc/netty/util/BitQueue.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-raknet/src/main/java/org/cloudburstmc/netty/util/BitQueue.java

use std::collections::VecDeque;

#[derive(Debug, Default)]
pub(crate) struct BitQueue {
    words: VecDeque<u64>,
    /// Bits of the first word that are gone already, less than 64
    gone: usize,
    len: usize,
}

impl BitQueue {
    fn end(&self) -> usize {
        self.gone + self.len
    }

    pub fn get(&self, index: usize) -> Option<bool> {
        let bit = self.gone + index;
        (index < self.len).then(|| self.words[bit / 64] >> (bit % 64) & 1 == 1)
    }

    /// Nothing happens if there is no such bit.
    pub fn set(&mut self, index: usize, value: bool) {
        if index < self.len {
            let bit = self.gone + index;
            let word = &mut self.words[bit / 64];
            *word = *word & !(1 << (bit % 64)) | u64::from(value) << (bit % 64);
        }
    }

    /// Adds bits that are set until there are so many. Never makes it shorter.
    pub fn fill_to(&mut self, len: usize) {
        if len <= self.len {
            return;
        }
        let before = self.end();
        self.len = len;
        let words = self.end().div_ceil(64);
        self.words.reserve_exact(words - self.words.len());
        self.words.resize(words, u64::MAX);
        if before % 64 != 0 {
            // What was behind the end of this word can be anything
            self.words[before / 64] |= u64::MAX << (before % 64);
        }
    }

    /// Once nothing is left it needs no memory either.
    pub fn pop_front(&mut self) -> Option<bool> {
        let first = self.get(0)?;
        self.gone += 1;
        self.len -= 1;
        if self.len == 0 {
            *self = Self::default();
        } else if self.gone == 64 {
            self.words.pop_front();
            self.gone = 0;
        }
        Some(first)
    }

    /// How much memory the bits need
    pub fn size(&self) -> usize {
        self.words.capacity() * size_of::<u64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_does_the_same_as_a_queue_of_booleans() {
        let (mut bits, mut expected) = (BitQueue::default(), VecDeque::new());
        let mut random = 1u64;
        for _ in 0..200_000 {
            random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let (action, index) = (random >> 60, (random >> 40) as usize % 300);
            match action {
                0 => {
                    bits.fill_to(index);
                    if index > expected.len() {
                        expected.resize(index, true);
                    }
                }
                1..=6 => {
                    bits.set(index, action % 2 == 0);
                    if let Some(bit) = expected.get_mut(index) {
                        *bit = action % 2 == 0;
                    }
                }
                _ => assert_eq!(bits.pop_front(), expected.pop_front()),
            }
            assert_eq!(
                (bits.get(index), bits.get(0), bits.len),
                (expected.get(index).copied(), expected.front().copied(), expected.len())
            );
        }
    }

    #[test]
    fn as_many_as_a_peer_can_miss_need_4_kib() {
        let mut bits = BitQueue::default();
        bits.fill_to(32_768);
        assert_eq!(bits.size(), 4096);
        while bits.pop_front().is_some() {}
        assert_eq!(bits.size(), 0);
    }
}
