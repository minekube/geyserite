//! Palette types for chunk data
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/palette/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/palette

/// Palette type (block state or biome)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
}

/// What the numbers in the storage of a section stand for
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Palette {
    /// The whole section consists of one state
    Singleton(i32),
    /// The index of a state. Java has a `MapPalette` for more than 16 of them, but there are at
    /// most 256, and a map can take more memory than the section.
    List(Vec<i32>),
    /// The states themselves
    Global,
}

impl Palette {
    /// What isn't in the palette is air
    pub fn id_to_state(&self, id: i32) -> i32 {
        match self {
            Self::Singleton(state) if id == 0 => *state,
            Self::Singleton(_) => 0,
            Self::List(states) => usize::try_from(id).ok().and_then(|id| states.get(id)).copied().unwrap_or(0),
            Self::Global => id,
        }
    }

    /// Adds the state if there is none yet. `None` if it doesn't fit into this many bits.
    pub fn state_to_id(&mut self, state: i32, bits_per_entry: u8) -> Option<i32> {
        match self {
            Self::Singleton(only) => (*only == state).then_some(0),
            Self::List(states) => {
                let known = states.iter().position(|it| *it == state);
                let id = known.or_else(|| {
                    (states.len() < 1 << bits_per_entry).then(|| {
                        states.push(state);
                        states.len() - 1
                    })
                });
                id.map(|id| id as i32)
            }
            Self::Global => Some(state),
        }
    }
}
