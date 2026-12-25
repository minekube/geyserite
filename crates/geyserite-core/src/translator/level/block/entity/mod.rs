//! Block entity translators
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/
//! Ported from: org/geysermc/geyser/registry/loader/BlockEntityRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity
//!
//! Block entities are Minecraft's way of storing extra data for blocks that
//! can't fit in the block state alone (signs, chests, command blocks, etc.).
//! `get_block_entity_translator` is the Rust static equivalent of Java's annotation-scanned
//! registry: it maps every annotated type to one shared translator and returns the Java loader's
//! `EmptyBlockEntityTranslator` default for all remaining types.

mod banner;
mod beacon;
mod bed;
mod brushable;
mod campfire;
mod command_block;
mod decorated_pot;
mod double_chest;
mod end_gateway;
mod jigsaw;
mod piston;
mod shelf;
mod shulker_box;
mod sign;
mod skull;
mod spawner;
mod structure_block;
mod trial_spawner;
mod vault;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::text::geyser_locale::GeyserLocale;
use crate::util::{HANGING_SIGN_WIDTH_MAX, SIGN_WIDTH_MAX};

pub use banner::BannerBlockEntityTranslator;
pub use beacon::BeaconBlockEntityTranslator;
pub use bed::{bed_color_from_java_identifier, get_bed_tag, BedBlockEntityTranslator};
pub use brushable::BrushableBlockEntityTranslator;
pub use campfire::CampfireBlockEntityTranslator;
pub use command_block::CommandBlockBlockEntityTranslator;
pub use decorated_pot::DecoratedPotBlockEntityTranslator;
pub use double_chest::DoubleChestBlockEntityTranslator;
pub use end_gateway::EndGatewayBlockEntityTranslator;
pub use jigsaw::JigsawBlockEntityTranslator;
pub use piston::{PistonBlockEntity, PistonBlockEntityTranslator};
pub use shelf::ShelfBlockEntityTranslator;
pub use shulker_box::{BlockFacing, ShulkerBoxBlockEntityTranslator};
pub use sign::SignBlockEntityTranslator;
pub use skull::SkullBlockEntityTranslator;
#[cfg(test)]
pub(crate) use skull::log_skull_profile;
pub use spawner::SpawnerBlockEntityTranslator;
pub use structure_block::{
    StructureBlockBlockEntityTranslator, StructureMirror, StructureRotation,
};
pub use trial_spawner::TrialSpawnerBlockEntityTranslator;
pub use vault::VaultBlockEntityTranslator;

