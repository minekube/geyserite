//! Entity definitions registry
//!
//! Ported from:
//! - org/geysermc/geyser/entity/EntityDefinition.java
//! - org/geysermc/geyser/entity/EntityDefinitions.java
//! - org/geysermc/geyser/entity/type/Leashable.java
//!
//! Links:
//! - https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/EntityDefinition.java
//! - https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/EntityDefinitions.java
//!
//! Maps Java EntityType to Bedrock entity identifiers and properties.

use std::collections::HashMap;

use once_cell::sync::Lazy;

/// Java entity types
///
/// Based on MCProtocolLib's EntityType enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum JavaEntityType {
    // Common entities (order matters - matches Java enum ordinal)
    AreaEffectCloud = 0,
    ArmorStand = 1,
    Arrow = 2,
    Axolotl = 3,
    Bat = 4,
    Bee = 5,
    Blaze = 6,
    BlockDisplay = 7,
    Boat = 8,
    Bogged = 9,
    Breeze = 10,
    BreezeWindCharge = 11,
    Camel = 12,
    Cat = 13,
    CaveSpider = 14,
    ChestBoat = 15,
    ChestMinecart = 16,
    Chicken = 17,
    Cod = 18,
    CommandBlockMinecart = 19,
    Cow = 20,
    Creaking = 21,
    CreakingTransient = 22,
    Creeper = 23,
    Dolphin = 24,
    Donkey = 25,
    DragonFireball = 26,
    Drowned = 27,
    Egg = 28,
    ElderGuardian = 29,
    EndCrystal = 30,
    EnderDragon = 31,
    EnderPearl = 32,
    Enderman = 33,
    Endermite = 34,
    Evoker = 35,
    EvokerFangs = 36,
    ExperienceBottle = 37,
    ExperienceOrb = 38,
    EyeOfEnder = 39,
    FallingBlock = 40,
    Fireball = 41,
    FireworkRocket = 42,
    FishingBobber = 43,
    Fox = 44,
    Frog = 45,
    FurnaceMinecart = 46,
    Ghast = 47,
    Giant = 48,
    GlowItemFrame = 49,
    GlowSquid = 50,
    Goat = 51,
    Guardian = 52,
    HappyGhast = 53,
    Hoglin = 54,
    HopperMinecart = 55,
    Horse = 56,
    Husk = 57,
    Illusioner = 58,
    Interaction = 59,
    IronGolem = 60,
    Item = 61,
    ItemDisplay = 62,
    ItemFrame = 63,
    LeashKnot = 64,
    LightningBolt = 65,
    LingeringPotion = 66,
    Llama = 67,
    LlamaSpit = 68,
    MagmaCube = 69,
    Marker = 70,
    Minecart = 71,
    Mooshroom = 72,
    Mule = 73,
    Ocelot = 74,
    OminousItemSpawner = 75,
    Painting = 76,
    Panda = 77,
    Parrot = 78,
    Phantom = 79,
    Pig = 80,
    Piglin = 81,
    PiglinBrute = 82,
    Pillager = 83,
    Player = 84,
    PolarBear = 85,
    Potion = 86,
    Pufferfish = 87,
    Rabbit = 88,
    Ravager = 89,
    Salmon = 90,
    Sheep = 91,
    Shulker = 92,
    ShulkerBullet = 93,
    Silverfish = 94,
    Skeleton = 95,
    SkeletonHorse = 96,
    Slime = 97,
    SmallFireball = 98,
    Sniffer = 99,
    SnowGolem = 100,
    Snowball = 101,
    SpawnerMinecart = 102,
    SpectralArrow = 103,
    Spider = 104,
    Squid = 105,
    Stray = 106,
    Strider = 107,
    Tadpole = 108,
    TextDisplay = 109,
    Tnt = 110,
    TntMinecart = 111,
    TraderLlama = 112,
    Trident = 113,
    TropicalFish = 114,
    Turtle = 115,
    Vex = 116,
    Villager = 117,
    Vindicator = 118,
    WanderingTrader = 119,
    Warden = 120,
    WindCharge = 121,
    Witch = 122,
    Wither = 123,
    WitherSkeleton = 124,
    WitherSkull = 125,
    Wolf = 126,
    Zoglin = 127,
    Zombie = 128,
    ZombieHorse = 129,
    ZombieVillager = 130,
    ZombifiedPiglin = 131,
    Allay = 132,
    Armadillo = 133,
    /// Nautilus - see `EntityDefinitions.NAUTILUS` (`.identifier("minecraft:nautilus")`) in
    /// upstream Java. Previously unmapped here ("not in Bedrock yet"), which was stale: the
    /// Bedrock identifier has existed since before upstream commit 5b19852c9.
    Nautilus = 134,
    /// Zombie Nautilus - see `EntityDefinitions.ZOMBIE_NAUTILUS` in upstream Java. Same
    /// staleness as `Nautilus` above.
    ZombieNautilus = 135,
    /// Sulfur Cube - new mob in the 26.2 "Chaos Cubed" diamond merge
    /// (`VanillaEntities.SULFUR_CUBE` in upstream Java, `entity/type/living/monster/cubemob/
    /// SulfurCubeEntity.java`). A `Slime`/`MagmaCube` sibling ("cube mob") that also extends
    /// `AgeableEntity` (unlike Slime/MagmaCube's pre-26.2 ancestry) - see the metadata index
    /// shift documented in `entity/metadata.rs`.
    SulfurCube = 136,
}

