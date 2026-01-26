//! Bit storage for chunk data (Java Edition format)
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/BitStorage.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/BitStorage.java
//!
//! This uses Java's long-based packed array format, different from Bedrock's word-based format.

/// Magic values for fast division by values_per_long
const MAGIC_VALUES: [i32; 192] = [
    -1, -1, 0, i32::MIN, 0, 0, 1431655765, 1431655765, 0, i32::MIN,
    0, 1, 858993459, 858993459, 0, 715827882, 715827882, 0, 613566756, 613566756,
    0, i32::MIN, 0, 2, 477218588, 477218588, 0, 429496729, 429496729, 0,
    390451572, 390451572, 0, 357913941, 357913941, 0, 330382099, 330382099, 0, 306783378,
    306783378, 0, 286331153, 286331153, 0, i32::MIN, 0, 3, 252645135, 252645135,
    0, 238609294, 238609294, 0, 226050910, 226050910, 0, 214748364, 214748364, 0,
    204522252, 204522252, 0, 195225786, 195225786, 0, 186737708, 186737708, 0, 178956970,
    178956970, 0, 171798691, 171798691, 0, 165191049, 165191049, 0, 159072862, 159072862,
    0, 153391689, 153391689, 0, 148102320, 148102320, 0, 143165576, 143165576, 0,
    138547332, 138547332, 0, i32::MIN, 0, 4, 130150524, 130150524, 0, 126322567,
    126322567, 0, 122713351, 122713351, 0, 119304647, 119304647, 0, 116080197, 116080197,
    0, 113025455, 113025455, 0, 110127366, 110127366, 0, 107374182, 107374182, 0,
    104755299, 104755299, 0, 102261126, 102261126, 0, 99882960, 99882960, 0, 97612893,
    97612893, 0, 95443717, 95443717, 0, 93368854, 93368854, 0, 91382282, 91382282,
    0, 89478485, 89478485, 0, 87652393, 87652393, 0, 85899345, 85899345, 0,
    84215045, 84215045, 0, 82595524, 82595524, 0, 81037118, 81037118, 0, 79536431,
    79536431, 0, 78090314, 78090314, 0, 76695844, 76695844, 0, 75350303, 75350303,
    0, 74051160, 74051160, 0, 72796055, 72796055, 0, 71582788, 71582788, 0,
    70409299, 70409299, 0, 69273666, 69273666, 0, 68174084, 68174084, 0, i32::MIN,
    0, 5,
];

/// Java-format bit storage using 64-bit longs
#[derive(Debug, Clone)]
pub struct BitStorage {
    data: Vec<i64>,
    bits_per_entry: u8,
    size: usize,
    max_value: i64,
    values_per_long: usize,
    divide_multiply: i64,
    divide_add: i64,
    divide_shift: i32,
}

impl BitStorage {
    /// Create a new empty bit storage
    pub fn new(bits_per_entry: u8, size: usize) -> Self {
        Self::with_data(bits_per_entry, size, None)
    }

    /// Create bit storage with existing data
    ///
    /// Returns None if bits_per_entry is invalid (not in 1..=32 range).
    /// This can happen when parsing corrupt chunk data.
    pub fn try_with_data(bits_per_entry: u8, size: usize, data: Option<Vec<i64>>) -> Option<Self> {
        if !(1..=32).contains(&bits_per_entry) {
            tracing::warn!(
                "Invalid bitsPerEntry {} (must be 1-32), returning None",
                bits_per_entry
            );
            return None;
        }
        Some(Self::with_data_unchecked(bits_per_entry, size, data))
    }

    /// Create bit storage with existing data (panics if bits_per_entry invalid)
    pub fn with_data(bits_per_entry: u8, size: usize, data: Option<Vec<i64>>) -> Self {
        if !(1..=32).contains(&bits_per_entry) {
            panic!("bitsPerEntry must be between 1 and 32, got {}", bits_per_entry);
        }
        Self::with_data_unchecked(bits_per_entry, size, data)
    }

    /// Internal: Create bit storage without checking bits_per_entry
    fn with_data_unchecked(bits_per_entry: u8, size: usize, data: Option<Vec<i64>>) -> Self {

        let max_value = (1i64 << bits_per_entry) - 1;
        let values_per_long = 64 / bits_per_entry as usize;
        let expected_length = size.div_ceil(values_per_long);

        let data = match data {
            Some(mut d) => {
                // Resize if needed (like Hypixel fix)
                if d.len() != expected_length {
                    d.resize(expected_length, 0);
                }
                d
            }
            None => vec![0i64; expected_length],
        };

        let magic_index = 3 * (values_per_long - 1);
        let divide_multiply = MAGIC_VALUES[magic_index] as u32 as i64;
        let divide_add = MAGIC_VALUES[magic_index + 1] as u32 as i64;
        let divide_shift = MAGIC_VALUES[magic_index + 2];

        Self {
            data,
            bits_per_entry,
            size,
            max_value,
            values_per_long,
            divide_multiply,
            divide_add,
            divide_shift,
        }
    }

    /// Get value at index
    pub fn get(&self, index: usize) -> i32 {
        assert!(index < self.size, "Index out of bounds");

        let cell_index = self.cell_index(index);
        let bit_index = self.bit_index(index, cell_index);
        ((self.data[cell_index] >> bit_index) & self.max_value) as i32
    }

    /// Set value at index
    pub fn set(&mut self, index: usize, value: i32) {
        assert!(index < self.size, "Index out of bounds");
        assert!(
            value >= 0 && (value as i64) <= self.max_value,
            "Value out of range"
        );

        let cell_index = self.cell_index(index);
        let bit_index = self.bit_index(index, cell_index);
        self.data[cell_index] =
            (self.data[cell_index] & !(self.max_value << bit_index)) | ((value as i64) << bit_index);
    }

    /// Get bits per entry
    pub fn bits_per_entry(&self) -> u8 {
        self.bits_per_entry
    }

    /// Get size (number of entries)
    pub fn size(&self) -> usize {
        self.size
    }

    /// Get underlying data
    pub fn data(&self) -> &[i64] {
        &self.data
    }

    /// Convert to int array
    pub fn to_int_array(&self) -> Vec<i32> {
        let mut result = Vec::with_capacity(self.size);
        let mut index = 0;
        for &cell in &self.data {
            let mut cell_val = cell;
            for _ in 0..self.values_per_long {
                result.push((cell_val & self.max_value) as i32);
                cell_val >>= self.bits_per_entry;
                index += 1;
                if index >= self.size {
                    return result;
                }
            }
        }
        result
    }

    fn cell_index(&self, index: usize) -> usize {
        // Fast division using magic multiply
        let idx = index as i64;
        ((idx * self.divide_multiply + self.divide_add) >> 32 >> self.divide_shift) as usize
    }

    fn bit_index(&self, index: usize, cell_index: usize) -> usize {
        (index - cell_index * self.values_per_long) * self.bits_per_entry as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_storage_basic() {
        let mut storage = BitStorage::new(4, 4096);

        storage.set(0, 5);
        storage.set(1, 10);
        storage.set(4095, 15);

        assert_eq!(storage.get(0), 5);
        assert_eq!(storage.get(1), 10);
        assert_eq!(storage.get(4095), 15);
    }

    #[test]
    fn test_bit_storage_various_sizes() {
        for bits in 1..=16 {
            let mut storage = BitStorage::new(bits, 64);
            let max_val = ((1u32 << bits) - 1) as i32;

            storage.set(0, max_val);
            storage.set(63, max_val);

            assert_eq!(storage.get(0), max_val);
            assert_eq!(storage.get(63), max_val);
        }
    }
}