/// Convert Java protocol BlockEntityType to our core BlockEntityType
///
/// Java protocol enum ID -> Core BlockEntityType
pub fn from_java_block_entity_type(
    java_type: geyserite_protocol_java::data::BlockEntityType,
) -> Option<BlockEntityType> {
    use geyserite_protocol_java::data::BlockEntityType as JavaType;
    match java_type {
        JavaType::Furnace => Some(BlockEntityType::Furnace),
        JavaType::Chest => Some(BlockEntityType::Chest),
        JavaType::TrappedChest => Some(BlockEntityType::TrappedChest),
        JavaType::EnderChest => Some(BlockEntityType::EnderChest),
        JavaType::Jukebox => Some(BlockEntityType::Jukebox),
        JavaType::Dispenser => Some(BlockEntityType::Dispenser),
        JavaType::Dropper => Some(BlockEntityType::Dropper),
        JavaType::Sign => Some(BlockEntityType::Sign),
        JavaType::HangingSign => Some(BlockEntityType::HangingSign),
        JavaType::MobSpawner => Some(BlockEntityType::MobSpawner),
        JavaType::CreakingHeart => Some(BlockEntityType::CreakingHeart),
        JavaType::Piston => Some(BlockEntityType::Piston),
        JavaType::BrewingStand => Some(BlockEntityType::BrewingStand),
        JavaType::EnchantingTable => Some(BlockEntityType::EnchantingTable),
        JavaType::EndPortal => Some(BlockEntityType::EndPortal),
        JavaType::Beacon => Some(BlockEntityType::Beacon),
        JavaType::Skull => Some(BlockEntityType::Skull),
        JavaType::DaylightDetector => Some(BlockEntityType::DaylightDetector),
        JavaType::Hopper => Some(BlockEntityType::Hopper),
        JavaType::Comparator => Some(BlockEntityType::Comparator),
        JavaType::Banner => Some(BlockEntityType::Banner),
        JavaType::StructureBlock => Some(BlockEntityType::StructureBlock),
        JavaType::EndGateway => Some(BlockEntityType::EndGateway),
        JavaType::CommandBlock => Some(BlockEntityType::CommandBlock),
        JavaType::ShulkerBox => Some(BlockEntityType::ShulkerBox),
        JavaType::Bed => Some(BlockEntityType::Bed),
        JavaType::Conduit => Some(BlockEntityType::Conduit),
        JavaType::Barrel => Some(BlockEntityType::Barrel),
        JavaType::Smoker => Some(BlockEntityType::Smoker),
        JavaType::BlastFurnace => Some(BlockEntityType::BlastFurnace),
        JavaType::Lectern => Some(BlockEntityType::Lectern),
        JavaType::Bell => Some(BlockEntityType::Bell),
        JavaType::Jigsaw => Some(BlockEntityType::Jigsaw),
        JavaType::Campfire => Some(BlockEntityType::Campfire),
        JavaType::Beehive => Some(BlockEntityType::Beehive),
        JavaType::SculkSensor => Some(BlockEntityType::SculkSensor),
        JavaType::CalibratedSculkSensor => Some(BlockEntityType::CalibratedSculkSensor),
        JavaType::SculkCatalyst => Some(BlockEntityType::SculkCatalyst),
        JavaType::SculkShrieker => Some(BlockEntityType::SculkShrieker),
        JavaType::ChiseledBookshelf => Some(BlockEntityType::ChiseledBookshelf),
        JavaType::DecoratedPot => Some(BlockEntityType::DecoratedPot),
        JavaType::Crafter => Some(BlockEntityType::Crafter),
        JavaType::TrialSpawner => Some(BlockEntityType::TrialSpawner),
        JavaType::Vault => Some(BlockEntityType::Vault),
        JavaType::TestBlock => Some(BlockEntityType::TestBlock),
        JavaType::PotentSulfur => Some(BlockEntityType::PotentSulfur),
        // Types not in our enum (newer entries)
        _ => None,
    }
}

/// Java block entity types
///
/// Based on MCProtocolLib's BlockEntityType enum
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
    Bed = 25,
    Conduit = 26,
    Barrel = 27,
    Smoker = 28,
    BlastFurnace = 29,
    Lectern = 30,
    Bell = 31,
    Jigsaw = 32,
    Campfire = 33,
    Beehive = 34,
    SculkSensor = 35,
    CalibratedSculkSensor = 36,
    SculkCatalyst = 37,
    SculkShrieker = 38,
    ChiseledBookshelf = 39,
    DecoratedPot = 40,
    SuspiciousSand = 41,
    SuspiciousGravel = 42,
    Crafter = 43,
    TrialSpawner = 44,
    Vault = 45,
    TestBlock = 46,
    PotentSulfur = 49,
}

