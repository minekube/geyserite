//! Power-of-2 bit array implementation
//!
//! Ported from: org/geysermc/geyser/level/chunk/bitarray/Pow2BitArray.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/bitarray/Pow2BitArray.java
//!
//! This implementation is used for bit widths that are powers of 2 (1, 2, 4, 8, 16).
//! These can use efficient bitwise operations.

use super::BitArrayVersion;

/// Power-of-2 bit array for efficient block storage
#[derive(Debug, Clone)]
pub struct Pow2BitArray {
    /// Storage words
    words: Vec<u32>,
    /// Version (determines bits per entry)
    version: BitArrayVersion,
    /// Number of entries
    size: usize,
}

impl Pow2BitArray {
    /// Create a new power-of-2 bit array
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
        let bit_index = index * bits;
        let array_index = bit_index >> 5; // Divide by 32
        let offset = bit_index & 31; // Mod 32

        let mask = self.version.max_entry_value();
        self.words[array_index] = (self.words[array_index] & !(mask << offset)) | ((value & mask) << offset);
    }

    pub fn get(&self, index: usize) -> u32 {
        assert!(index < self.size, "Index {} out of bounds (size {})", index, self.size);

        let bits = self.version.bits() as usize;
        let bit_index = index * bits;
        let array_index = bit_index >> 5;
        let offset = bit_index & 31;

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
    fn test_pow2_bit_array_v2() {
        let mut array = Pow2BitArray::new(BitArrayVersion::V2, 4096, vec![0; 256]);

        // Set some values
        array.set(0, 0);
        array.set(1, 1);
        array.set(2, 2);
        array.set(3, 3);

        // Verify
        assert_eq!(array.get(0), 0);
        assert_eq!(array.get(1), 1);
        assert_eq!(array.get(2), 2);
        assert_eq!(array.get(3), 3);
    }

    #[test]
    fn test_pow2_bit_array_v4() {
        let mut array = Pow2BitArray::new(BitArrayVersion::V4, 4096, vec![0; 512]);

        // Set values at boundaries
        array.set(0, 15);
        array.set(7, 7);
        array.set(8, 8);

        assert_eq!(array.get(0), 15);
        assert_eq!(array.get(7), 7);
        assert_eq!(array.get(8), 8);
    }
}