impl JavaEntityType {
    /// Try to create from a Java protocol entity type ID (MCProtocolLib ordinal).
    ///
    /// The protocol IDs use alphabetical ordering with boat variants etc.,
    /// which differs from our internal enum ordering. This maps protocol IDs
    /// to our JavaEntityType variants.
    pub fn from_id(id: i32) -> Option<Self> {
        // Map from MCProtocolLib EntityType ordinal → JavaEntityType
        // See geyserite-protocol-java/src/data/entity_type.rs for the protocol enum
        match id {
            0 => Some(Self::Boat),      // AcaciaBoat
            1 => Some(Self::ChestBoat), // AcaciaChestBoat
            2 => Some(Self::Allay),
            3 => Some(Self::AreaEffectCloud),
            4 => Some(Self::Armadillo),
            5 => Some(Self::ArmorStand),
            6 => Some(Self::Arrow),
            7 => Some(Self::Axolotl),
            8 => Some(Self::ChestBoat), // BambooChestRaft
            9 => Some(Self::Boat),      // BambooRaft
            10 => Some(Self::Bat),
            11 => Some(Self::Bee),
            12 => Some(Self::Boat),      // BirchBoat
            13 => Some(Self::ChestBoat), // BirchChestBoat
            14 => Some(Self::Blaze),
            15 => Some(Self::BlockDisplay),
            16 => Some(Self::Bogged),
            17 => Some(Self::Breeze),
            18 => Some(Self::BreezeWindCharge),
            19 => Some(Self::Camel),
            20 => None, // CamelHusk (new, no mapping yet)
            21 => Some(Self::Cat),
            22 => Some(Self::CaveSpider),
            23 => Some(Self::Boat),      // CherryBoat
            24 => Some(Self::ChestBoat), // CherryChestBoat
            25 => Some(Self::ChestMinecart),
            26 => Some(Self::Chicken),
            27 => Some(Self::Cod),
            28 => None, // CopperGolem (not in Bedrock)
            29 => Some(Self::CommandBlockMinecart),
            30 => Some(Self::Cow),
            31 => Some(Self::Creaking),
            32 => Some(Self::Creeper),
            33 => Some(Self::Boat),      // DarkOakBoat
            34 => Some(Self::ChestBoat), // DarkOakChestBoat
            35 => Some(Self::Dolphin),
            36 => Some(Self::Donkey),
            37 => Some(Self::DragonFireball),
            38 => Some(Self::Drowned),
            39 => Some(Self::Egg),
            40 => Some(Self::ElderGuardian),
            41 => Some(Self::Enderman),
            42 => Some(Self::Endermite),
            43 => Some(Self::EnderDragon),
            44 => Some(Self::EnderPearl),
            45 => Some(Self::EndCrystal),
            46 => Some(Self::Evoker),
            47 => Some(Self::EvokerFangs),
            48 => Some(Self::ExperienceBottle),
            49 => Some(Self::ExperienceOrb),
            50 => Some(Self::EyeOfEnder),
            51 => Some(Self::FallingBlock),
            52 => Some(Self::Fireball),
            53 => Some(Self::FireworkRocket),
            54 => Some(Self::Fox),
            55 => Some(Self::Frog),
            56 => Some(Self::FurnaceMinecart),
            57 => Some(Self::Ghast),
            58 => Some(Self::HappyGhast),
            59 => Some(Self::Giant),
            60 => Some(Self::GlowItemFrame),
            61 => Some(Self::GlowSquid),
            62 => Some(Self::Goat),
            63 => Some(Self::Guardian),
            64 => Some(Self::Hoglin),
            65 => Some(Self::HopperMinecart),
            66 => Some(Self::Horse),
            67 => Some(Self::Husk),
            68 => Some(Self::Illusioner),
            69 => Some(Self::Interaction),
            70 => Some(Self::IronGolem),
            71 => Some(Self::Item),
            72 => Some(Self::ItemDisplay),
            73 => Some(Self::ItemFrame),
            74 => Some(Self::Boat),      // JungleBoat
            75 => Some(Self::ChestBoat), // JungleChestBoat
            76 => Some(Self::LeashKnot),
            77 => Some(Self::LightningBolt),
            78 => Some(Self::Llama),
            79 => Some(Self::LlamaSpit),
            80 => Some(Self::MagmaCube),
            81 => Some(Self::Boat),      // MangroveBoat
            82 => Some(Self::ChestBoat), // MangroveChestBoat
            83 => None,                  // Mannequin (not in Bedrock yet)
            84 => Some(Self::Marker),
            85 => Some(Self::Minecart),
            86 => Some(Self::Mooshroom),
            87 => Some(Self::Mule),
            88 => Some(Self::Nautilus),
            89 => Some(Self::Boat),      // OakBoat
            90 => Some(Self::ChestBoat), // OakChestBoat
            91 => Some(Self::Ocelot),
            92 => Some(Self::OminousItemSpawner),
            93 => Some(Self::Painting),
            94 => Some(Self::Boat),      // PaleOakBoat
            95 => Some(Self::ChestBoat), // PaleOakChestBoat
            96 => Some(Self::Panda),
            97 => None, // Parched (not in Bedrock yet)
            98 => Some(Self::Parrot),
            99 => Some(Self::Phantom),
            100 => Some(Self::Pig),
            101 => Some(Self::Piglin),
            102 => Some(Self::PiglinBrute),
            103 => Some(Self::Pillager),
            104 => Some(Self::PolarBear),
            105 => Some(Self::Potion), // SplashPotion
            106 => Some(Self::LingeringPotion),
            107 => Some(Self::Pufferfish),
            108 => Some(Self::Rabbit),
            109 => Some(Self::Ravager),
            110 => Some(Self::Salmon),
            111 => Some(Self::Sheep),
            112 => Some(Self::Shulker),
            113 => Some(Self::ShulkerBullet),
            114 => Some(Self::Silverfish),
            115 => Some(Self::Skeleton),
            116 => Some(Self::SkeletonHorse),
            117 => Some(Self::Slime),
            118 => Some(Self::SmallFireball),
            119 => Some(Self::Sniffer),
            120 => Some(Self::Snowball),
            121 => Some(Self::SnowGolem),
            122 => Some(Self::SpawnerMinecart),
            123 => Some(Self::SpectralArrow),
            124 => Some(Self::Spider),
            125 => Some(Self::Boat),      // SpruceBoat
            126 => Some(Self::ChestBoat), // SpruceChestBoat
            127 => Some(Self::Squid),
            128 => Some(Self::Stray),
            129 => Some(Self::Strider),
            130 => Some(Self::SulfurCube),
            131 => Some(Self::Tadpole),
            132 => Some(Self::TextDisplay),
            133 => Some(Self::Tnt),
            134 => Some(Self::TntMinecart),
            135 => Some(Self::TraderLlama),
            136 => Some(Self::Trident),
            137 => Some(Self::TropicalFish),
            138 => Some(Self::Turtle),
            139 => Some(Self::Vex),
            140 => Some(Self::Villager),
            141 => Some(Self::Vindicator),
            142 => Some(Self::WanderingTrader),
            143 => Some(Self::Warden),
            144 => Some(Self::WindCharge),
            145 => Some(Self::Witch),
            146 => Some(Self::Wither),
            147 => Some(Self::WitherSkeleton),
            148 => Some(Self::WitherSkull),
            149 => Some(Self::Wolf),
            150 => Some(Self::Zoglin),
            151 => Some(Self::Zombie),
            152 => Some(Self::ZombieHorse),
            153 => Some(Self::ZombieNautilus),
            154 => Some(Self::ZombieVillager),
            155 => Some(Self::ZombifiedPiglin),
            156 => Some(Self::Player),
            157 => Some(Self::FishingBobber),
            _ => None,
        }
    }

