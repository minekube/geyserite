//! Padded bit array implementation
//!
//! Ported from: org/geysermc/geyser/level/chunk/bitarray/PaddedBitArray.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/bitarray/PaddedBitArray.java
//!
//! This implementation is used for bit widths that are NOT powers of 2 (3, 5, 6).
//! These require special handling due to padding bits.

use super::BitArrayVersion;

/// Padded bit array for non-power-of-2 bit widths
#[derive(Debug, Clone)]
pub struct PaddedBitArray {
    /// Storage words
    words: Vec<u32>,
    /// Version (determines bits per entry)
    version: BitArrayVersion,
    /// Number of entries
    size: usize,
}

impl PaddedBitArray {
    /// Create a new padded bit array
    pub fn new(version: BitArrayVersion, size: usize, words: Vec<u32>) -> Self {
        let expected_words = version.words_needed(size);
        assert_eq!(
            words.len(),
            expected_words,
            "Invalid word count: got {} but expected {}",
            words.len(),
            expected_words
        );

        Self {
            words,
            version,
            size,
        }
    }

    pub fn set(&mut self, index: usize, value: u32) {
        assert!(index < self.size, "Index {} out of bounds (size {})", index, self.size);
        assert!(
            value <= self.version.max_entry_value(),
            "Value {} exceeds max {}",
            value,
            self.version.max_entry_value()
        );

        let bits = self.version.bits() as usize;
        let entries_per_word = self.version.entries_per_word() as usize;

        let array_index = index / entries_per_word;
        let offset = (index % entries_per_word) * bits;

        let mask = self.version.max_entry_value();
        self.words[array_index] = (self.words[array_index] & !(mask << offset)) | ((value & mask) << offset);
    }

    pub fn get(&self, index: usize) -> u32 {
        assert!(index < self.size, "Index {} out of bounds (size {})", index, self.size);

        let bits = self.version.bits() as usize;
        let entries_per_word = self.version.entries_per_word() as usize;

        let array_index = index / entries_per_word;
        let offset = (index % entries_per_word) * bits;

        (self.words[array_index] >> offset) & self.version.max_entry_value()
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn words(&self) -> &[u32] {
        &self.words
    }

    pub fn version(&self) -> BitArrayVersion {
        self.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_padded_bit_array_v3() {
        // V3: 3 bits, 10 entries per word
        let mut array = PaddedBitArray::new(BitArrayVersion::V3, 4096, vec![0; 410]);

        array.set(0, 7); // Max value for 3 bits
        array.set(1, 5);
        array.set(9, 3); // Last entry in first word
        array.set(10, 1); // First entry in second word

        assert_eq!(array.get(0), 7);
        assert_eq!(array.get(1), 5);
        assert_eq!(array.get(9), 3);
        assert_eq!(array.get(10), 1);
    }
}