impl BlockEntityType {
    /// Convert a numeric ID to a BlockEntityType
    pub fn from_id(id: u8) -> Option<Self> {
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
            25 => Some(Self::Bed),
            26 => Some(Self::Conduit),
            27 => Some(Self::Barrel),
            28 => Some(Self::Smoker),
            29 => Some(Self::BlastFurnace),
            30 => Some(Self::Lectern),
            31 => Some(Self::Bell),
            32 => Some(Self::Jigsaw),
            33 => Some(Self::Campfire),
            34 => Some(Self::Beehive),
            35 => Some(Self::SculkSensor),
            36 => Some(Self::CalibratedSculkSensor),
            37 => Some(Self::SculkCatalyst),
            38 => Some(Self::SculkShrieker),
            39 => Some(Self::ChiseledBookshelf),
            40 => Some(Self::DecoratedPot),
            41 => Some(Self::SuspiciousSand),
            42 => Some(Self::SuspiciousGravel),
            43 => Some(Self::Crafter),
            44 => Some(Self::TrialSpawner),
            45 => Some(Self::Vault),
            46 => Some(Self::TestBlock),
            49 => Some(Self::PotentSulfur),
            _ => None,
        }
    }

    /// Get the Bedrock block entity ID string for this type
    pub fn bedrock_id(&self) -> &'static str {
        static TRANSLATIONS: OnceLock<HashMap<BlockEntityType, &'static str>> = OnceLock::new();
        let translations = TRANSLATIONS.get_or_init(|| {
            let mut m = HashMap::new();
            m.insert(BlockEntityType::EnchantingTable, "EnchantTable");
            m.insert(BlockEntityType::Jigsaw, "JigsawBlock");
            m.insert(BlockEntityType::Piston, "PistonArm");
            m.insert(BlockEntityType::TrappedChest, "Chest");
            m
        });

        if let Some(id) = translations.get(self) {
            return id;
        }

        // Convert snake_case to PascalCase
        // This is a static match since we know all variants at compile time
        match self {
            BlockEntityType::Furnace => "Furnace",
            BlockEntityType::Chest => "Chest",
            BlockEntityType::TrappedChest => "Chest",
            BlockEntityType::EnderChest => "EnderChest",
            BlockEntityType::Jukebox => "Jukebox",
            BlockEntityType::Dispenser => "Dispenser",
            BlockEntityType::Dropper => "Dropper",
            BlockEntityType::Sign => "Sign",
            BlockEntityType::HangingSign => "HangingSign",
            BlockEntityType::MobSpawner => "MobSpawner",
            BlockEntityType::CreakingHeart => "CreakingHeart",
            BlockEntityType::Piston => "PistonArm",
            BlockEntityType::BrewingStand => "BrewingStand",
            BlockEntityType::EnchantingTable => "EnchantTable",
            BlockEntityType::EndPortal => "EndPortal",
            BlockEntityType::Beacon => "Beacon",
            BlockEntityType::Skull => "Skull",
            BlockEntityType::DaylightDetector => "DaylightDetector",
            BlockEntityType::Hopper => "Hopper",
            BlockEntityType::Comparator => "Comparator",
            BlockEntityType::Banner => "Banner",
            BlockEntityType::StructureBlock => "StructureBlock",
            BlockEntityType::EndGateway => "EndGateway",
            BlockEntityType::CommandBlock => "CommandBlock",
            BlockEntityType::ShulkerBox => "ShulkerBox",
            BlockEntityType::Bed => "Bed",
            BlockEntityType::Conduit => "Conduit",
            BlockEntityType::Barrel => "Barrel",
            BlockEntityType::Smoker => "Smoker",
            BlockEntityType::BlastFurnace => "BlastFurnace",
            BlockEntityType::Lectern => "Lectern",
            BlockEntityType::Bell => "Bell",
            BlockEntityType::Jigsaw => "JigsawBlock",
            BlockEntityType::Campfire => "Campfire",
            BlockEntityType::Beehive => "Beehive",
            BlockEntityType::SculkSensor => "SculkSensor",
            BlockEntityType::CalibratedSculkSensor => "CalibratedSculkSensor",
            BlockEntityType::SculkCatalyst => "SculkCatalyst",
            BlockEntityType::SculkShrieker => "SculkShrieker",
            BlockEntityType::ChiseledBookshelf => "ChiseledBookshelf",
            BlockEntityType::DecoratedPot => "DecoratedPot",
            BlockEntityType::SuspiciousSand => "SuspiciousSand",
            BlockEntityType::SuspiciousGravel => "SuspiciousGravel",
            BlockEntityType::Crafter => "Crafter",
            BlockEntityType::TrialSpawner => "TrialSpawner",
            BlockEntityType::Vault => "Vault",
            BlockEntityType::TestBlock => "TestBlock",
            BlockEntityType::PotentSulfur => "PotentSulfurBlock",
        }
    }
}

