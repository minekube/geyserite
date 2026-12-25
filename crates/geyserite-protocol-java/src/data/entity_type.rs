//! Entity type enumeration
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/type/EntityType.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/entity/type/EntityType.java

crate::packet::numbered! {
    /// Java Edition entity types
    ///
    /// The ordinal value matches the protocol ID sent over the network.
    enum EntityType: u32 {
        AcaciaBoat, AcaciaChestBoat, Allay, AreaEffectCloud, Armadillo, ArmorStand, Arrow, Axolotl,
        BambooChestRaft, BambooRaft, Bat, Bee, BirchBoat, BirchChestBoat, Blaze, BlockDisplay,
        Bogged, Breeze, BreezeWindCharge, Camel, CamelHusk, Cat, CaveSpider, CherryBoat,
        CherryChestBoat, ChestMinecart, Chicken, Cod, CopperGolem, CommandBlockMinecart, Cow,
        Creaking, Creeper, Cushion, DarkOakBoat, DarkOakChestBoat, Dolphin, Donkey, DragonFireball,
        Drowned, Egg, ElderGuardian, Enderman, Endermite, EnderDragon, EnderPearl, EndCrystal,
        Evoker, EvokerFangs, ExperienceBottle, ExperienceOrb, EyeOfEnder, FallingBlock, Fireball,
        FireworkRocket, Fox, Frog, Frostbite, FurnaceMinecart, Ghast, HappyGhast, Giant,
        GlowItemFrame, GlowSquid, Goat, Guardian, Hoglin, HopperMinecart, Horse, Husk, IceBall,
        Illusioner, Interaction, IronGolem, Item, ItemDisplay, ItemFrame, JungleBoat,
        JungleChestBoat, LeashKnot, LightningBolt, Llama, LlamaSpit, MagmaCube, MangroveBoat,
        MangroveChestBoat, Mannequin, Marker, Minecart, Mooshroom, Mule, Nautilus, OakBoat,
        OakChestBoat, Ocelot, OminousItemSpawner, Painting, PaleOakBoat, PaleOakChestBoat, Panda,
        Parched, Parrot, Phantom, Pig, Piglin, PiglinBrute, Pillager, PolarBear, PoplarBoat,
        PoplarChestBoat, SplashPotion, LingeringPotion, Pufferfish, Rabbit, Ravager, Salmon, Sheep,
        Shulker, ShulkerBullet, Silverfish, Skeleton, SkeletonHorse, Slime, SmallFireball, Sniffer,
        Snowball, SnowGolem, SpawnerMinecart, SpectralArrow, Spider, SpruceBoat, SpruceChestBoat,
        Squid, Stray, Strider, SulfurCube, Tadpole, TextDisplay, Tnt, TntMinecart, TraderLlama,
        Trident, TropicalFish, Turtle, Vex, Villager, Vindicator, WanderingTrader, Warden,
        WindCharge, Witch, Wither, WitherSkeleton, WitherSkull, Wolf, Zoglin, Zombie, ZombieHorse,
        ZombieNautilus, ZombieVillager, ZombifiedPiglin, Player, FishingBobber,
    }
}

impl EntityType {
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
                | Self::IceBall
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
            Self::Cushion => "cushion",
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
            Self::Frostbite => "frostbite",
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
            Self::IceBall => "ice_ball",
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
            Self::PoplarBoat => "poplar_boat",
            Self::PoplarChestBoat => "poplar_chest_boat",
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
        assert_eq!(EntityType::from_id(161), Some(EntityType::Player));
        assert_eq!(EntityType::from_id(200), None);
    }

    /// The new types of 26.4.1 move all that follow
    #[test]
    fn test_new_types_and_shifted_ids() {
        assert_eq!(EntityType::from_id(134), Some(EntityType::Strider));
        assert_eq!(EntityType::from_id(135), Some(EntityType::SulfurCube));
        assert_eq!(EntityType::from_id(136), Some(EntityType::Tadpole));
        assert_eq!(EntityType::SulfurCube.name(), "sulfur_cube");
        assert_eq!(EntityType::from_id(162), Some(EntityType::FishingBobber));
        assert_eq!(EntityType::from_id(33), Some(EntityType::Cushion));
        assert_eq!(EntityType::IceBall.name(), "ice_ball");
        assert_eq!(EntityType::VALUES.len(), 163);
    }

    #[test]
    fn test_entity_is_projectile() {
        assert!(EntityType::Arrow.is_projectile());
        assert!(EntityType::Snowball.is_projectile());
        assert!(EntityType::IceBall.is_projectile());
        assert!(!EntityType::Player.is_projectile());
        assert!(!EntityType::Cow.is_projectile());
    }
}
