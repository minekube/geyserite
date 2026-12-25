//! Common types shared between clientbound and serverbound packets
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/protocol/data/game/entity/object/Direction.java
//! - org/geysermc/mcprotocollib/protocol/data/game/entity/player/GameMode.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/object/Direction.java

/// Block/entity facing direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Direction {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Direction::Down),
            1 => Some(Direction::Up),
            2 => Some(Direction::North),
            3 => Some(Direction::South),
            4 => Some(Direction::West),
            5 => Some(Direction::East),
            _ => None,
        }
    }
}

/// Game mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival = 0,
    Creative = 1,
    Adventure = 2,
    Spectator = 3,
}

impl GameMode {
    pub fn from_id(id: i8) -> Option<Self> {
        match id {
            0 => Some(GameMode::Survival),
            1 => Some(GameMode::Creative),
            2 => Some(GameMode::Adventure),
            3 => Some(GameMode::Spectator),
            _ => None,
        }
    }

    /// Java takes unknown ids as survival too
    ///
    /// Ported from: `GameMode.byId`
    pub fn by_id(id: i32) -> Self {
        i8::try_from(id).ok().and_then(Self::from_id).unwrap_or(Self::Survival)
    }

    /// Parse nullable game mode (used for previous game mode)
    pub fn from_nullable_id(id: i8) -> Option<Self> {
        (id != -1).then(|| Self::by_id(id.into()))
    }

    pub fn id(&self) -> i8 {
        *self as i8
    }
}