/// Trait for translating block entity data from Java to Bedrock
///
/// Ported from: org/geysermc/geyser/translator/level/block/entity/BlockEntityTranslator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/BlockEntityTranslator.java
pub trait BlockEntityTranslator: Send + Sync {
    /// Translate the Java NBT to Bedrock NBT for this block entity
    ///
    /// The bedrockNbt builder already has base fields (id, x, y, z).
    /// Implementations add type-specific fields.
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    );
}

impl dyn BlockEntityTranslator {
    /// Gets the complete block entity tag for translation
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `entity_type` - The block entity type
    /// * `x`, `y`, `z` - Block position
    /// * `java_nbt` - Optional Java NBT data
    /// * `block_state` - Java block state ID
    ///
    /// # Returns
    /// The complete Bedrock block entity NBT
    pub fn get_block_entity_tag(
        &self,
        session: &crate::session::GeyserSession,
        entity_type: BlockEntityType,
        x: i32,
        y: i32,
        z: i32,
        java_nbt: Option<&nbtx::Value>,
        block_state: i32,
    ) -> BlockEntityNbtBuilder {
        let mut tag_builder = get_constant_bedrock_tag_from_type(entity_type, x, y, z).with_locale(session.locale());

        // Always process tags if the block state is part of the tag
        // (see: banner base colors) or if Java NBT exists
        if java_nbt.is_some() || self.requires_block_state() {
            self.translate_tag(java_nbt, block_state, &mut tag_builder);
        }

        tag_builder
    }

    /// Checks if this translator requires block state
    ///
    /// Default implementation returns false. Override if implementing RequiresBlockState.
    fn requires_block_state(&self) -> bool {
        false
    }
}

/// Gets a constant Bedrock block entity tag with base fields
///
/// # Arguments
/// * `entity_type` - The block entity type
/// * `x`, `y`, `z` - Block position
///
/// # Returns
/// A builder with id, x, y, z fields set
pub fn get_constant_bedrock_tag_from_type(
    entity_type: BlockEntityType,
    x: i32,
    y: i32,
    z: i32,
) -> BlockEntityNbtBuilder {
    get_constant_bedrock_tag(entity_type.bedrock_id(), x, y, z)
}

/// Gets a constant Bedrock block entity tag with base fields
///
/// # Arguments
/// * `bedrock_id` - The Bedrock block entity identifier
/// * `position` - Block position vector
///
/// # Returns
/// A builder with id, x, y, z fields set
pub fn get_constant_bedrock_tag_vec(
    bedrock_id: &str,
    position: (i32, i32, i32),
) -> BlockEntityNbtBuilder {
    get_constant_bedrock_tag(bedrock_id, position.0, position.1, position.2)
}

/// Gets a constant Bedrock block entity tag with base fields
///
/// # Arguments
/// * `bedrock_id` - The Bedrock block entity identifier
/// * `x`, `y`, `z` - Block position
///
/// # Returns
/// A builder with id, x, y, z fields set
pub fn get_constant_bedrock_tag(bedrock_id: &str, x: i32, y: i32, z: i32) -> BlockEntityNbtBuilder {
    BlockEntityNbtBuilder {
        id: bedrock_id.to_string(),
        x,
        y,
        z,
        fields: Vec::new(),
        locale: GeyserLocale::get_default_locale(),
    }
}

/// Marker trait for block entity translators that require block state
///
/// Ported from: RequiresBlockState.java
pub trait RequiresBlockState: BlockEntityTranslator {}

/// Trait for blocks that are block entities in Bedrock but not in Java
///
/// Ported from: BedrockChunkWantsBlockEntityTag.java
///
/// Implemented only if a block is a block entity in Bedrock and not Java Edition.
/// Used during chunk loading and individual block updates to create Bedrock-only block entity
/// tags.
pub trait BedrockChunkWantsBlockEntityTag: RequiresBlockState {
    /// Get the tag of the Bedrock-only block entity
    ///
    /// Used during chunk loading and individual block updates.
    ///
    /// # Arguments
    /// * `x`, `y`, `z` - Bedrock position of block
    /// * `block_state` - Java block state ID
    ///
    /// # Returns
    /// Bedrock block entity NBT
    fn create_tag(&self, x: i32, y: i32, z: i32, block_state: i32) -> BlockEntityNbtBuilder;
}

