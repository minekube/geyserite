//! Bit array version definitions
//!
//! Ported from: org/geysermc/geyser/level/chunk/bitarray/BitArrayVersion.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/bitarray/BitArrayVersion.java

use super::{BitArray, PaddedBitArray, Pow2BitArray, SingletonBitArray};

/// Bit array versions for different bits-per-block configurations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitArrayVersion {
    /// 16 bits per entry, 2 entries per word
    V16,
    /// 8 bits per entry, 4 entries per word
    V8,
    /// 6 bits per entry, 5 entries per word (2 bit padding)
    V6,
    /// 5 bits per entry, 6 entries per word (2 bit padding)
    V5,
    /// 4 bits per entry, 8 entries per word
    V4,
    /// 3 bits per entry, 10 entries per word (2 bit padding)
    V3,
    /// 2 bits per entry, 16 entries per word
    V2,
    /// 1 bit per entry, 32 entries per word
    V1,
    /// 0 bits - singleton (all same value)
    V0,
}

impl BitArrayVersion {
    /// Get the number of bits per entry
    pub fn bits(&self) -> u8 {
        match self {
            Self::V16 => 16,
            Self::V8 => 8,
            Self::V6 => 6,
            Self::V5 => 5,
            Self::V4 => 4,
            Self::V3 => 3,
            Self::V2 => 2,
            Self::V1 => 1,
            Self::V0 => 0,
        }
    }

    /// Get the ID (same as bits)
    pub fn id(&self) -> u8 {
        self.bits()
    }

    /// Get entries per 32-bit word
    pub fn entries_per_word(&self) -> u8 {
        match self {
            Self::V16 => 2,
            Self::V8 => 4,
            Self::V6 => 5,
            Self::V5 => 6,
            Self::V4 => 8,
            Self::V3 => 10,
            Self::V2 => 16,
            Self::V1 => 32,
            Self::V0 => 0,
        }
    }

    /// Get maximum entry value
    pub fn max_entry_value(&self) -> u32 {
        if self.bits() == 0 {
            0
        } else {
            (1u32 << self.bits()) - 1
        }
    }

    /// Get the next larger version (for palette resize)
    pub fn next(&self) -> Option<Self> {
        match self {
            Self::V0 => Some(Self::V1),
            Self::V1 => Some(Self::V2),
            Self::V2 => Some(Self::V3),
            Self::V3 => Some(Self::V4),
            Self::V4 => Some(Self::V5),
            Self::V5 => Some(Self::V6),
            Self::V6 => Some(Self::V8),
            Self::V8 => Some(Self::V16),
            Self::V16 => None,
        }
    }

    /// Get version from bit count (for reading)
    pub fn from_bits(bits: u8) -> Option<Self> {
        match bits {
            16 => Some(Self::V16),
            8 => Some(Self::V8),
            6 => Some(Self::V6),
            5 => Some(Self::V5),
            4 => Some(Self::V4),
            3 => Some(Self::V3),
            2 => Some(Self::V2),
            1 => Some(Self::V1),
            0 => Some(Self::V0),
            _ => None,
        }
    }

    /// Get smallest version that can hold at least `bits` bits
    pub fn for_bits_ceil(bits: u8) -> Option<Self> {
        if bits == 0 {
            return Some(Self::V0);
        }
        if bits <= 1 {
            return Some(Self::V1);
        }
        if bits <= 2 {
            return Some(Self::V2);
        }
        if bits <= 3 {
            return Some(Self::V3);
        }
        if bits <= 4 {
            return Some(Self::V4);
        }
        if bits <= 5 {
            return Some(Self::V5);
        }
        if bits <= 6 {
            return Some(Self::V6);
        }
        if bits <= 8 {
            return Some(Self::V8);
        }
        if bits <= 16 {
            return Some(Self::V16);
        }
        None
    }

    /// Calculate number of words needed for given size
    pub fn words_needed(&self, size: usize) -> usize {
        if self.entries_per_word() == 0 {
            return 0;
        }
        (size + self.entries_per_word() as usize - 1) / self.entries_per_word() as usize
    }

    /// Create a new bit array with the given size
    pub fn create_array(&self, size: usize) -> BitArray {
        let words = vec![0u32; self.words_needed(size)];
        self.create_array_with_words(size, words)
    }

    /// Create a bit array from the value of every index, which has to fit. Much faster than to set
    /// one after the other.
    pub fn create_array_from(&self, size: usize, value: impl Fn(usize) -> u32) -> BitArray {
        let (bits, entries) = (u32::from(self.bits()), usize::from(self.entries_per_word()));
        let words = (0..self.words_needed(size)).map(|word| {
            let first = word * entries;
            let indexes = first..size.min(first + entries);
            // The first one is in the lowest bits
            indexes.rev().fold(0, |word, index| word << bits | value(index))
        });
        self.create_array_with_words(size, words.collect())
    }

    /// Create a new bit array with the given size and pre-existing words
    pub fn create_array_with_words(&self, size: usize, words: Vec<u32>) -> BitArray {
        match self {
            Self::V3 | Self::V5 | Self::V6 => {
                BitArray::Padded(PaddedBitArray::new(*self, size, words))
            }
            Self::V0 => {
                BitArray::Singleton(SingletonBitArray)
            }
            _ => {
                BitArray::Pow2(Pow2BitArray::new(*self, size, words))
            }
        }
    }

    /// Check if this version uses padding (non-power-of-2 bits)
    pub fn is_padded(&self) -> bool {
        matches!(self, Self::V3 | Self::V5 | Self::V6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrays_from_values_are_like_those_that_are_set() {
        for bits in 0..=16 {
            let Some(version) = BitArrayVersion::from_bits(bits) else { continue };
            let value = |index: usize| (index as u32).wrapping_mul(0x9E37_79B9) >> 7 & version.max_entry_value();
            let mut expected = version.create_array(4096);
            (0..4096).for_each(|index| expected.set(index, value(index)));
            let array = version.create_array_from(4096, value);
            assert_eq!(array.words(), expected.words(), "{version:?}");
            assert_eq!(array.version(), version);
        }
    }
}
