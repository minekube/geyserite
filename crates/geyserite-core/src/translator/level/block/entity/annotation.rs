//! Block entity translator annotations and traits
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BlockEntity.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/

/// Java block entity types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JavaBlockEntityType {
    Furnace,
    Chest,
    TrappedChest,
    EnderChest,
    Jukebox,
    Dispenser,
    Dropper,
    Sign,
    HangingSign,
    MobSpawner,
    CreakingHeart,
    Piston,
    BrewingStand,
    EnchantingTable,
    EndPortal,
    Beacon,
    Skull,
    DaylightDetector,
    Hopper,
    Comparator,
    Banner,
    StructureBlock,
    EndGateway,
    CommandBlock,
    ShulkerBox,
    Bed,
    Conduit,
    Barrel,
    Smoker,
    BlastFurnace,
    Lectern,
    Bell,
    Jigsaw,
    Campfire,
    Beehive,
    SculkSensor,
    CalibratedSculkSensor,
    SculkCatalyst,
    SculkShrieker,
    ChiseledBookshelf,
    BrushableBlock,
    DecoratedPot,
    Crafter,
    TrialSpawner,
    Vault,
    TestBlock,
    TestInstance,
}

impl JavaBlockEntityType {
    /// Get all block entity types
    pub fn all() -> &'static [Self] {
        &[
            Self::Furnace,
            Self::Chest,
            Self::TrappedChest,
            Self::EnderChest,
            Self::Jukebox,
            Self::Dispenser,
            Self::Dropper,
            Self::Sign,
            Self::HangingSign,
            Self::MobSpawner,
            Self::CreakingHeart,
            Self::Piston,
            Self::BrewingStand,
            Self::EnchantingTable,
            Self::EndPortal,
            Self::Beacon,
            Self::Skull,
            Self::DaylightDetector,
            Self::Hopper,
            Self::Comparator,
            Self::Banner,
            Self::StructureBlock,
            Self::EndGateway,
            Self::CommandBlock,
            Self::ShulkerBox,
            Self::Bed,
            Self::Conduit,
            Self::Barrel,
            Self::Smoker,
            Self::BlastFurnace,
            Self::Lectern,
            Self::Bell,
            Self::Jigsaw,
            Self::Campfire,
            Self::Beehive,
            Self::SculkSensor,
            Self::CalibratedSculkSensor,
            Self::SculkCatalyst,
            Self::SculkShrieker,
            Self::ChiseledBookshelf,
            Self::BrushableBlock,
            Self::DecoratedPot,
            Self::Crafter,
            Self::TrialSpawner,
            Self::Vault,
            Self::TestBlock,
            Self::TestInstance,
        ]
    }

    /// Get the Java identifier for this block entity type
    pub fn identifier(&self) -> &'static str {
        match self {
            Self::Furnace => "minecraft:furnace",
            Self::Chest => "minecraft:chest",
            Self::TrappedChest => "minecraft:trapped_chest",
            Self::EnderChest => "minecraft:ender_chest",
            Self::Jukebox => "minecraft:jukebox",
            Self::Dispenser => "minecraft:dispenser",
            Self::Dropper => "minecraft:dropper",
            Self::Sign => "minecraft:sign",
            Self::HangingSign => "minecraft:hanging_sign",
            Self::MobSpawner => "minecraft:mob_spawner",
            Self::CreakingHeart => "minecraft:creaking_heart",
            Self::Piston => "minecraft:piston",
            Self::BrewingStand => "minecraft:brewing_stand",
            Self::EnchantingTable => "minecraft:enchanting_table",
            Self::EndPortal => "minecraft:end_portal",
            Self::Beacon => "minecraft:beacon",
            Self::Skull => "minecraft:skull",
            Self::DaylightDetector => "minecraft:daylight_detector",
            Self::Hopper => "minecraft:hopper",
            Self::Comparator => "minecraft:comparator",
            Self::Banner => "minecraft:banner",
            Self::StructureBlock => "minecraft:structure_block",
            Self::EndGateway => "minecraft:end_gateway",
            Self::CommandBlock => "minecraft:command_block",
            Self::ShulkerBox => "minecraft:shulker_box",
            Self::Bed => "minecraft:bed",
            Self::Conduit => "minecraft:conduit",
            Self::Barrel => "minecraft:barrel",
            Self::Smoker => "minecraft:smoker",
            Self::BlastFurnace => "minecraft:blast_furnace",
            Self::Lectern => "minecraft:lectern",
            Self::Bell => "minecraft:bell",
            Self::Jigsaw => "minecraft:jigsaw",
            Self::Campfire => "minecraft:campfire",
            Self::Beehive => "minecraft:beehive",
            Self::SculkSensor => "minecraft:sculk_sensor",
            Self::CalibratedSculkSensor => "minecraft:calibrated_sculk_sensor",
            Self::SculkCatalyst => "minecraft:sculk_catalyst",
            Self::SculkShrieker => "minecraft:sculk_shrieker",
            Self::ChiseledBookshelf => "minecraft:chiseled_bookshelf",
            Self::BrushableBlock => "minecraft:brushable_block",
            Self::DecoratedPot => "minecraft:decorated_pot",
            Self::Crafter => "minecraft:crafter",
            Self::TrialSpawner => "minecraft:trial_spawner",
            Self::Vault => "minecraft:vault",
            Self::TestBlock => "minecraft:test_block",
            Self::TestInstance => "minecraft:test_instance",
        }
    }
}

/// Block state trait - required for certain block entity operations
pub trait RequiresBlockState: Send + Sync {
    /// Whether this translator requires block state information
    fn requires_block_state(&self) -> bool {
        true
    }
}

/// Trait for blocks that need a block entity tag in Bedrock but not in Java
///
/// Ported from: org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java
pub trait BedrockChunkWantsBlockEntityTag: RequiresBlockState {
    /// Create the NBT tag for this Bedrock-only block entity
    ///
    /// Used during chunk loading for blocks that are block entities
    /// in Bedrock but not in Java Edition.
    fn create_tag(&self, position: (i32, i32, i32), block_state_id: i32) -> Vec<u8>;
}

/// Block entity translator registration info
#[derive(Debug, Clone)]
pub struct BlockEntityInfo {
    /// Block entity types this translator handles
    pub types: Vec<JavaBlockEntityType>,
    /// Whether it requires block state
    pub requires_block_state: bool,
    /// Whether it's a Bedrock-only block entity
    pub bedrock_only: bool,
}

impl BlockEntityInfo {
    /// Create new block entity info
    pub fn new(types: Vec<JavaBlockEntityType>) -> Self {
        Self {
            types,
            requires_block_state: false,
            bedrock_only: false,
        }
    }

    /// Mark as requiring block state
    pub fn with_block_state(mut self) -> Self {
        self.requires_block_state = true;
        self
    }

    /// Mark as Bedrock-only
    pub fn bedrock_only(mut self) -> Self {
        self.bedrock_only = true;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_entity_types() {
        assert!(JavaBlockEntityType::all().len() > 40);
        assert_eq!(JavaBlockEntityType::Chest.identifier(), "minecraft:chest");
    }

    #[test]
    fn test_block_entity_info() {
        let info = BlockEntityInfo::new(vec![JavaBlockEntityType::Chest, JavaBlockEntityType::TrappedChest])
            .with_block_state();
        
        assert_eq!(info.types.len(), 2);
        assert!(info.requires_block_state);
        assert!(!info.bedrock_only);
    }
}
