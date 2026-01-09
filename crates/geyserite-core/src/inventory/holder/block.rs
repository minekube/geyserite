//! Block inventory holder
//!
//! Ported from: org/geysermc/geyser/inventory/holder/BlockInventoryHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/holder/BlockInventoryHolder.java
//!
//! Manages fake block positions for inventory UIs that need a block in the world.

use std::collections::HashSet;

/// Block inventory holder
///
/// Manages the fake block we implement for each inventory, should we need to.
/// This class will attempt to use a real block first, if possible.
#[derive(Debug, Clone)]
pub struct BlockInventoryHolder {
    /// The default Java block state to translate as a fake block
    default_java_block_state: i32,
    /// Bedrock container type
    container_type: ContainerType,
    /// Valid block identifiers
    valid_blocks: HashSet<String>,
    /// Optional valid block class name (for type checking)
    valid_block_class: Option<String>,
}

/// Bedrock container types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ContainerType {
    None = -9,
    Inventory = -1,
    Container = 0,
    Workbench = 1,
    Furnace = 2,
    Enchantment = 3,
    BrewingStand = 4,
    Anvil = 5,
    Dispenser = 6,
    Dropper = 7,
    Hopper = 8,
    Cauldron = 9,
    MinecartChest = 10,
    MinecartHopper = 11,
    Horse = 12,
    Beacon = 13,
    StructureEditor = 14,
    Trading = 15,
    CommandBlock = 16,
    JukeBox = 17,
    Armor = 18,
    Hand = 19,
    CompoundCreator = 20,
    ElementConstructor = 21,
    MaterialReducer = 22,
    LabTable = 23,
    Loom = 24,
    Lectern = 25,
    Grindstone = 26,
    BlastFurnace = 27,
    Smoker = 28,
    Stonecutter = 29,
    Cartography = 30,
    Hud = 31,
    JigsawEditor = 32,
    SmithingTable = 33,
    ChestBoat = 34,
    Decorated = 35,
    Crafter = 36,
}

impl ContainerType {
    /// Get from raw ID
    pub fn from_id(id: i32) -> Self {
        match id {
            -9 => Self::None,
            -1 => Self::Inventory,
            0 => Self::Container,
            1 => Self::Workbench,
            2 => Self::Furnace,
            3 => Self::Enchantment,
            4 => Self::BrewingStand,
            5 => Self::Anvil,
            6 => Self::Dispenser,
            7 => Self::Dropper,
            8 => Self::Hopper,
            9 => Self::Cauldron,
            10 => Self::MinecartChest,
            11 => Self::MinecartHopper,
            12 => Self::Horse,
            13 => Self::Beacon,
            14 => Self::StructureEditor,
            15 => Self::Trading,
            16 => Self::CommandBlock,
            17 => Self::JukeBox,
            18 => Self::Armor,
            19 => Self::Hand,
            20 => Self::CompoundCreator,
            21 => Self::ElementConstructor,
            22 => Self::MaterialReducer,
            23 => Self::LabTable,
            24 => Self::Loom,
            25 => Self::Lectern,
            26 => Self::Grindstone,
            27 => Self::BlastFurnace,
            28 => Self::Smoker,
            29 => Self::Stonecutter,
            30 => Self::Cartography,
            31 => Self::Hud,
            32 => Self::JigsawEditor,
            33 => Self::SmithingTable,
            34 => Self::ChestBoat,
            35 => Self::Decorated,
            36 => Self::Crafter,
            _ => Self::None,
        }
    }

    /// Get the raw ID
    pub fn id(&self) -> i32 {
        *self as i32
    }
}

impl Default for ContainerType {
    fn default() -> Self {
        Self::None
    }
}

impl BlockInventoryHolder {
    /// Create a new block inventory holder
    pub fn new(
        default_java_block_state: i32,
        container_type: ContainerType,
        valid_blocks: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            default_java_block_state,
            container_type,
            valid_blocks: valid_blocks.into_iter().map(|b| b.into()).collect(),
            valid_block_class: None,
        }
    }

    /// Create with valid block class
    pub fn with_block_class(mut self, class_name: impl Into<String>) -> Self {
        self.valid_block_class = Some(class_name.into());
        self
    }

    /// Get the default Java block state
    pub fn default_java_block_state(&self) -> i32 {
        self.default_java_block_state
    }

    /// Get the container type
    pub fn container_type(&self) -> ContainerType {
        self.container_type
    }

    /// Check if a block identifier is valid for this holder
    pub fn is_valid_block(&self, block_id: &str) -> bool {
        self.valid_blocks.contains(block_id)
    }

    /// Check if this block can be used as a real inventory block
    ///
    /// Returns true if:
    /// 1. The block is in the valid blocks set, or
    /// 2. The block matches the valid block class (if set)
    pub fn can_use_block(&self, block_id: &str, block_class: Option<&str>) -> bool {
        if self.valid_blocks.contains(block_id) {
            return true;
        }
        
        if let (Some(valid_class), Some(actual_class)) = (&self.valid_block_class, block_class) {
            return valid_class == actual_class;
        }
        
        false
    }

    /// Get all valid blocks
    pub fn valid_blocks(&self) -> &HashSet<String> {
        &self.valid_blocks
    }
}

/// Position type for holder
pub type HolderPosition = (i32, i32, i32);

/// Inventory holder trait
pub trait InventoryHolderTrait: Send + Sync {
    /// Check if container can be reused
    fn can_reuse_container(&self, holder_pos: Option<HolderPosition>, prev_pos: Option<HolderPosition>, prev_using_real: bool) -> bool;

    /// Prepare the inventory (create fake block if needed)
    fn prepare_inventory(&self, holder_pos: Option<HolderPosition>) -> bool;

    /// Close the inventory (restore block if needed)
    fn close_inventory(&self, holder_pos: Option<HolderPosition>, using_real_block: bool);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_type() {
        assert_eq!(ContainerType::from_id(0), ContainerType::Container);
        assert_eq!(ContainerType::from_id(27), ContainerType::BlastFurnace);
        assert_eq!(ContainerType::Container.id(), 0);
    }

    #[test]
    fn test_block_holder() {
        let holder = BlockInventoryHolder::new(
            100,
            ContainerType::Container,
            ["minecraft:chest", "minecraft:trapped_chest"],
        );
        
        assert!(holder.is_valid_block("minecraft:chest"));
        assert!(!holder.is_valid_block("minecraft:furnace"));
        assert_eq!(holder.container_type(), ContainerType::Container);
    }

    #[test]
    fn test_block_class() {
        let holder = BlockInventoryHolder::new(100, ContainerType::Furnace, ["minecraft:furnace"])
            .with_block_class("AbstractFurnaceBlock");
        
        // Can use by ID
        assert!(holder.can_use_block("minecraft:furnace", None));
        
        // Can use by class
        assert!(holder.can_use_block("minecraft:blast_furnace", Some("AbstractFurnaceBlock")));
    }
}