/// Builder for block entity NBT data
///
/// Provides a simple interface for adding fields to block entity NBT.
pub struct BlockEntityNbtBuilder {
    /// The block entity ID (e.g., "Chest", "Sign")
    pub id: String,
    /// X coordinate
    pub x: i32,
    /// Y coordinate
    pub y: i32,
    /// Z coordinate
    pub z: i32,
    /// Additional fields
    pub fields: Vec<(String, NbtValue)>,
    /// The language of the player, for the texts of the block entity
    pub locale: String,
}

/// Simple NBT value representation for block entity data
#[derive(Debug, Clone)]
pub enum NbtValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    ByteArray(Vec<i8>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
    List(Vec<NbtValue>),
    Compound(Vec<(String, NbtValue)>),
}

impl BlockEntityNbtBuilder {
    /// Create a new builder with the base fields
    pub fn new(block_entity_type: BlockEntityType, x: i32, y: i32, z: i32) -> Self {
        Self {
            id: block_entity_type.bedrock_id().to_string(),
            x,
            y,
            z,
            fields: Vec::new(),
            locale: GeyserLocale::get_default_locale(),
        }
    }

    /// Sets the language of the player
    pub fn with_locale(mut self, locale: String) -> Self {
        self.locale = locale;
        self
    }

    /// Add a byte field
    pub fn put_byte(&mut self, name: impl Into<String>, value: i8) {
        self.fields.push((name.into(), NbtValue::Byte(value)));
    }

    /// Add a short field
    pub fn put_short(&mut self, name: impl Into<String>, value: i16) {
        self.fields.push((name.into(), NbtValue::Short(value)));
    }

    /// Add an int field
    pub fn put_int(&mut self, name: impl Into<String>, value: i32) {
        self.fields.push((name.into(), NbtValue::Int(value)));
    }

    /// Add a long field
    pub fn put_long(&mut self, name: impl Into<String>, value: i64) {
        self.fields.push((name.into(), NbtValue::Long(value)));
    }

    /// Add a float field
    pub fn put_float(&mut self, name: impl Into<String>, value: f32) {
        self.fields.push((name.into(), NbtValue::Float(value)));
    }

    /// Add a double field
    pub fn put_double(&mut self, name: impl Into<String>, value: f64) {
        self.fields.push((name.into(), NbtValue::Double(value)));
    }

    /// Add a string field
    pub fn put_string(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.fields
            .push((name.into(), NbtValue::String(value.into())));
    }

    /// Add a boolean field (stored as byte)
    pub fn put_bool(&mut self, name: impl Into<String>, value: bool) {
        self.put_byte(name, if value { 1 } else { 0 });
    }

    /// Add a list field
    pub fn put_list(&mut self, name: impl Into<String>, values: Vec<NbtValue>) {
        self.fields.push((name.into(), NbtValue::List(values)));
    }

    /// Add a compound field
    pub fn put_compound(&mut self, name: impl Into<String>, fields: Vec<(String, NbtValue)>) {
        self.fields.push((name.into(), NbtValue::Compound(fields)));
    }

    /// Convert to nbtx::Value::Compound for serialization
    pub fn to_nbt_value(&self) -> nbtx::Value {
        let mut compound = HashMap::new();

        // Add base fields
        compound.insert("id".to_string(), nbtx::Value::String(self.id.clone()));
        compound.insert("x".to_string(), nbtx::Value::Int(self.x));
        compound.insert("y".to_string(), nbtx::Value::Int(self.y));
        compound.insert("z".to_string(), nbtx::Value::Int(self.z));
        // Bedrock requires isMovable field
        compound.insert("isMovable".to_string(), nbtx::Value::Byte(1));

        // Add additional fields
        for (name, value) in &self.fields {
            compound.insert(name.clone(), convert_nbt_value(value));
        }

        nbtx::Value::Compound(compound)
    }

