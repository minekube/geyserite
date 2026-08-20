//! Palette types for chunk data
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/palette/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/palette

use std::collections::HashMap;

/// Palette type (block state or biome)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteType {
    /// Block state palette (4096 entries per section)
    BlockState,
    /// Biome palette (64 entries per section, 4x4x4)
    Biome,
}

impl PaletteType {
    /// Get storage size for this palette type
    pub fn storage_size(&self) -> usize {
        match self {
            Self::BlockState => 4096,
            Self::Biome => 64,
        }
    }

    /// Get the maximum number of entries (same as storage size)
    pub fn max_entries(&self) -> usize {
        self.storage_size()
    }

    /// Get minimum bits per entry before switching to linear palette
    pub fn min_bits_per_entry(&self) -> u8 {
        match self {
            Self::BlockState => 4,
            Self::Biome => 1,
        }
    }

    /// Get maximum bits per entry before switching to global palette
    pub fn max_bits_per_entry(&self) -> u8 {
        match self {
            Self::BlockState => 8,
            Self::Biome => 3,
        }
    }

    /// Get the bits per entry used for global palette
    pub fn global_bits(&self) -> usize {
        match self {
            // Block states use 15 bits globally (for ~35k block states)
            Self::BlockState => 15,
            // Biomes use 6 bits globally (for <64 biomes)
            Self::Biome => 6,
        }
    }
}

/// Singleton palette - contains exactly one state
#[derive(Debug, Clone)]
pub struct SingletonPalette {
    state: i32,
}

impl SingletonPalette {
    pub fn new(state: i32) -> Self {
        Self { state }
    }

    pub fn state(&self) -> i32 {
        self.state
    }

    /// Matches Java: `SingletonPalette.size()` always returns 1 - by definition a
    /// singleton palette holds exactly one state.
    pub fn size(&self) -> usize {
        1
    }

    pub fn id_to_state(&self, id: usize) -> i32 {
        // Matches Java: SingletonPalette.idToState() - `id == 0 ? this.state : 0`.
        // Only ID 0 is valid for a singleton palette; any other ID returns 0 (air),
        // same as the ListPalette/MapPalette out-of-range fallback below.
        if id == 0 {
            self.state
        } else {
            0
        }
    }

    pub fn state_to_id(&self, state: i32) -> i32 {
        if state == self.state {
            0
        } else {
            -1
        }
    }
}

/// List palette - uses a Vec for storage
#[derive(Debug, Clone)]
pub struct ListPalette {
    max_size: usize,
    states: Vec<i32>,
}

impl ListPalette {
    pub fn new(bits_per_entry: u8) -> Self {
        Self {
            max_size: 1 << bits_per_entry,
            states: Vec::new(),
        }
    }

    pub fn with_states(bits_per_entry: u8, states: Vec<i32>) -> Self {
        Self {
            max_size: 1 << bits_per_entry,
            states,
        }
    }

    pub fn states(&self) -> &[i32] {
        &self.states
    }

    pub fn size(&self) -> usize {
        self.states.len()
    }

    pub fn id_to_state(&self, id: usize) -> i32 {
        if id < self.states.len() {
            self.states[id]
        } else {
            0
        }
    }

    pub fn state_to_id(&mut self, state: i32) -> i32 {
        // Search existing
        for (i, &s) in self.states.iter().enumerate() {
            if s == state {
                return i as i32;
            }
        }

        // Add if room
        if self.states.len() < self.max_size {
            let id = self.states.len() as i32;
            self.states.push(state);
            id
        } else {
            -1
        }
    }
}

/// Map palette - uses HashMap for faster lookups
#[derive(Debug, Clone)]
pub struct MapPalette {
    max_size: usize,
    states: Vec<i32>,
    state_to_id_map: HashMap<i32, i32>,
}

impl MapPalette {
    pub fn new(bits_per_entry: u8) -> Self {
        Self {
            max_size: 1 << bits_per_entry,
            states: Vec::new(),
            state_to_id_map: HashMap::new(),
        }
    }

    pub fn with_states(bits_per_entry: u8, states: Vec<i32>) -> Self {
        let mut state_to_id_map = HashMap::with_capacity(states.len());
        for (i, &state) in states.iter().enumerate() {
            state_to_id_map.insert(state, i as i32);
        }
        Self {
            max_size: 1 << bits_per_entry,
            states,
            state_to_id_map,
        }
    }

    pub fn states(&self) -> &[i32] {
        &self.states
    }

    pub fn size(&self) -> usize {
        self.states.len()
    }

    pub fn id_to_state(&self, id: usize) -> i32 {
        if id < self.states.len() {
            self.states[id]
        } else {
            0
        }
    }

    pub fn state_to_id(&mut self, state: i32) -> i32 {
        if let Some(&id) = self.state_to_id_map.get(&state) {
            return id;
        }

        if self.states.len() < self.max_size {
            let id = self.states.len() as i32;
            self.states.push(state);
            self.state_to_id_map.insert(state, id);
            id
        } else {
            -1
        }
    }
}

/// Global palette - directly uses state IDs
#[derive(Debug, Clone, Default)]
pub struct GlobalPalette;

impl GlobalPalette {
    pub fn new() -> Self {
        Self
    }

    pub fn size(&self) -> usize {
        i32::MAX as usize
    }

    pub fn id_to_state(&self, id: usize) -> i32 {
        id as i32
    }

    pub fn state_to_id(&self, state: i32) -> i32 {
        state
    }
}

/// Palette enum for type-safe storage (avoids trait object issues)
#[derive(Debug, Clone)]
pub enum Palette {
    Singleton(SingletonPalette),
    List(ListPalette),
    Map(MapPalette),
    Global(GlobalPalette),
}

impl Palette {
    pub fn size(&self) -> usize {
        match self {
            Self::Singleton(p) => p.size(),
            Self::List(p) => p.size(),
            Self::Map(p) => p.size(),
            Self::Global(p) => p.size(),
        }
    }

    pub fn id_to_state(&self, id: usize) -> i32 {
        match self {
            Self::Singleton(p) => p.id_to_state(id),
            Self::List(p) => p.id_to_state(id),
            Self::Map(p) => p.id_to_state(id),
            Self::Global(p) => p.id_to_state(id),
        }
    }

    pub fn state_to_id(&mut self, state: i32) -> i32 {
        match self {
            Self::Singleton(p) => p.state_to_id(state),
            Self::List(p) => p.state_to_id(state),
            Self::Map(p) => p.state_to_id(state),
            Self::Global(p) => p.state_to_id(state),
        }
    }

    pub fn is_singleton(&self) -> bool {
        matches!(self, Self::Singleton(_))
    }

    pub fn is_global(&self) -> bool {
        matches!(self, Self::Global(_))
    }

    pub fn as_singleton(&self) -> Option<&SingletonPalette> {
        match self {
            Self::Singleton(p) => Some(p),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&ListPalette> {
        match self {
            Self::List(p) => Some(p),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&MapPalette> {
        match self {
            Self::Map(p) => Some(p),
            _ => None,
        }
    }
}
