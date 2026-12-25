//! Data palette for chunk data
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/DataPalette.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/DataPalette.java

use bytes::{Buf, Bytes};

use super::bit_storage::BitStorage;
use super::palette::{Palette, PaletteType};
use crate::error::{JavaProtocolError, Result};
use crate::packet::read_varint;

/// Data palette combining a palette and storage
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DataPalette {
    palette: Palette,
    storage: Option<BitStorage>,
    palette_type: PaletteType,
    global_palette_bits_per_entry: u8,
}

impl DataPalette {
    /// Create a new data palette
    pub fn new(
        palette: Palette,
        storage: Option<BitStorage>,
        palette_type: PaletteType,
        registry_size: usize,
    ) -> Self {
        Self {
            palette,
            storage,
            palette_type,
            global_palette_bits_per_entry: Self::calculate_bits_per_entry(registry_size),
        }
    }

    /// Ported from: `MinecraftTypes.readDataPalette`
    pub fn read(buf: &mut Bytes, palette_type: PaletteType, registry_size: usize) -> Result<Self> {
        let incomplete = || JavaProtocolError::Decoding("Incomplete palette".to_string());
        if !buf.has_remaining() {
            return Err(incomplete());
        }
        let bits_per_entry = buf.get_u8();
        if bits_per_entry == 0 {
            let palette = Palette::Singleton(read_varint(buf)?);
            return Ok(Self::new(palette, None, palette_type, registry_size));
        }
        if bits_per_entry > 32 {
            return Err(JavaProtocolError::Decoding(format!(
                "bitsPerEntry must be between 1 and 32, inclusive, but is {bits_per_entry}"
            )));
        }

        let palette = if bits_per_entry <= palette_type.max_bits_per_entry() {
            let count = read_varint(buf)?;
            // More of them have no number, and there would be no room for a changed block
            if count > 1 << bits_per_entry {
                return Err(JavaProtocolError::Decoding(format!(
                    "A palette with {bits_per_entry} bits per entry has {count} states"
                )));
            }
            Palette::List((0..count).map(|_| read_varint(buf)).collect::<Result<_>>()?)
        } else {
            Palette::Global
        };

        // The length isn't sent, it follows from the size
        let size = palette_type.storage_size();
        let length = size.div_ceil(64 / usize::from(bits_per_entry));
        if buf.remaining() < length * 8 {
            return Err(incomplete());
        }
        let data = (0..length).map(|_| buf.get_i64()).collect();
        let storage = BitStorage::with_data(bits_per_entry, size, data);
        Ok(Self::new(palette, Some(storage), palette_type, registry_size))
    }

    /// Create an empty data palette for block states
    pub fn create_for_block_state(initial_state: i32, registry_size: usize) -> Self {
        Self::create_empty(PaletteType::BlockState, initial_state, registry_size)
    }

    /// Create an empty data palette for biomes
    pub fn create_for_biome(initial_biome: i32, registry_size: usize) -> Self {
        Self::create_empty(PaletteType::Biome, initial_biome, registry_size)
    }

    /// Create an empty singleton palette
    pub fn create_empty(palette_type: PaletteType, initial: i32, registry_size: usize) -> Self {
        Self::new(
            Palette::Singleton(initial),
            None,
            palette_type,
            registry_size,
        )
    }

    /// Get value at coordinates (YZX index for block state)
    pub fn get(&self, x: usize, y: usize, z: usize) -> i32 {
        let id = self.storage.as_ref().map_or(0, |storage| storage.get(self.index(x, y, z)));
        self.palette.id_to_state(id)
    }

    /// Set value at coordinates
    /// Returns the old value
    pub fn set(&mut self, x: usize, y: usize, z: usize, state: i32) -> i32 {
        let id = loop {
            let bits = self.storage.as_ref().map_or(0, BitStorage::bits_per_entry);
            match self.palette.state_to_id(state, bits) {
                Some(id) => break id,
                None => self.resize(),
            }
        };

        let index = self.index(x, y, z);
        let Some(storage) = &mut self.storage else {
            // Singleton palette - block hasn't changed
            return state;
        };
        let current = storage.get(index);
        storage.set(index, id);
        self.palette.id_to_state(current)
    }

    /// Get the palette
    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    /// Get the storage
    pub fn storage(&self) -> Option<&BitStorage> {
        self.storage.as_ref()
    }

