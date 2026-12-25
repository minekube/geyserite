//! Entity type enumeration
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/type/EntityType.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/type/EntityType.java

/// Java Edition entity types
///
/// The ordinal value matches the protocol ID sent over the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum EntityType {
    AcaciaBoat = 0,
    AcaciaChestBoat = 1,
    Allay = 2,
    AreaEffectCloud = 3,
    Armadillo = 4,
    ArmorStand = 5,
    Arrow = 6,
    Axolotl = 7,
    BambooChestRaft = 8,
    BambooRaft = 9,
    Bat = 10,
    Bee = 11,
    BirchBoat = 12,
    BirchChestBoat = 13,
    Blaze = 14,
    BlockDisplay = 15,
    Bogged = 16,
    Breeze = 17,
    BreezeWindCharge = 18,
    Camel = 19,
    CamelHusk = 20,
    Cat = 21,
    CaveSpider = 22,
    CherryBoat = 23,
    CherryChestBoat = 24,
    ChestMinecart = 25,
    Chicken = 26,
    Cod = 27,
    CopperGolem = 28,
    CommandBlockMinecart = 29,
    Cow = 30,
    Creaking = 31,
    Creeper = 32,
    DarkOakBoat = 33,
    DarkOakChestBoat = 34,
    Dolphin = 35,
    Donkey = 36,
    DragonFireball = 37,
    Drowned = 38,
    Egg = 39,
    ElderGuardian = 40,
    Enderman = 41,
    Endermite = 42,
    EnderDragon = 43,
    EnderPearl = 44,
    EndCrystal = 45,
    Evoker = 46,
    EvokerFangs = 47,
    ExperienceBottle = 48,
    ExperienceOrb = 49,
    EyeOfEnder = 50,
    FallingBlock = 51,
    Fireball = 52,
    FireworkRocket = 53,
    Fox = 54,
    Frog = 55,
    FurnaceMinecart = 56,
    Ghast = 57,
    HappyGhast = 58,
    Giant = 59,
    GlowItemFrame = 60,
    GlowSquid = 61,
    Goat = 62,
    Guardian = 63,
    Hoglin = 64,
    HopperMinecart = 65,
    Horse = 66,
    Husk = 67,
    Illusioner = 68,
    Interaction = 69,
    IronGolem = 70,
    Item = 71,
    ItemDisplay = 72,
    ItemFrame = 73,
    JungleBoat = 74,
    JungleChestBoat = 75,
    LeashKnot = 76,
    LightningBolt = 77,
    Llama = 78,
    LlamaSpit = 79,
    MagmaCube = 80,
    MangroveBoat = 81,
    MangroveChestBoat = 82,
    Mannequin = 83,
    Marker = 84,
    Minecart = 85,
    Mooshroom = 86,
    Mule = 87,
    Nautilus = 88,
    OakBoat = 89,
    OakChestBoat = 90,
    Ocelot = 91,
    OminousItemSpawner = 92,
    Painting = 93,
    PaleOakBoat = 94,
    PaleOakChestBoat = 95,
    Panda = 96,
    Parched = 97,
    Parrot = 98,
    Phantom = 99,
    Pig = 100,
    Piglin = 101,
    PiglinBrute = 102,
    Pillager = 103,
    PolarBear = 104,
    SplashPotion = 105,
    LingeringPotion = 106,
    Pufferfish = 107,
    Rabbit = 108,
    Ravager = 109,
    Salmon = 110,
    Sheep = 111,
    Shulker = 112,
    ShulkerBullet = 113,
    Silverfish = 114,
    Skeleton = 115,
    SkeletonHorse = 116,
    Slime = 117,
    SmallFireball = 118,
    Sniffer = 119,
    Snowball = 120,
    SnowGolem = 121,
    SpawnerMinecart = 122,
    SpectralArrow = 123,
    Spider = 124,
    SpruceBoat = 125,
    SpruceChestBoat = 126,
    Squid = 127,
    Stray = 128,
    Strider = 129,
    /// Sulfur Cube - new in the 26.2 "Chaos Cubed" diamond merge
    /// (GeyserMC/MCProtocolLib@feature/26.2, `EntityType.java`). Sits alphabetically between
    /// `STRIDER` and `TADPOLE` in Java's real enum declaration order, which is why it was
    /// missing here previously - this port's `EntityType` had already been bumped for the
    /// 26.2 wire protocol (776) elsewhere but this one new entity type was missed, silently
    /// shifting every entity type from `Tadpole` onward by one ordinal relative to the real
    /// server. Verified directly against `upstream/GeyserMC/MCProtocolLib` `feature/26.2`
    /// branch (`8dc21ac6`), not guessed.
    SulfurCube = 130,
    Tadpole = 131,
    TextDisplay = 132,
    Tnt = 133,
    TntMinecart = 134,
    TraderLlama = 135,
    Trident = 136,
    TropicalFish = 137,
    Turtle = 138,
    Vex = 139,
    Villager = 140,
    Vindicator = 141,
    WanderingTrader = 142,
    Warden = 143,
    WindCharge = 144,
    Witch = 145,
    Wither = 146,
    WitherSkeleton = 147,
    WitherSkull = 148,
    Wolf = 149,
    Zoglin = 150,
    Zombie = 151,
    ZombieHorse = 152,
    ZombieNautilus = 153,
    ZombieVillager = 154,
    ZombifiedPiglin = 155,
    Player = 156,
    FishingBobber = 157,
}