    /// Serialize to Bedrock NBT bytes (network little-endian format)
    pub fn to_bytes(&self) -> Result<Vec<u8>, nbtx::NbtError> {
        nbtx::to_net_bytes(&self.to_nbt_value())
    }
}

/// Convert our NbtValue to nbtx::Value
fn convert_nbt_value(value: &NbtValue) -> nbtx::Value {
    match value {
        NbtValue::Byte(v) => nbtx::Value::Byte(*v),
        NbtValue::Short(v) => nbtx::Value::Short(*v),
        NbtValue::Int(v) => nbtx::Value::Int(*v),
        NbtValue::Long(v) => nbtx::Value::Long(*v),
        NbtValue::Float(v) => nbtx::Value::Float(*v),
        NbtValue::Double(v) => nbtx::Value::Double(*v),
        NbtValue::String(v) => nbtx::Value::String(v.clone()),
        NbtValue::ByteArray(v) => nbtx::Value::ByteArray(v.iter().map(|&x| x as u8).collect()),
        NbtValue::IntArray(v) => nbtx::Value::IntArray(v.clone()),
        NbtValue::LongArray(v) => nbtx::Value::LongArray(v.clone()),
        NbtValue::List(v) => nbtx::Value::List(v.iter().map(convert_nbt_value).collect()),
        NbtValue::Compound(fields) => {
            let mut map = HashMap::new();
            for (name, val) in fields {
                map.insert(name.clone(), convert_nbt_value(val));
            }
            nbtx::Value::Compound(map)
        }
    }
}

/// Empty block entity translator - used for block entities that don't need special translation
pub struct EmptyBlockEntityTranslator;

impl BlockEntityTranslator for EmptyBlockEntityTranslator {
    fn translate_tag(
        &self,
        _java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        _builder: &mut BlockEntityNbtBuilder,
    ) {
        // No additional fields needed
    }
}