    /// Check if this entity type is a horse-like entity (AbstractHorseEntity in Java)
    ///
    /// These entities cause issues when motion packets are sent while a player is riding them.
    pub fn is_horse_like(&self) -> bool {
        matches!(
            self,
            JavaEntityType::Horse
                | JavaEntityType::Donkey
                | JavaEntityType::Mule
                | JavaEntityType::SkeletonHorse
                | JavaEntityType::ZombieHorse
                | JavaEntityType::Llama
                | JavaEntityType::TraderLlama
                | JavaEntityType::Camel
        )
    }

    /// Whether it's an `AbstractNautilusEntity` in Java Geyser
    pub fn is_nautilus(self) -> bool {
        matches!(self, Self::Nautilus | Self::ZombieNautilus)
    }

    /// Check if this is an Item entity
    pub fn is_item(&self) -> bool {
        matches!(self, JavaEntityType::Item)
    }

    /// Check if this entity type is a living entity (extends LivingEntity in Java).
    ///
    /// Non-living entities are: projectiles, items, vehicles, area effect clouds,
    /// experience orbs, TNT, falling blocks, etc.
    pub fn is_living(&self) -> bool {
        !matches!(
            self,
            JavaEntityType::Item
                | JavaEntityType::ExperienceOrb
                | JavaEntityType::AreaEffectCloud
                | JavaEntityType::Arrow
                | JavaEntityType::SpectralArrow
                | JavaEntityType::Trident
                | JavaEntityType::SmallFireball
                | JavaEntityType::Fireball
                | JavaEntityType::DragonFireball
                | JavaEntityType::WitherSkull
                | JavaEntityType::ShulkerBullet
                | JavaEntityType::LlamaSpit
                | JavaEntityType::Snowball
                | JavaEntityType::Egg
                | JavaEntityType::EnderPearl
                | JavaEntityType::EyeOfEnder
                | JavaEntityType::Potion
                | JavaEntityType::FireworkRocket
                | JavaEntityType::FishingBobber
                | JavaEntityType::Tnt
                | JavaEntityType::FallingBlock
                | JavaEntityType::Boat
                | JavaEntityType::ChestBoat
                | JavaEntityType::Minecart
                | JavaEntityType::ChestMinecart
                | JavaEntityType::CommandBlockMinecart
                | JavaEntityType::FurnaceMinecart
                | JavaEntityType::HopperMinecart
                | JavaEntityType::SpawnerMinecart
                | JavaEntityType::TntMinecart
                | JavaEntityType::Painting
                | JavaEntityType::ItemFrame
                | JavaEntityType::GlowItemFrame
                | JavaEntityType::LeashKnot
                | JavaEntityType::EndCrystal
                | JavaEntityType::EvokerFangs
                | JavaEntityType::LightningBolt
                | JavaEntityType::WindCharge
                | JavaEntityType::BreezeWindCharge
                | JavaEntityType::OminousItemSpawner
                | JavaEntityType::Interaction
                | JavaEntityType::TextDisplay
                | JavaEntityType::BlockDisplay
                | JavaEntityType::ItemDisplay
                | JavaEntityType::Marker
        )
    }

    /// Whether Java's live entity implementation implements `Leashable`.
    ///
    /// At fac896ef3 every `MobEntity` implements `Leashable`, as does
    /// `BoatEntity`; `PlayerEntity` and `ArmorStandEntity` are living but do
    /// not. The generic Rust cached-entity representation uses this canonical
    /// type classification in place of Java's `instanceof Leashable` check.
    pub fn is_leashable(&self) -> bool {
        matches!(self, Self::Boat | Self::ChestBoat)
            || (self.is_living() && !matches!(self, Self::Player | Self::ArmorStand))
    }
}

/// Entity definition - maps Java entity to Bedrock properties
#[derive(Clone)]
pub struct EntityDefinition {
    /// Java entity type
    pub entity_type: JavaEntityType,
    /// Bedrock identifier (e.g., "minecraft:creeper")
    pub identifier: &'static str,
    /// Entity width (for hitbox)
    pub width: f32,
    /// Entity height (for hitbox)
    pub height: f32,
    /// Y offset for entity position
    pub offset: f32,
}

impl EntityDefinition {
    /// Create a new entity definition
    pub const fn new(
        entity_type: JavaEntityType,
        identifier: &'static str,
        width: f32,
        height: f32,
        offset: f32,
    ) -> Self {
        Self {
            entity_type,
            identifier,
            width,
            height,
            offset,
        }
    }

    /// Create with same width and height
    pub const fn new_square(
        entity_type: JavaEntityType,
        identifier: &'static str,
        size: f32,
        offset: f32,
    ) -> Self {
        Self::new(entity_type, identifier, size, size, offset)
    }
}

/// Entity definitions registry
///
/// Maps Java EntityType to EntityDefinition.
pub struct EntityDefinitions {
    definitions: HashMap<JavaEntityType, EntityDefinition>,
}