impl EntityType {
    /// Get entity type from protocol ID
    pub fn from_id(id: u32) -> Option<Self> {
        // Check if within valid range
        if id > Self::FishingBobber as u32 {
            return None;
        }
        // SAFETY: We've verified the id is within the valid enum range
        Some(unsafe { std::mem::transmute(id) })
    }

    /// Get the protocol ID
    pub fn id(&self) -> u32 {
        *self as u32
    }

    /// Check if this entity type is a projectile
    pub fn is_projectile(&self) -> bool {
        matches!(
            self,
            Self::Arrow
                | Self::BreezeWindCharge
                | Self::DragonFireball
                | Self::Egg
                | Self::EnderPearl
                | Self::ExperienceBottle
                | Self::Fireball
                | Self::FireworkRocket
                | Self::LlamaSpit
                | Self::ShulkerBullet
                | Self::SmallFireball
                | Self::Snowball
                | Self::SpectralArrow
                | Self::SplashPotion
                | Self::LingeringPotion
                | Self::Trident
                | Self::WindCharge
                | Self::WitherSkull
                | Self::FishingBobber
        )
    }

    /// Get the entity type name as used in identifiers (e.g., "acacia_boat")
    pub fn name(&self) -> &'static str {
        match self {
            Self::AcaciaBoat => "acacia_boat",
            Self::AcaciaChestBoat => "acacia_chest_boat",
            Self::Allay => "allay",
            Self::AreaEffectCloud => "area_effect_cloud",
            Self::Armadillo => "armadillo",
            Self::ArmorStand => "armor_stand",
            Self::Arrow => "arrow",
            Self::Axolotl => "axolotl",
            Self::BambooChestRaft => "bamboo_chest_raft",
            Self::BambooRaft => "bamboo_raft",
            Self::Bat => "bat",
            Self::Bee => "bee",
            Self::BirchBoat => "birch_boat",
            Self::BirchChestBoat => "birch_chest_boat",
            Self::Blaze => "blaze",
            Self::BlockDisplay => "block_display",
            Self::Bogged => "bogged",
            Self::Breeze => "breeze",
            Self::BreezeWindCharge => "breeze_wind_charge",
            Self::Camel => "camel",
            Self::CamelHusk => "camel_husk",
            Self::Cat => "cat",
            Self::CaveSpider => "cave_spider",
            Self::CherryBoat => "cherry_boat",
            Self::CherryChestBoat => "cherry_chest_boat",
            Self::ChestMinecart => "chest_minecart",
            Self::Chicken => "chicken",
            Self::Cod => "cod",
            Self::CopperGolem => "copper_golem",
            Self::CommandBlockMinecart => "command_block_minecart",
            Self::Cow => "cow",
            Self::Creaking => "creaking",
            Self::Creeper => "creeper",
            Self::DarkOakBoat => "dark_oak_boat",
            Self::DarkOakChestBoat => "dark_oak_chest_boat",
            Self::Dolphin => "dolphin",
            Self::Donkey => "donkey",
            Self::DragonFireball => "dragon_fireball",
            Self::Drowned => "drowned",
            Self::Egg => "egg",
            Self::ElderGuardian => "elder_guardian",
            Self::Enderman => "enderman",
            Self::Endermite => "endermite",
            Self::EnderDragon => "ender_dragon",
            Self::EnderPearl => "ender_pearl",
            Self::EndCrystal => "end_crystal",
            Self::Evoker => "evoker",
            Self::EvokerFangs => "evoker_fangs",
            Self::ExperienceBottle => "experience_bottle",
            Self::ExperienceOrb => "experience_orb",
            Self::EyeOfEnder => "eye_of_ender",
            Self::FallingBlock => "falling_block",
            Self::Fireball => "fireball",
            Self::FireworkRocket => "firework_rocket",
            Self::Fox => "fox",
            Self::Frog => "frog",
            Self::FurnaceMinecart => "furnace_minecart",
            Self::Ghast => "ghast",
            Self::HappyGhast => "happy_ghast",
            Self::Giant => "giant",
            Self::GlowItemFrame => "glow_item_frame",
            Self::GlowSquid => "glow_squid",
            Self::Goat => "goat",
            Self::Guardian => "guardian",
            Self::Hoglin => "hoglin",
            Self::HopperMinecart => "hopper_minecart",
            Self::Horse => "horse",
            Self::Husk => "husk",
            Self::Illusioner => "illusioner",
            Self::Interaction => "interaction",
            Self::IronGolem => "iron_golem",
            Self::Item => "item",
            Self::ItemDisplay => "item_display",
            Self::ItemFrame => "item_frame",
            Self::JungleBoat => "jungle_boat",
            Self::JungleChestBoat => "jungle_chest_boat",
            Self::LeashKnot => "leash_knot",
            Self::LightningBolt => "lightning_bolt",
            Self::Llama => "llama",
            Self::LlamaSpit => "llama_spit",
            Self::MagmaCube => "magma_cube",
            Self::MangroveBoat => "mangrove_boat",
            Self::MangroveChestBoat => "mangrove_chest_boat",
            Self::Mannequin => "mannequin",
            Self::Marker => "marker",
            Self::Minecart => "minecart",
            Self::Mooshroom => "mooshroom",
            Self::Mule => "mule",
            Self::Nautilus => "nautilus",
            Self::OakBoat => "oak_boat",
            Self::OakChestBoat => "oak_chest_boat",
            Self::Ocelot => "ocelot",
            Self::OminousItemSpawner => "ominous_item_spawner",
            Self::Painting => "painting",
            Self::PaleOakBoat => "pale_oak_boat",
            Self::PaleOakChestBoat => "pale_oak_chest_boat",
            Self::Panda => "panda",
            Self::Parched => "parched",
            Self::Parrot => "parrot",
            Self::Phantom => "phantom",
            Self::Pig => "pig",
            Self::Piglin => "piglin",
            Self::PiglinBrute => "piglin_brute",
            Self::Pillager => "pillager",
            Self::PolarBear => "polar_bear",
            Self::SplashPotion => "splash_potion",
            Self::LingeringPotion => "lingering_potion",
            Self::Pufferfish => "pufferfish",
            Self::Rabbit => "rabbit",
            Self::Ravager => "ravager",
            Self::Salmon => "salmon",
            Self::Sheep => "sheep",
            Self::Shulker => "shulker",
            Self::ShulkerBullet => "shulker_bullet",
            Self::Silverfish => "silverfish",
            Self::Skeleton => "skeleton",
            Self::SkeletonHorse => "skeleton_horse",
            Self::Slime => "slime",
            Self::SmallFireball => "small_fireball",
            Self::Sniffer => "sniffer",
            Self::Snowball => "snowball",
            Self::SnowGolem => "snow_golem",
            Self::SpawnerMinecart => "spawner_minecart",
            Self::SpectralArrow => "spectral_arrow",
            Self::Spider => "spider",
            Self::SpruceBoat => "spruce_boat",
            Self::SpruceChestBoat => "spruce_chest_boat",
            Self::Squid => "squid",
            Self::Stray => "stray",
            Self::Strider => "strider",
            Self::SulfurCube => "sulfur_cube",
            Self::Tadpole => "tadpole",
            Self::TextDisplay => "text_display",
            Self::Tnt => "tnt",
            Self::TntMinecart => "tnt_minecart",
            Self::TraderLlama => "trader_llama",
            Self::Trident => "trident",
            Self::TropicalFish => "tropical_fish",
            Self::Turtle => "turtle",
            Self::Vex => "vex",
            Self::Villager => "villager",
            Self::Vindicator => "vindicator",
            Self::WanderingTrader => "wandering_trader",
            Self::Warden => "warden",
            Self::WindCharge => "wind_charge",
            Self::Witch => "witch",
            Self::Wither => "wither",
            Self::WitherSkeleton => "wither_skeleton",
            Self::WitherSkull => "wither_skull",
            Self::Wolf => "wolf",
            Self::Zoglin => "zoglin",
            Self::Zombie => "zombie",
            Self::ZombieHorse => "zombie_horse",
            Self::ZombieNautilus => "zombie_nautilus",
            Self::ZombieVillager => "zombie_villager",
            Self::ZombifiedPiglin => "zombified_piglin",
            Self::Player => "player",
            Self::FishingBobber => "fishing_bobber",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_from_id() {
        assert_eq!(EntityType::from_id(0), Some(EntityType::AcaciaBoat));
        assert_eq!(EntityType::from_id(156), Some(EntityType::Player));
        assert_eq!(EntityType::from_id(200), None);
    }

    /// Sulfur Cube (26.2 "Chaos Cubed" diamond) sits between Strider and Tadpole in real
    /// declaration order - regression guard for the off-by-one this introduced for every
    /// entity type from Tadpole onward until it was added here.
    #[test]
    fn test_sulfur_cube_and_shifted_ids() {
        assert_eq!(EntityType::from_id(129), Some(EntityType::Strider));
        assert_eq!(EntityType::from_id(130), Some(EntityType::SulfurCube));
        assert_eq!(EntityType::from_id(131), Some(EntityType::Tadpole));
        assert_eq!(EntityType::SulfurCube.name(), "sulfur_cube");
        assert_eq!(EntityType::from_id(157), Some(EntityType::FishingBobber));
    }

    #[test]
    fn test_entity_is_projectile() {
        assert!(EntityType::Arrow.is_projectile());
        assert!(EntityType::Snowball.is_projectile());
        assert!(!EntityType::Player.is_projectile());
        assert!(!EntityType::Cow.is_projectile());
    }
}
