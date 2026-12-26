//! Bit storage for chunk data (Java Edition format)
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/BitStorage.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/BitStorage.java
//!
//! This uses Java's long-based packed array format, different from Bedrock's word-based format.

/// Java-format bit storage using 64-bit longs. There are thousands of them for every player, so it
/// has no more than it needs. Java also keeps what is calculated here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BitStorage {
    data: Box<[i64]>,
    size: u16,
    bits_per_entry: u8,
}

impl BitStorage {
    /// Create a new empty bit storage
    pub fn new(bits_per_entry: u8, size: usize) -> Self {
        Self::with_data(bits_per_entry, size, Vec::new())
    }

    /// Create bit storage with existing data (panics if bits_per_entry invalid)
    pub fn with_data(bits_per_entry: u8, size: usize, mut data: Vec<i64>) -> Self {
        assert!(
            (1..=32).contains(&bits_per_entry),
            "bitsPerEntry must be between 1 and 32, got {bits_per_entry}"
        );
        // Some servers send another length (like Hypixel fix)
        data.resize(size.div_ceil(64 / usize::from(bits_per_entry)), 0);
        let size = u16::try_from(size).expect("a section has 4096 blocks");
        Self { data: data.into(), size, bits_per_entry }
    }

    /// Creates a storage with these values, which have to fit
    pub fn from_values(bits_per_entry: u8, values: &[u16]) -> Self {
        let cells = values.chunks(64 / usize::from(bits_per_entry)).map(|values| {
            values.iter().rev().fold(0, |cell, value| cell << bits_per_entry | i64::from(*value))
        });
        Self::with_data(bits_per_entry, values.len(), cells.collect())
    }

    /// Get value at index
    pub fn get(&self, index: usize) -> i32 {
        let (cell, bit) = self.position(index);
        ((self.data[cell] >> bit) & self.max_value()) as i32
    }

    /// Set value at index
    pub fn set(&mut self, index: usize, value: i32) {
        let max_value = self.max_value();
        assert!((0..=max_value).contains(&i64::from(value)), "Value out of range");
        let (cell, bit) = self.position(index);
        self.data[cell] = (self.data[cell] & !(max_value << bit)) | (i64::from(value) << bit);
    }

    /// Writes all values into the slice, which has their number. Much faster than one by one.
    pub fn copy_to(&self, values: &mut [i32]) {
        assert_eq!(values.len(), self.size());
        let (bits, max_value) = (self.bits_per_entry, self.max_value());
        for (values, cell) in values.chunks_mut(64 / usize::from(bits)).zip(&self.data) {
            let mut cell = *cell as u64;
            for value in values {
                *value = (cell & max_value as u64) as i32;
                cell >>= bits;
            }
        }
    }

    /// Get bits per entry
    pub fn bits_per_entry(&self) -> u8 {
        self.bits_per_entry
    }

    /// Get size (number of entries)
    pub fn size(&self) -> usize {
        self.size.into()
    }

    /// Get underlying data
    pub fn data(&self) -> &[i64] {
        &self.data
    }

    fn max_value(&self) -> i64 {
        (1 << self.bits_per_entry) - 1
    }

    /// The long that contains the value, and the bit where it starts
    fn position(&self, index: usize) -> (usize, usize) {
        assert!(index < self.size(), "Index out of bounds");
        let bits = usize::from(self.bits_per_entry);
        let values_per_long = 64 / bits;
        (index / values_per_long, index % values_per_long * bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_of_every_size_are_kept() {
        for bits in 1..=32 {
            let mut storage = BitStorage::new(bits, 4096);
            let value = |index: usize| ((index as u64).wrapping_mul(0x9E37_79B9) & ((1 << bits) - 1).min(0x7FFF_FFFF)) as i32;
            for index in 0..4096 {
                storage.set(index, value(index));
            }
            assert!((0..4096).all(|index| storage.get(index) == value(index)), "{bits} bits");
            let mut values = vec![0; 4096];
            storage.copy_to(&mut values);
            let numbers: Vec<_> = values.iter().map(|value| *value as u16).collect();
            assert!(bits > 16 || BitStorage::from_values(bits, &numbers) == storage, "{bits} bits");
            assert!(values.into_iter().eq((0..4096).map(value)), "{bits} bits");
        }
    }

    #[test]
    fn the_first_value_is_in_the_lowest_bits() {
        let mut storage = BitStorage::new(5, 4096);
        storage.set(1, 3);
        // 12 values fit into a long, 4 bits stay empty
        storage.set(12, 1);
        assert_eq!(storage.data()[..2], [3 << 5, 1]);
        assert_eq!(storage.data().len(), 4096_usize.div_ceil(12));
    }

    #[test]
    fn missing_data_is_zero() {
        let storage = BitStorage::with_data(4, 4096, vec![0x21]);
        assert_eq!([0, 1, 2, 4095].map(|index| storage.get(index)), [1, 2, 0, 0]);
    }
}