/// Get the block entity translator for a given type
pub fn get_block_entity_translator(
    block_entity_type: BlockEntityType,
) -> &'static dyn BlockEntityTranslator {
    static EMPTY: EmptyBlockEntityTranslator = EmptyBlockEntityTranslator;
    static BANNER: BannerBlockEntityTranslator = BannerBlockEntityTranslator;
    static BEACON: BeaconBlockEntityTranslator = BeaconBlockEntityTranslator;
    static BED: BedBlockEntityTranslator = BedBlockEntityTranslator;
    static BRUSHABLE: BrushableBlockEntityTranslator = BrushableBlockEntityTranslator;
    static CAMPFIRE: CampfireBlockEntityTranslator = CampfireBlockEntityTranslator;
    static COMMAND_BLOCK: CommandBlockBlockEntityTranslator = CommandBlockBlockEntityTranslator;
    static DECORATED_POT: DecoratedPotBlockEntityTranslator = DecoratedPotBlockEntityTranslator;
    static DOUBLE_CHEST: DoubleChestBlockEntityTranslator = DoubleChestBlockEntityTranslator;
    static END_GATEWAY: EndGatewayBlockEntityTranslator = EndGatewayBlockEntityTranslator;
    static JIGSAW: JigsawBlockEntityTranslator = JigsawBlockEntityTranslator;
    static PISTON: PistonBlockEntityTranslator = PistonBlockEntityTranslator;
    static SHELF: ShelfBlockEntityTranslator = ShelfBlockEntityTranslator;
    static SHULKER_BOX: ShulkerBoxBlockEntityTranslator = ShulkerBoxBlockEntityTranslator;
    static SIGN: SignBlockEntityTranslator =
        SignBlockEntityTranslator { width_max: SIGN_WIDTH_MAX };
    static HANGING_SIGN: SignBlockEntityTranslator =
        SignBlockEntityTranslator { width_max: HANGING_SIGN_WIDTH_MAX };
    static SKULL: SkullBlockEntityTranslator = SkullBlockEntityTranslator;
    static SPAWNER: SpawnerBlockEntityTranslator = SpawnerBlockEntityTranslator;
    static STRUCTURE_BLOCK: StructureBlockBlockEntityTranslator =
        StructureBlockBlockEntityTranslator;
    static TRIAL_SPAWNER: TrialSpawnerBlockEntityTranslator = TrialSpawnerBlockEntityTranslator;
    static VAULT: VaultBlockEntityTranslator = VaultBlockEntityTranslator;

    match block_entity_type {
        BlockEntityType::Banner => &BANNER,
        BlockEntityType::Beacon => &BEACON,
        BlockEntityType::Bed => &BED,
        BlockEntityType::Campfire => &CAMPFIRE,
        BlockEntityType::Chest | BlockEntityType::TrappedChest => &DOUBLE_CHEST,
        BlockEntityType::ChiseledBookshelf => &SHELF,
        BlockEntityType::CommandBlock => &COMMAND_BLOCK,
        BlockEntityType::DecoratedPot => &DECORATED_POT,
        BlockEntityType::EndGateway => &END_GATEWAY,
        BlockEntityType::Jigsaw => &JIGSAW,
        BlockEntityType::MobSpawner => &SPAWNER,
        BlockEntityType::Piston => &PISTON,
        BlockEntityType::ShulkerBox => &SHULKER_BOX,
        BlockEntityType::Sign => &SIGN,
        BlockEntityType::HangingSign => &HANGING_SIGN,
        BlockEntityType::Skull => &SKULL,
        BlockEntityType::StructureBlock => &STRUCTURE_BLOCK,
        BlockEntityType::SuspiciousSand | BlockEntityType::SuspiciousGravel => &BRUSHABLE,
        BlockEntityType::TrialSpawner => &TRIAL_SPAWNER,
        BlockEntityType::Vault => &VAULT,
        _ => &EMPTY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_entity_type_from_id() {
        assert_eq!(BlockEntityType::from_id(0), Some(BlockEntityType::Furnace));
        assert_eq!(BlockEntityType::from_id(1), Some(BlockEntityType::Chest));
        assert_eq!(
            BlockEntityType::from_id(23),
            Some(BlockEntityType::CommandBlock)
        );
        assert_eq!(
            BlockEntityType::from_id(49),
            Some(BlockEntityType::PotentSulfur)
        );
        assert_eq!(BlockEntityType::from_id(255), None);
    }

    #[test]
    fn test_bedrock_id() {
        assert_eq!(BlockEntityType::Chest.bedrock_id(), "Chest");
        assert_eq!(
            BlockEntityType::EnchantingTable.bedrock_id(),
            "EnchantTable"
        );
        assert_eq!(BlockEntityType::Jigsaw.bedrock_id(), "JigsawBlock");
        assert_eq!(BlockEntityType::Piston.bedrock_id(), "PistonArm");
        assert_eq!(BlockEntityType::TrappedChest.bedrock_id(), "Chest");
        assert_eq!(
            BlockEntityType::PotentSulfur.bedrock_id(),
            "PotentSulfurBlock"
        );
    }

    #[test]
    fn static_lookup_matches_loader_registration_and_empty_default() {
        let chest = get_block_entity_translator(BlockEntityType::Chest);
        let trapped_chest = get_block_entity_translator(BlockEntityType::TrappedChest);
        let furnace = get_block_entity_translator(BlockEntityType::Furnace);
        let enchantment_table = get_block_entity_translator(BlockEntityType::EnchantingTable);

        assert!(std::ptr::eq(chest, trapped_chest));
        assert!(std::ptr::eq(furnace, enchantment_table));
        assert!(!std::ptr::eq(chest, furnace));
    }

    #[test]
    fn test_builder() {
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Chest, 10, 64, -20);
        builder.put_string("CustomName", "My Chest");
        builder.put_bool("Findable", true);

        assert_eq!(builder.id, "Chest");
        assert_eq!(builder.x, 10);
        assert_eq!(builder.y, 64);
        assert_eq!(builder.z, -20);
        assert_eq!(builder.fields.len(), 2);
    }
}
