//! Data palette for chunk data
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/DataPalette.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/DataPalette.java

use super::bit_storage::BitStorage;
use super::palette::{GlobalPalette, ListPalette, MapPalette, Palette, PaletteType, SingletonPalette};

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