impl EntityDefinitions {
    /// Create a new registry with all entity definitions
    pub fn new() -> Self {
        let mut definitions = HashMap::new();

        // Define all entities
        // Based on Geyser's EntityDefinitions.java

        // The offset is the one Bedrock has in the position of players
        definitions.insert(
            JavaEntityType::Player,
            EntityDefinition::new(JavaEntityType::Player, "minecraft:player", 0.6, 1.8, 1.62001),
        );

        // Items and objects
        definitions.insert(
            JavaEntityType::Item,
            EntityDefinition::new_square(JavaEntityType::Item, "minecraft:item", 0.25, 0.125),
        );
        definitions.insert(
            JavaEntityType::ExperienceOrb,
            EntityDefinition::new_square(
                JavaEntityType::ExperienceOrb,
                "minecraft:xp_orb",
                0.5,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::FallingBlock,
            EntityDefinition::new_square(
                JavaEntityType::FallingBlock,
                "minecraft:falling_block",
                0.98,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Tnt,
            EntityDefinition::new_square(JavaEntityType::Tnt, "minecraft:tnt", 0.98, 0.49),
        );
        definitions.insert(
            JavaEntityType::ArmorStand,
            EntityDefinition::new(
                JavaEntityType::ArmorStand,
                "minecraft:armor_stand",
                0.5,
                1.975,
                0.0,
            ),
        );

        // Projectiles
        definitions.insert(
            JavaEntityType::Arrow,
            EntityDefinition::new_square(JavaEntityType::Arrow, "minecraft:arrow", 0.25, 0.0),
        );
        definitions.insert(
            JavaEntityType::SpectralArrow,
            EntityDefinition::new_square(
                JavaEntityType::SpectralArrow,
                "minecraft:arrow",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Trident,
            EntityDefinition::new_square(
                JavaEntityType::Trident,
                "minecraft:thrown_trident",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Egg,
            EntityDefinition::new_square(JavaEntityType::Egg, "minecraft:egg", 0.25, 0.0),
        );
        definitions.insert(
            JavaEntityType::Snowball,
            EntityDefinition::new_square(JavaEntityType::Snowball, "minecraft:snowball", 0.25, 0.0),
        );
        definitions.insert(
            JavaEntityType::EnderPearl,
            EntityDefinition::new_square(
                JavaEntityType::EnderPearl,
                "minecraft:ender_pearl",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Fireball,
            EntityDefinition::new_square(JavaEntityType::Fireball, "minecraft:fireball", 1.0, 0.0),
        );
        definitions.insert(
            JavaEntityType::SmallFireball,
            EntityDefinition::new_square(
                JavaEntityType::SmallFireball,
                "minecraft:small_fireball",
                0.3125,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::DragonFireball,
            EntityDefinition::new_square(
                JavaEntityType::DragonFireball,
                "minecraft:dragon_fireball",
                1.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::WitherSkull,
            EntityDefinition::new_square(
                JavaEntityType::WitherSkull,
                "minecraft:wither_skull",
                0.3125,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ShulkerBullet,
            EntityDefinition::new_square(
                JavaEntityType::ShulkerBullet,
                "minecraft:shulker_bullet",
                0.3125,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::LlamaSpit,
            EntityDefinition::new_square(
                JavaEntityType::LlamaSpit,
                "minecraft:llama_spit",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::FishingBobber,
            EntityDefinition::new_square(
                JavaEntityType::FishingBobber,
                "minecraft:fishing_hook",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Potion,
            EntityDefinition::new_square(
                JavaEntityType::Potion,
                "minecraft:splash_potion",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::LingeringPotion,
            EntityDefinition::new_square(
                JavaEntityType::LingeringPotion,
                "minecraft:splash_potion",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ExperienceBottle,
            EntityDefinition::new_square(
                JavaEntityType::ExperienceBottle,
                "minecraft:xp_bottle",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::FireworkRocket,
            EntityDefinition::new_square(
                JavaEntityType::FireworkRocket,
                "minecraft:fireworks_rocket",
                0.25,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::WindCharge,
            EntityDefinition::new_square(
                JavaEntityType::WindCharge,
                "minecraft:wind_charge_projectile",
                0.3125,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::BreezeWindCharge,
            EntityDefinition::new_square(
                JavaEntityType::BreezeWindCharge,
                "minecraft:breeze_wind_charge_projectile",
                0.3125,
                0.0,
            ),
        );

        // Vehicles
        definitions.insert(
            JavaEntityType::Boat,
            EntityDefinition::new(JavaEntityType::Boat, "minecraft:boat", 1.6, 0.6, 0.375),
        );
        definitions.insert(
            JavaEntityType::ChestBoat,
            EntityDefinition::new(
                JavaEntityType::ChestBoat,
                "minecraft:chest_boat",
                1.6,
                0.6,
                0.375,
            ),
        );
        definitions.insert(
            JavaEntityType::Minecart,
            EntityDefinition::new(
                JavaEntityType::Minecart,
                "minecraft:minecart",
                0.98,
                0.7,
                0.35,
            ),
        );
        definitions.insert(
            JavaEntityType::ChestMinecart,
            EntityDefinition::new(
                JavaEntityType::ChestMinecart,
                "minecraft:chest_minecart",
                0.98,
                0.7,
                0.35,
            ),
        );
        definitions.insert(
            JavaEntityType::HopperMinecart,
            EntityDefinition::new(
                JavaEntityType::HopperMinecart,
                "minecraft:hopper_minecart",
                0.98,
                0.7,
                0.35,
            ),
        );
        definitions.insert(
            JavaEntityType::TntMinecart,
            EntityDefinition::new(
                JavaEntityType::TntMinecart,
                "minecraft:tnt_minecart",
                0.98,
                0.7,
                0.35,
            ),
        );
        definitions.insert(
            JavaEntityType::FurnaceMinecart,
            EntityDefinition::new(
                JavaEntityType::FurnaceMinecart,
                "minecraft:minecart",
                0.98,
                0.7,
                0.35,
            ),
        );
        definitions.insert(
            JavaEntityType::SpawnerMinecart,
            EntityDefinition::new(
                JavaEntityType::SpawnerMinecart,
                "minecraft:minecart",
                0.98,
                0.7,
                0.35,
            ),
        );
        definitions.insert(
            JavaEntityType::CommandBlockMinecart,
            EntityDefinition::new(
                JavaEntityType::CommandBlockMinecart,
                "minecraft:command_block_minecart",
                0.98,
                0.7,
                0.35,
            ),
        );

        // Hostile mobs
        definitions.insert(
            JavaEntityType::Zombie,
            EntityDefinition::new(JavaEntityType::Zombie, "minecraft:zombie", 0.6, 1.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::ZombieVillager,
            EntityDefinition::new(
                JavaEntityType::ZombieVillager,
                "minecraft:zombie_villager",
                0.6,
                1.8,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Husk,
            EntityDefinition::new(JavaEntityType::Husk, "minecraft:husk", 0.6, 1.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::Drowned,
            EntityDefinition::new(JavaEntityType::Drowned, "minecraft:drowned", 0.6, 1.95, 0.0),
        );
        definitions.insert(
            JavaEntityType::Skeleton,
            EntityDefinition::new(
                JavaEntityType::Skeleton,
                "minecraft:skeleton",
                0.6,
                1.8,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::WitherSkeleton,
            EntityDefinition::new(
                JavaEntityType::WitherSkeleton,
                "minecraft:wither_skeleton",
                0.7,
                2.4,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Stray,
            EntityDefinition::new(JavaEntityType::Stray, "minecraft:stray", 0.6, 1.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::Bogged,
            EntityDefinition::new(JavaEntityType::Bogged, "minecraft:bogged", 0.6, 1.99, 0.0),
        );
        definitions.insert(
            JavaEntityType::Creeper,
            EntityDefinition::new(JavaEntityType::Creeper, "minecraft:creeper", 0.6, 1.7, 0.0),
        );
        definitions.insert(
            JavaEntityType::Spider,
            EntityDefinition::new(JavaEntityType::Spider, "minecraft:spider", 1.4, 0.9, 0.0),
        );
        definitions.insert(
            JavaEntityType::CaveSpider,
            EntityDefinition::new(
                JavaEntityType::CaveSpider,
                "minecraft:cave_spider",
                0.7,
                0.5,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Enderman,
            EntityDefinition::new(
                JavaEntityType::Enderman,
                "minecraft:enderman",
                0.6,
                2.9,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Endermite,
            EntityDefinition::new(
                JavaEntityType::Endermite,
                "minecraft:endermite",
                0.4,
                0.3,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Silverfish,
            EntityDefinition::new(
                JavaEntityType::Silverfish,
                "minecraft:silverfish",
                0.4,
                0.3,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Slime,
            EntityDefinition::new(JavaEntityType::Slime, "minecraft:slime", 0.51, 0.51, 0.0),
        );
        definitions.insert(
            JavaEntityType::MagmaCube,
            EntityDefinition::new(
                JavaEntityType::MagmaCube,
                "minecraft:magma_cube",
                0.51,
                0.51,
                0.0,
            ),
        );
        // Sulfur Cube: unlike Slime/MagmaCube (`cubeEntityBase.heightAndWidth(0.51f)`, scaled
        // dynamically per-instance via the `SLIME_SIZE`-equivalent int metadata field),
        // `VanillaEntities.SULFUR_CUBE` overrides with a fixed `.heightAndWidth(0.98f)` and its
        // `setCubeScale()` is a no-op override ("sulfur cubes use age and baby tags instead") -
        // so this is the literal, non-multiplied Java value, not `0.51 * some size constant`.
        definitions.insert(
            JavaEntityType::SulfurCube,
            EntityDefinition::new_square(
                JavaEntityType::SulfurCube,
                "minecraft:sulfur_cube",
                0.98,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Blaze,
            EntityDefinition::new(JavaEntityType::Blaze, "minecraft:blaze", 0.6, 1.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::Ghast,
            EntityDefinition::new_square(JavaEntityType::Ghast, "minecraft:ghast", 4.0, 0.0),
        );
        definitions.insert(
            JavaEntityType::Phantom,
            EntityDefinition::new(JavaEntityType::Phantom, "minecraft:phantom", 0.9, 0.5, 0.0),
        );
        definitions.insert(
            JavaEntityType::Shulker,
            EntityDefinition::new_square(JavaEntityType::Shulker, "minecraft:shulker", 1.0, 0.0),
        );
        definitions.insert(
            JavaEntityType::Guardian,
            EntityDefinition::new_square(JavaEntityType::Guardian, "minecraft:guardian", 0.85, 0.0),
        );
        definitions.insert(
            JavaEntityType::ElderGuardian,
            EntityDefinition::new_square(
                JavaEntityType::ElderGuardian,
                "minecraft:elder_guardian",
                1.9975,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Wither,
            EntityDefinition::new(JavaEntityType::Wither, "minecraft:wither", 0.9, 3.5, 0.0),
        );
        definitions.insert(
            JavaEntityType::EnderDragon,
            EntityDefinition::new(
                JavaEntityType::EnderDragon,
                "minecraft:ender_dragon",
                16.0,
                8.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Warden,
            EntityDefinition::new(JavaEntityType::Warden, "minecraft:warden", 0.9, 2.9, 0.0),
        );
        definitions.insert(
            JavaEntityType::Breeze,
            EntityDefinition::new(JavaEntityType::Breeze, "minecraft:breeze", 0.6, 1.77, 0.0),
        );

        // Illagers
        definitions.insert(
            JavaEntityType::Vindicator,
            EntityDefinition::new(
                JavaEntityType::Vindicator,
                "minecraft:vindicator",
                0.6,
                1.8,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Pillager,
            EntityDefinition::new(
                JavaEntityType::Pillager,
                "minecraft:pillager",
                0.6,
                1.8,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Evoker,
            EntityDefinition::new(
                JavaEntityType::Evoker,
                "minecraft:evocation_illager",
                0.6,
                1.95,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Illusioner,
            EntityDefinition::new(
                JavaEntityType::Illusioner,
                "minecraft:evocation_illager",
                0.6,
                1.95,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Ravager,
            EntityDefinition::new(JavaEntityType::Ravager, "minecraft:ravager", 1.2, 1.9, 0.0),
        );
        definitions.insert(
            JavaEntityType::Witch,
            EntityDefinition::new(JavaEntityType::Witch, "minecraft:witch", 0.6, 1.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::Vex,
            EntityDefinition::new(JavaEntityType::Vex, "minecraft:vex", 0.4, 0.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::EvokerFangs,
            EntityDefinition::new(
                JavaEntityType::EvokerFangs,
                "minecraft:evocation_fang",
                0.5,
                0.8,
                0.0,
            ),
        );

        // Nether mobs
        definitions.insert(
            JavaEntityType::Piglin,
            EntityDefinition::new(JavaEntityType::Piglin, "minecraft:piglin", 0.6, 1.95, 0.0),
        );
        definitions.insert(
            JavaEntityType::PiglinBrute,
            EntityDefinition::new(
                JavaEntityType::PiglinBrute,
                "minecraft:piglin_brute",
                0.6,
                1.95,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ZombifiedPiglin,
            EntityDefinition::new(
                JavaEntityType::ZombifiedPiglin,
                "minecraft:zombie_pigman",
                0.6,
                1.95,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Hoglin,
            EntityDefinition::new(JavaEntityType::Hoglin, "minecraft:hoglin", 1.3965, 1.4, 0.0),
        );
        definitions.insert(
            JavaEntityType::Zoglin,
            EntityDefinition::new(JavaEntityType::Zoglin, "minecraft:zoglin", 1.3965, 1.4, 0.0),
        );
        definitions.insert(
            JavaEntityType::Strider,
            EntityDefinition::new(JavaEntityType::Strider, "minecraft:strider", 0.9, 1.7, 0.0),
        );

        // Passive mobs
        definitions.insert(
            JavaEntityType::Pig,
            EntityDefinition::new(JavaEntityType::Pig, "minecraft:pig", 0.9, 0.9, 0.0),
        );
        definitions.insert(
            JavaEntityType::Cow,
            EntityDefinition::new(JavaEntityType::Cow, "minecraft:cow", 0.9, 1.4, 0.0),
        );
        definitions.insert(
            JavaEntityType::Mooshroom,
            EntityDefinition::new(
                JavaEntityType::Mooshroom,
                "minecraft:mooshroom",
                0.9,
                1.4,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Sheep,
            EntityDefinition::new(JavaEntityType::Sheep, "minecraft:sheep", 0.9, 1.3, 0.0),
        );
        definitions.insert(
            JavaEntityType::Chicken,
            EntityDefinition::new(JavaEntityType::Chicken, "minecraft:chicken", 0.4, 0.7, 0.0),
        );
        definitions.insert(
            JavaEntityType::Rabbit,
            EntityDefinition::new(JavaEntityType::Rabbit, "minecraft:rabbit", 0.4, 0.5, 0.0),
        );
        definitions.insert(
            JavaEntityType::Horse,
            EntityDefinition::new(JavaEntityType::Horse, "minecraft:horse", 1.3965, 1.6, 0.0),
        );
        definitions.insert(
            JavaEntityType::Donkey,
            EntityDefinition::new(JavaEntityType::Donkey, "minecraft:donkey", 1.3965, 1.6, 0.0),
        );
        definitions.insert(
            JavaEntityType::Mule,
            EntityDefinition::new(JavaEntityType::Mule, "minecraft:mule", 1.3965, 1.6, 0.0),
        );
        definitions.insert(
            JavaEntityType::SkeletonHorse,
            EntityDefinition::new(
                JavaEntityType::SkeletonHorse,
                "minecraft:skeleton_horse",
                1.3965,
                1.6,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ZombieHorse,
            EntityDefinition::new(
                JavaEntityType::ZombieHorse,
                "minecraft:zombie_horse",
                1.3965,
                1.6,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Llama,
            EntityDefinition::new(JavaEntityType::Llama, "minecraft:llama", 0.9, 1.87, 0.0),
        );
        definitions.insert(
            JavaEntityType::TraderLlama,
            EntityDefinition::new(
                JavaEntityType::TraderLlama,
                "minecraft:llama",
                0.9,
                1.87,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Camel,
            EntityDefinition::new(JavaEntityType::Camel, "minecraft:camel", 1.7, 2.375, 0.0),
        );
        definitions.insert(
            JavaEntityType::Wolf,
            EntityDefinition::new(JavaEntityType::Wolf, "minecraft:wolf", 0.6, 0.85, 0.0),
        );
        definitions.insert(
            JavaEntityType::Cat,
            EntityDefinition::new(JavaEntityType::Cat, "minecraft:cat", 0.3, 0.35, 0.0),
        );
        definitions.insert(
            JavaEntityType::Ocelot,
            EntityDefinition::new(JavaEntityType::Ocelot, "minecraft:ocelot", 0.6, 0.7, 0.0),
        );
        definitions.insert(
            JavaEntityType::Parrot,
            EntityDefinition::new(JavaEntityType::Parrot, "minecraft:parrot", 0.5, 0.9, 0.0),
        );
        definitions.insert(
            JavaEntityType::Fox,
            EntityDefinition::new(JavaEntityType::Fox, "minecraft:fox", 0.6, 0.7, 0.0),
        );
        definitions.insert(
            JavaEntityType::Panda,
            EntityDefinition::new(JavaEntityType::Panda, "minecraft:panda", 1.125, 1.25, 0.0),
        );
        definitions.insert(
            JavaEntityType::PolarBear,
            EntityDefinition::new(
                JavaEntityType::PolarBear,
                "minecraft:polar_bear",
                1.3,
                1.4,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Bat,
            EntityDefinition::new(JavaEntityType::Bat, "minecraft:bat", 0.5, 0.9, 0.0),
        );
        definitions.insert(
            JavaEntityType::Bee,
            EntityDefinition::new(JavaEntityType::Bee, "minecraft:bee", 0.6, 0.6, 0.0),
        );
        definitions.insert(
            JavaEntityType::Goat,
            EntityDefinition::new(JavaEntityType::Goat, "minecraft:goat", 0.9, 1.3, 0.0),
        );
        definitions.insert(
            JavaEntityType::Frog,
            EntityDefinition::new(JavaEntityType::Frog, "minecraft:frog", 0.5, 0.5, 0.0),
        );
        definitions.insert(
            JavaEntityType::Tadpole,
            EntityDefinition::new(JavaEntityType::Tadpole, "minecraft:tadpole", 0.4, 0.3, 0.0),
        );
        definitions.insert(
            JavaEntityType::Allay,
            EntityDefinition::new(JavaEntityType::Allay, "minecraft:allay", 0.35, 0.6, 0.0),
        );
        definitions.insert(
            JavaEntityType::Sniffer,
            EntityDefinition::new(JavaEntityType::Sniffer, "minecraft:sniffer", 1.9, 1.75, 0.0),
        );
        definitions.insert(
            JavaEntityType::Armadillo,
            EntityDefinition::new(
                JavaEntityType::Armadillo,
                "minecraft:armadillo",
                0.7,
                0.65,
                0.0,
            ),
        );

        // Aquatic mobs
        definitions.insert(
            JavaEntityType::Squid,
            EntityDefinition::new_square(JavaEntityType::Squid, "minecraft:squid", 0.8, 0.0),
        );
        definitions.insert(
            JavaEntityType::GlowSquid,
            EntityDefinition::new_square(
                JavaEntityType::GlowSquid,
                "minecraft:glow_squid",
                0.8,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Dolphin,
            EntityDefinition::new(JavaEntityType::Dolphin, "minecraft:dolphin", 0.9, 0.6, 0.0),
        );
        definitions.insert(
            JavaEntityType::Cod,
            EntityDefinition::new(JavaEntityType::Cod, "minecraft:cod", 0.5, 0.25, 0.0),
        );
        definitions.insert(
            JavaEntityType::Salmon,
            EntityDefinition::new(JavaEntityType::Salmon, "minecraft:salmon", 0.7, 0.5, 0.0),
        );
        definitions.insert(
            JavaEntityType::Pufferfish,
            EntityDefinition::new(
                JavaEntityType::Pufferfish,
                "minecraft:pufferfish",
                0.7,
                0.7,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::TropicalFish,
            EntityDefinition::new(
                JavaEntityType::TropicalFish,
                "minecraft:tropicalfish",
                0.6,
                0.6,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Axolotl,
            EntityDefinition::new(
                JavaEntityType::Axolotl,
                "minecraft:axolotl",
                0.7,
                0.42,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Turtle,
            EntityDefinition::new(JavaEntityType::Turtle, "minecraft:turtle", 1.2, 0.4, 0.0),
        );
        // Nautilus/ZombieNautilus: width/height from Java's `abstractNautilusBase`
        // (`.width(0.95f).height(0.875f)`, EntityDefinitions.java). See
        // `entity/type/living/animal/nautilus/zombie_nautilus_entity.rs` for the still-open
        // gap in applying the Bedrock temperature-variant entity property for ZombieNautilus.
        definitions.insert(
            JavaEntityType::Nautilus,
            EntityDefinition::new(
                JavaEntityType::Nautilus,
                "minecraft:nautilus",
                0.95,
                0.875,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ZombieNautilus,
            EntityDefinition::new(
                JavaEntityType::ZombieNautilus,
                "minecraft:zombie_nautilus",
                0.95,
                0.875,
                0.0,
            ),
        );

        // Villagers
        definitions.insert(
            JavaEntityType::Villager,
            EntityDefinition::new(
                JavaEntityType::Villager,
                "minecraft:villager_v2",
                0.6,
                1.8,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::WanderingTrader,
            EntityDefinition::new(
                JavaEntityType::WanderingTrader,
                "minecraft:wandering_trader",
                0.6,
                1.8,
                0.0,
            ),
        );

        // Golems
        definitions.insert(
            JavaEntityType::IronGolem,
            EntityDefinition::new(
                JavaEntityType::IronGolem,
                "minecraft:iron_golem",
                1.4,
                2.7,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::SnowGolem,
            EntityDefinition::new(
                JavaEntityType::SnowGolem,
                "minecraft:snow_golem",
                0.7,
                1.9,
                0.0,
            ),
        );

        // Other
        definitions.insert(
            JavaEntityType::AreaEffectCloud,
            EntityDefinition::new(
                JavaEntityType::AreaEffectCloud,
                "minecraft:area_effect_cloud",
                1.0,
                0.5,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::EndCrystal,
            EntityDefinition::new_square(
                JavaEntityType::EndCrystal,
                "minecraft:ender_crystal",
                2.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::LightningBolt,
            EntityDefinition::new(
                JavaEntityType::LightningBolt,
                "minecraft:lightning_bolt",
                0.0,
                0.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::LeashKnot,
            EntityDefinition::new(
                JavaEntityType::LeashKnot,
                "minecraft:leash_knot",
                0.375,
                0.5,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::Painting,
            EntityDefinition::new(
                JavaEntityType::Painting,
                "minecraft:painting",
                0.0,
                0.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ItemFrame,
            EntityDefinition::new(JavaEntityType::ItemFrame, "minecraft:frame", 0.0, 0.0, 0.0),
        );
        definitions.insert(
            JavaEntityType::GlowItemFrame,
            EntityDefinition::new(
                JavaEntityType::GlowItemFrame,
                "minecraft:glow_frame",
                0.0,
                0.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::EyeOfEnder,
            EntityDefinition::new_square(
                JavaEntityType::EyeOfEnder,
                "minecraft:eye_of_ender_signal",
                0.25,
                0.0,
            ),
        );

        // Creaking
        definitions.insert(
            JavaEntityType::Creaking,
            EntityDefinition::new(
                JavaEntityType::Creaking,
                "minecraft:creaking",
                0.9,
                2.7,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::CreakingTransient,
            EntityDefinition::new(
                JavaEntityType::CreakingTransient,
                "minecraft:creaking",
                0.9,
                2.7,
                0.0,
            ),
        );

        // Happy Ghast
        definitions.insert(
            JavaEntityType::HappyGhast,
            EntityDefinition::new_square(
                JavaEntityType::HappyGhast,
                "minecraft:happy_ghast",
                4.0,
                0.0,
            ),
        );

        // Giant (Java-only mob, mapped to zombie in Bedrock)
        definitions.insert(
            JavaEntityType::Giant,
            EntityDefinition::new(JavaEntityType::Giant, "minecraft:zombie", 1.6, 1.8, 0.0),
        );

        // Display entities (mapped to armor_stand in Bedrock)
        definitions.insert(
            JavaEntityType::TextDisplay,
            EntityDefinition::new(
                JavaEntityType::TextDisplay,
                "minecraft:armor_stand",
                0.0,
                0.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::BlockDisplay,
            EntityDefinition::new(
                JavaEntityType::BlockDisplay,
                "minecraft:armor_stand",
                0.0,
                0.0,
                0.0,
            ),
        );
        definitions.insert(
            JavaEntityType::ItemDisplay,
            EntityDefinition::new(
                JavaEntityType::ItemDisplay,
                "minecraft:armor_stand",
                0.0,
                0.0,
                0.0,
            ),
        );

        // Interaction entity (mapped to armor_stand in Bedrock)
        definitions.insert(
            JavaEntityType::Interaction,
            EntityDefinition::new_square(
                JavaEntityType::Interaction,
                "minecraft:armor_stand",
                1.0,
                0.0,
            ),
        );

        // Marker (invisible, no Bedrock equivalent)
        definitions.insert(
            JavaEntityType::Marker,
            EntityDefinition::new(
                JavaEntityType::Marker,
                "minecraft:armor_stand",
                0.0,
                0.0,
                0.0,
            ),
        );

        // Ominous Item Spawner
        definitions.insert(
            JavaEntityType::OminousItemSpawner,
            EntityDefinition::new_square(
                JavaEntityType::OminousItemSpawner,
                "minecraft:armor_stand",
                0.25,
                0.0,
            ),
        );

        Self { definitions }
    }

    /// Get entity definition by Java entity type
    pub fn get(&self, entity_type: JavaEntityType) -> Option<&EntityDefinition> {
        self.definitions.get(&entity_type)
    }

    /// Get entity definition by type ID
    pub fn get_by_id(&self, type_id: i32) -> Option<&EntityDefinition> {
        JavaEntityType::from_id(type_id).and_then(|t| self.get(t))
    }

    /// Iterates all Java-to-Bedrock definitions for startup registry setup.
    pub fn by_java_identifier(&self, identifier: &str) -> Option<&EntityDefinition> {
        let name = identifier.strip_prefix("minecraft:")?;
        // The types are named after their identifier: ZombifiedPiglin is zombified_piglin
        let name: String = name.split('_').collect();
        self.values().find(|it| format!("{:?}", it.entity_type).eq_ignore_ascii_case(&name))
    }

    pub fn values(&self) -> impl Iterator<Item = &EntityDefinition> {
        self.definitions.values()
    }
}

impl Default for EntityDefinitions {
    fn default() -> Self {
        Self::new()
    }
}

/// Global entity definitions instance
pub static ENTITY_DEFINITIONS: Lazy<EntityDefinitions> = Lazy::new(EntityDefinitions::new);

#[cfg(test)]
mod nautilus_tests {
    //! Covers the Nautilus/ZombieNautilus entity registration fix: previously both protocol
    //! ids (88 for Nautilus, 153 for ZombieNautilus after the 26.2 Sulfur Cube insertion) mapped to `None` with a stale "not in
    //! Bedrock yet" comment, so `JavaAddEntityTranslator`
    //! (`translator/protocol/java/add_entity.rs`) silently dropped every Nautilus/Zombie
    //! Nautilus spawn packet instead of sending an `AddEntityPacket`. Upstream Java
    //! (`EntityDefinitions.java`) has always mapped both to real Bedrock identifiers
    //! (`minecraft:nautilus` / `minecraft:zombie_nautilus`).

    use super::*;

    #[test]
    fn nautilus_protocol_id_maps_to_bedrock_entity() {
        assert_eq!(JavaEntityType::from_id(88), Some(JavaEntityType::Nautilus));
    }

    #[test]
    fn zombie_nautilus_protocol_id_maps_to_bedrock_entity() {
        assert_eq!(
            JavaEntityType::from_id(153),
            Some(JavaEntityType::ZombieNautilus)
        );
    }

    #[test]
    fn nautilus_has_entity_definition_with_correct_identifier() {
        let def = ENTITY_DEFINITIONS
            .get(JavaEntityType::Nautilus)
            .expect("Nautilus must have an entity definition");
        assert_eq!(def.identifier, "minecraft:nautilus");
        assert_eq!(def.width, 0.95);
        assert_eq!(def.height, 0.875);
    }

    #[test]
    fn zombie_nautilus_has_entity_definition_with_correct_identifier() {
        let def = ENTITY_DEFINITIONS
            .get(JavaEntityType::ZombieNautilus)
            .expect("ZombieNautilus must have an entity definition");
        assert_eq!(def.identifier, "minecraft:zombie_nautilus");
        assert_eq!(def.width, 0.95);
        assert_eq!(def.height, 0.875);
    }

    /// Nothing without a definition is spawned
    #[test]
    fn every_known_entity_type_has_a_definition() {
        for id in 0..=157 {
            assert_eq!(JavaEntityType::from_id(id).is_some(), ENTITY_DEFINITIONS.get_by_id(id).is_some(), "{id}");
        }
    }

    #[test]
    fn get_by_id_resolves_nautilus_and_zombie_nautilus() {
        // This is the exact call path `JavaAddEntityTranslator::translate` uses to decide
        // whether to spawn an entity at all - previously returned `None` for both ids.
        assert!(ENTITY_DEFINITIONS.get_by_id(88).is_some());
        assert!(ENTITY_DEFINITIONS.get_by_id(153).is_some());
    }

    #[test]
    fn zombie_nautilus_is_a_living_entity() {
        assert!(JavaEntityType::ZombieNautilus.is_living());
        assert!(JavaEntityType::Nautilus.is_living());
    }
}

#[cfg(test)]
mod sulfur_cube_tests {
    //! Covers the Sulfur Cube entity registration added by the 26.2 "Chaos Cubed" diamond
    //! merge (`VanillaEntities.SULFUR_CUBE` in upstream Java). Sulfur Cube sits between
    //! Strider and Tadpole in the real `EntityType` protocol-id ordering (protocol id 130,
    //! verified against `upstream/GeyserMC/MCProtocolLib` `feature/26.2` @ `8dc21ac6`), which
    //! shifts every entity type from Tadpole onward by one - see
    //! `geyserite-protocol-java/src/data/entity_type.rs` for the matching fix.

    use super::*;

    #[test]
    fn sulfur_cube_protocol_id_maps_to_bedrock_entity() {
        assert_eq!(
            JavaEntityType::from_id(130),
            Some(JavaEntityType::SulfurCube)
        );
    }

    #[test]
    fn tadpole_and_later_ids_shifted_by_sulfur_cube() {
        assert_eq!(JavaEntityType::from_id(131), Some(JavaEntityType::Tadpole));
        assert_eq!(
            JavaEntityType::from_id(157),
            Some(JavaEntityType::FishingBobber)
        );
    }

    #[test]
    fn sulfur_cube_has_entity_definition_with_correct_identifier() {
        let def = ENTITY_DEFINITIONS
            .get(JavaEntityType::SulfurCube)
            .expect("SulfurCube must have an entity definition");
        assert_eq!(def.identifier, "minecraft:sulfur_cube");
        assert_eq!(def.width, 0.98);
        assert_eq!(def.height, 0.98);
    }

    #[test]
    fn get_by_id_resolves_sulfur_cube() {
        assert!(ENTITY_DEFINITIONS.get_by_id(130).is_some());
    }

    #[test]
    fn sulfur_cube_is_a_living_entity() {
        assert!(JavaEntityType::SulfurCube.is_living());
    }
}

#[cfg(test)]
mod leashable_tests {
    use super::JavaEntityType;

    #[test]
    fn leashable_matches_java_mob_and_boat_implementations() {
        assert!(JavaEntityType::Cow.is_leashable());
        assert!(JavaEntityType::Boat.is_leashable());
        assert!(JavaEntityType::ChestBoat.is_leashable());
        assert!(!JavaEntityType::Player.is_leashable());
        assert!(!JavaEntityType::ArmorStand.is_leashable());
        assert!(!JavaEntityType::Arrow.is_leashable());
    }
}