    /// Get the palette type
    pub fn palette_type(&self) -> PaletteType {
        self.palette_type
    }

    /// Check if the palette is empty (singleton with state 0)
    pub fn is_empty(&self) -> bool {
        self.palette == Palette::Singleton(0)
    }

    fn sanitize_bits_per_entry(&self, bits_per_entry: u8) -> u8 {
        if bits_per_entry <= self.palette_type.max_bits_per_entry() {
            bits_per_entry.max(self.palette_type.min_bits_per_entry())
        } else {
            self.global_palette_bits_per_entry
        }
    }

    /// Makes room for more states
    fn resize(&mut self) {
        let bits = self.storage.as_ref().map_or(0, BitStorage::bits_per_entry) + 1;
        let bits = self.sanitize_bits_per_entry(bits);
        let new = if bits <= self.palette_type.max_bits_per_entry() {
            Palette::List(Vec::new())
        } else {
            Palette::Global
        };
        let old = std::mem::replace(&mut self.palette, new);
        let old_storage = self.storage.take();

        let mut storage = BitStorage::new(bits, self.palette_type.storage_size());
        for index in 0..storage.size() {
            let id = old_storage.as_ref().map_or(0, |old| old.get(index));
            let id = self.palette.state_to_id(old.id_to_state(id), bits);
            storage.set(index, id.expect("there is more room than before"));
        }
        self.storage = Some(storage);
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        // YZX ordering for block state, same for biome but with different coordinate size
        (y << self.palette_type.max_bits_per_entry())
            | (z << self.palette_type.min_bits_per_entry())
            | x
    }

    fn calculate_bits_per_entry(registry_size: usize) -> u8 {
        // Ceiling log2
        if registry_size <= 1 {
            0
        } else {
            (usize::BITS - (registry_size - 1).leading_zeros()) as u8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_palette_grows_up_to_the_global_one() {
        let mut palette = DataPalette::create_for_block_state(0, 30_000);
        let position = |i: usize| (i & 0xF, i >> 8, (i >> 4) & 0xF);
        for i in 0..4096 {
            let (x, y, z) = position(i);
            assert_eq!(palette.set(x, y, z, i as i32 * 7), 0);
        }
        assert_eq!(*palette.palette(), Palette::Global);
        assert_eq!(palette.storage().unwrap().bits_per_entry(), 15);
        for i in 0..4096 {
            let (x, y, z) = position(i);
            assert_eq!(palette.get(x, y, z), i as i32 * 7);
        }
    }

    #[test]
    fn changes_keep_the_other_blocks() {
        let mut palette = DataPalette::create_for_block_state(7, 30_000);
        assert_eq!(palette.set(1, 2, 3, 7), 7);
        assert!(palette.storage().is_none(), "nothing has changed");
        for (x, state) in [(1, 9), (2, 0), (1, 5)] {
            palette.set(x, 2, 3, state);
        }
        assert_eq!([0, 1, 2, 3].map(|x| palette.get(x, 2, 3)), [7, 5, 0, 7]);
        assert_eq!(palette.set(1, 2, 3, 7), 5);
    }

    #[test]
    fn a_list_palette_is_read() {
        let mut data = vec![4, 3, 0, 1, 0x85, 0x40]; // the states 0, 1 and 8197
        let mut words = [0u64; 256];
        words[0] = 0x21;
        data.extend(words.iter().flat_map(|word| word.to_be_bytes()));
        let mut buf = Bytes::from(data);
        let palette = DataPalette::read(&mut buf, PaletteType::BlockState, 30_000).unwrap();
        assert!(!buf.has_remaining());
        assert_eq!([0, 1, 2].map(|x| palette.get(x, 0, 0)), [1, 8197, 0]);
    }

    #[test]
    fn a_list_palette_has_no_more_states_than_its_bits_allow() {
        let read = |count: u8| {
            let mut data = vec![4, count];
            data.extend(0..count);
            data.extend([0; 256 * 8]);
            DataPalette::read(&mut data.into(), PaletteType::BlockState, 30_000)
        };
        let mut palette = read(16).unwrap();
        assert_eq!(palette.set(0, 0, 0, 99), 0);
        assert_eq!([palette.get(0, 0, 0), palette.get(1, 0, 0)], [99, 0]);
        assert!(read(17).is_err());
        assert!(read(20).is_err());
    }
}
