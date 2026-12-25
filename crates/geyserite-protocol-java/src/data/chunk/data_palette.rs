//! Data palette for chunk data
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/DataPalette.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/DataPalette.java

use bytes::{Buf, Bytes};

use super::bit_storage::BitStorage;
use super::palette::{GlobalPalette, ListPalette, MapPalette, Palette, PaletteType, SingletonPalette};
use crate::error::{JavaProtocolError, Result};
use crate::packet::read_varint;

/// Data palette combining a palette and storage
#[derive(Debug, Clone)]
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
            let palette = Palette::Singleton(SingletonPalette::new(read_varint(buf)?));
            return Ok(Self::new(palette, None, palette_type, registry_size));
        }
        if bits_per_entry > 32 {
            return Err(JavaProtocolError::Decoding(format!(
                "bitsPerEntry must be between 1 and 32, inclusive, but is {bits_per_entry}"
            )));
        }

        let mut read_states = || -> Result<Vec<i32>> { (0..read_varint(buf)?).map(|_| read_varint(buf)).collect() };
        let palette = if bits_per_entry <= palette_type.min_bits_per_entry() {
            Palette::List(ListPalette::with_states(bits_per_entry, read_states()?))
        } else if bits_per_entry <= palette_type.max_bits_per_entry() {
            Palette::Map(MapPalette::with_states(bits_per_entry, read_states()?))
        } else {
            Palette::Global(GlobalPalette::new())
        };

        // The length isn't sent, it follows from the size
        let size = palette_type.storage_size();
        let length = size.div_ceil(64 / usize::from(bits_per_entry));
        if buf.remaining() < length * 8 {
            return Err(incomplete());
        }
        let data = (0..length).map(|_| buf.get_i64()).collect();
        let storage = BitStorage::with_data(bits_per_entry, size, Some(data));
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
            Palette::Singleton(SingletonPalette::new(initial)),
            None,
            palette_type,
            registry_size,
        )
    }

    /// Get value at coordinates (YZX index for block state)
    pub fn get(&self, x: usize, y: usize, z: usize) -> i32 {
        if let Some(ref storage) = self.storage {
            let id = storage.get(self.index(x, y, z));
            self.palette.id_to_state(id as usize)
        } else {
            self.palette.id_to_state(0)
        }
    }

    /// Set value at coordinates
    /// Returns the old value
    pub fn set(&mut self, x: usize, y: usize, z: usize, state: i32) -> i32 {
        let mut id = self.palette.state_to_id(state);
        if id == -1 {
            self.resize();
            id = self.palette.state_to_id(state);
        }

        let index = self.index(x, y, z);
        if let Some(ref mut storage) = self.storage {
            let curr = storage.get(index);
            storage.set(index, id);
            self.palette.id_to_state(curr as usize)
        } else {
            // Singleton palette - block hasn't changed
            state
        }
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
        match &self.palette {
            Palette::Singleton(p) => p.state() == 0,
            _ => false,
        }
    }

    fn sanitize_bits_per_entry(&self, bits_per_entry: u8) -> u8 {
        if bits_per_entry <= self.palette_type.max_bits_per_entry() {
            bits_per_entry.max(self.palette_type.min_bits_per_entry())
        } else {
            self.global_palette_bits_per_entry
        }
    }

    fn resize(&mut self) {
        let old_palette = std::mem::replace(
            &mut self.palette,
            Palette::Global(GlobalPalette::new()),
        );
        let old_storage = self.storage.take();

        let bits_per_entry = if old_palette.is_singleton() {
            self.sanitize_bits_per_entry(1)
        } else if let Some(ref s) = old_storage {
            self.sanitize_bits_per_entry(s.bits_per_entry() + 1)
        } else {
            self.sanitize_bits_per_entry(1)
        };

        self.palette = Self::create_palette(bits_per_entry, self.palette_type);
        self.storage = Some(BitStorage::new(bits_per_entry, self.palette_type.storage_size()));

        if old_palette.is_singleton() {
            self.palette.state_to_id(old_palette.id_to_state(0));
        } else if let Some(old_s) = old_storage {
            for i in 0..self.palette_type.storage_size() {
                let old_state = old_palette.id_to_state(old_s.get(i) as usize);
                let new_id = self.palette.state_to_id(old_state);
                if let Some(ref mut s) = self.storage {
                    s.set(i, new_id);
                }
            }
        }
    }

    fn create_palette(bits_per_entry: u8, palette_type: PaletteType) -> Palette {
        if bits_per_entry <= palette_type.min_bits_per_entry() {
            Palette::List(ListPalette::new(bits_per_entry))
        } else if bits_per_entry <= palette_type.max_bits_per_entry() {
            Palette::Map(MapPalette::new(bits_per_entry))
        } else {
            Palette::Global(GlobalPalette::new())
        }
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
        assert!(palette.palette().is_global());
        assert_eq!(palette.storage().unwrap().bits_per_entry(), 15);
        for i in 0..4096 {
            let (x, y, z) = position(i);
            assert_eq!(palette.get(x, y, z), i as i32 * 7);
        }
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
}
