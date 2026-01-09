//! Minecart entity types
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/MinecartEntity.java
//! - org/geysermc/geyser/entity/type/FurnaceMinecartEntity.java
//! - org/geysermc/geyser/entity/type/CommandBlockMinecartEntity.java
//! - org/geysermc/geyser/entity/type/SpawnerMinecartEntity.java
//! - org/geysermc/geyser/entity/type/ChestBoatEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::RwLock;

/// Minecart type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum MinecartType {
    /// Regular rideable minecart
    #[default]
    Rideable = 0,
    /// Minecart with chest
    Chest = 1,
    /// Minecart with furnace (powered)
    Furnace = 2,
    /// Minecart with TNT
    Tnt = 3,
    /// Minecart with spawner
    Spawner = 4,
    /// Minecart with hopper
    Hopper = 5,
    /// Minecart with command block
    CommandBlock = 6,
}

impl MinecartType {
    /// Get from ordinal value
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => MinecartType::Rideable,
            1 => MinecartType::Chest,
            2 => MinecartType::Furnace,
            3 => MinecartType::Tnt,
            4 => MinecartType::Spawner,
            5 => MinecartType::Hopper,
            6 => MinecartType::CommandBlock,
            _ => MinecartType::Rideable,
        }
    }

    /// Get ordinal value
    pub fn ordinal(self) -> u8 {
        self as u8
    }
}

/// Base minecart entity
#[derive(Debug)]
pub struct MinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Minecart type
    minecart_type: MinecartType,
    /// Custom display block ID
    custom_block: AtomicI32,
    /// Custom block offset
    custom_block_offset: AtomicI32,
    /// Whether to show custom block
    show_custom_block: AtomicBool,
}

impl MinecartEntity {
    /// Create a new minecart entity
    pub fn new(geyser_id: u64, minecart_type: MinecartType) -> Self {
        Self {
            geyser_id,
            minecart_type,
            custom_block: AtomicI32::new(0),
            custom_block_offset: AtomicI32::new(6),
            show_custom_block: AtomicBool::new(false),
        }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    /// Get minecart type
    pub fn minecart_type(&self) -> MinecartType {
        self.minecart_type
    }

    /// Set custom block
    pub fn set_custom_block(&self, block_id: i32) {
        self.custom_block.store(block_id, Ordering::Relaxed);
    }

    /// Get custom block
    pub fn custom_block(&self) -> i32 {
        self.custom_block.load(Ordering::Relaxed)
    }

    /// Set custom block offset
    pub fn set_custom_block_offset(&self, offset: i32) {
        self.custom_block_offset.store(offset, Ordering::Relaxed);
    }

    /// Get custom block offset
    pub fn custom_block_offset(&self) -> i32 {
        self.custom_block_offset.load(Ordering::Relaxed)
    }

    /// Set show custom block
    pub fn set_show_custom_block(&self, show: bool) {
        self.show_custom_block.store(show, Ordering::Relaxed);
    }

    /// Get show custom block
    pub fn show_custom_block(&self) -> bool {
        self.show_custom_block.load(Ordering::Relaxed)
    }
}

/// Furnace minecart entity
pub struct FurnaceMinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Has fuel (lit)
    has_fuel: AtomicBool,
}

impl FurnaceMinecartEntity {
    /// Display offset for furnace block
    pub const DISPLAY_OFFSET: i32 = 6;

    /// Create a new furnace minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            has_fuel: AtomicBool::new(false),
        }
    }

    /// Set fuel state
    pub fn set_has_fuel(&self, has_fuel: bool) {
        self.has_fuel.store(has_fuel, Ordering::Relaxed);
    }

    /// Check if has fuel
    pub fn has_fuel(&self) -> bool {
        self.has_fuel.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Command block minecart entity
pub struct CommandBlockMinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// The command stored in this command block
    command: RwLock<String>,
    /// Last output from the command
    last_output: RwLock<Option<String>>,
}

impl CommandBlockMinecartEntity {
    /// Create a new command block minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            command: RwLock::new(String::new()),
            last_output: RwLock::new(None),
        }
    }

    /// Set the command
    pub fn set_command(&self, command: String) {
        *self.command.write().unwrap() = command;
    }

    /// Get the command
    pub fn command(&self) -> String {
        self.command.read().unwrap().clone()
    }

    /// Set last output
    pub fn set_last_output(&self, output: Option<String>) {
        *self.last_output.write().unwrap() = output;
    }

    /// Get last output
    pub fn last_output(&self) -> Option<String> {
        self.last_output.read().unwrap().clone()
    }
}

/// Spawner minecart entity
pub struct SpawnerMinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
}

impl SpawnerMinecartEntity {
    /// Create a new spawner minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self { geyser_id }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Chest minecart entity
pub struct ChestMinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
}

impl ChestMinecartEntity {
    /// Create a new chest minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self { geyser_id }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Hopper minecart entity
pub struct HopperMinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
}

impl HopperMinecartEntity {
    /// Create a new hopper minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self { geyser_id }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// TNT minecart entity
pub struct TntMinecartEntity {
    /// Geyser entity ID
    geyser_id: u64,
}

impl TntMinecartEntity {
    /// Create a new TNT minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self { geyser_id }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Chest boat entity (boat with chest)
pub struct ChestBoatEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Boat variant (wood type)
    variant: AtomicI32,
}

impl ChestBoatEntity {
    /// Create a new chest boat entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            variant: AtomicI32::new(0),
        }
    }

    /// Set boat variant (wood type)
    pub fn set_variant(&self, variant: i32) {
        self.variant.store(variant, Ordering::Relaxed);
    }

    /// Get boat variant
    pub fn variant(&self) -> i32 {
        self.variant.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_furnace_minecart_fuel() {
        let minecart = FurnaceMinecartEntity::new(1);
        assert!(!minecart.has_fuel());
        minecart.set_has_fuel(true);
        assert!(minecart.has_fuel());
    }

    #[test]
    fn test_command_block_minecart() {
        let minecart = CommandBlockMinecartEntity::new(1);
        assert!(minecart.command().is_empty());
        minecart.set_command("say hello".to_string());
        assert_eq!(minecart.command(), "say hello");
    }

    #[test]
    fn test_chest_boat_variant() {
        let boat = ChestBoatEntity::new(1);
        assert_eq!(boat.variant(), 0);
        boat.set_variant(3);
        assert_eq!(boat.variant(), 3);
    }
}
