//! Block entity types for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/block/BlockEntityType.java
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/block/BlockEntityInfo.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/block

use nbtx::Value as NbtValue;

/// Block entity types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BlockEntityType {
    Furnace = 0,
    Chest = 1,
    TrappedChest = 2,
    EnderChest = 3,
    Jukebox = 4,
    Dispenser = 5,
    Dropper = 6,
    Sign = 7,
    HangingSign = 8,
    MobSpawner = 9,
    CreakingHeart = 10,
    Piston = 11,
    BrewingStand = 12,
    EnchantingTable = 13,
    EndPortal = 14,
    Beacon = 15,
    Skull = 16,
    DaylightDetector = 17,
    Hopper = 18,
    Comparator = 19,
    Banner = 20,
    StructureBlock = 21,
    EndGateway = 22,
    CommandBlock = 23,
    ShulkerBox = 24,
    Conduit = 25,
    Barrel = 26,
    Smoker = 27,
    BlastFurnace = 28,
    Lectern = 29,
    Bell = 30,
    Jigsaw = 31,
    Campfire = 32,
    Beehive = 33,
    SculkSensor = 34,
    CalibratedSculkSensor = 35,
    SculkCatalyst = 36,
    SculkShrieker = 37,
    ChiseledBookshelf = 38,
    Shelf = 39,
    BrushableBlock = 40,
    DecoratedPot = 41,
    Crafter = 42,
    TrialSpawner = 43,
    Vault = 44,
    TestBlock = 45,
    TestInstanceBlock = 46,
    CopperGolemStatue = 47,
    PotentSulfur = 48,
}

impl BlockEntityType {
    /// Get block entity type from ID
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Furnace),
            1 => Some(Self::Chest),
            2 => Some(Self::TrappedChest),
            3 => Some(Self::EnderChest),
            4 => Some(Self::Jukebox),
            5 => Some(Self::Dispenser),
            6 => Some(Self::Dropper),
            7 => Some(Self::Sign),
            8 => Some(Self::HangingSign),
            9 => Some(Self::MobSpawner),
            10 => Some(Self::CreakingHeart),
            11 => Some(Self::Piston),
            12 => Some(Self::BrewingStand),
            13 => Some(Self::EnchantingTable),
            14 => Some(Self::EndPortal),
            15 => Some(Self::Beacon),
            16 => Some(Self::Skull),
            17 => Some(Self::DaylightDetector),
            18 => Some(Self::Hopper),
            19 => Some(Self::Comparator),
            20 => Some(Self::Banner),
            21 => Some(Self::StructureBlock),
            22 => Some(Self::EndGateway),
            23 => Some(Self::CommandBlock),
            24 => Some(Self::ShulkerBox),
            25 => Some(Self::Conduit),
            26 => Some(Self::Barrel),
            27 => Some(Self::Smoker),
            28 => Some(Self::BlastFurnace),
            29 => Some(Self::Lectern),
            30 => Some(Self::Bell),
            31 => Some(Self::Jigsaw),
            32 => Some(Self::Campfire),
            33 => Some(Self::Beehive),
            34 => Some(Self::SculkSensor),
            35 => Some(Self::CalibratedSculkSensor),
            36 => Some(Self::SculkCatalyst),
            37 => Some(Self::SculkShrieker),
            38 => Some(Self::ChiseledBookshelf),
            39 => Some(Self::Shelf),
            40 => Some(Self::BrushableBlock),
            41 => Some(Self::DecoratedPot),
            42 => Some(Self::Crafter),
            43 => Some(Self::TrialSpawner),
            44 => Some(Self::Vault),
            45 => Some(Self::TestBlock),
            46 => Some(Self::TestInstanceBlock),
            47 => Some(Self::CopperGolemStatue),
            48 => Some(Self::PotentSulfur),
            _ => None,
        }
    }

    /// The name of the constant, e.g. `EnderChest`
    pub fn name(&self) -> String {
        format!("{self:?}")
    }

    /// Get the ID for this type
    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Block entity info from chunk data
#[derive(Debug, Clone)]
pub struct BlockEntityInfo {
    /// X coordinate (relative to chunk, 0-15)
    pub x: u8,
    /// Y coordinate (absolute)
    pub y: i16,
    /// Z coordinate (relative to chunk, 0-15)
    pub z: u8,
    /// Block entity type
    pub block_entity_type: Option<BlockEntityType>,
    /// NBT data (may be None as of 1.20.5)
    pub nbt: Option<NbtValue>,
}

impl BlockEntityInfo {
    pub fn new(
        x: u8,
        y: i16,
        z: u8,
        block_entity_type: Option<BlockEntityType>,
        nbt: Option<NbtValue>,
    ) -> Self {
        Self {
            x,
            y,
            z,
            block_entity_type,
            nbt,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_the_ones_of_java_26_2() {
        // Beds are no block entity anymore, which moved everything after them
        assert_eq!(BlockEntityType::from_id(24), Some(BlockEntityType::ShulkerBox));
        assert_eq!(BlockEntityType::from_id(25), Some(BlockEntityType::Conduit));
        assert_eq!(BlockEntityType::from_id(39), Some(BlockEntityType::Shelf));
        assert_eq!(BlockEntityType::from_id(48), Some(BlockEntityType::PotentSulfur));
        assert_eq!(BlockEntityType::from_id(49), None);
        for id in 0..49 {
            assert_eq!(BlockEntityType::from_id(id).unwrap() as i32, id);
        }
    }
}
