//! Game rules enum and utilities
//!
//! Ported from: org/geysermc/geyser/level/GameRule.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GameRule.java
//!
//! This enum stores each gamerule along with the value type and the default.
//! It is used to construct the list for the settings menu.
//!
//! Updated in bd4387aba to 1.21.11 gamerule names and values.

/// Game rule type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleType {
    Boolean,
    Integer,
}

/// Minecraft game rules
///
/// Each gamerule has a translation key, a Java ID (derived from enum name),
/// type, and default value.
///
/// Updated in bd4387aba to match 1.21.11 gamerule names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameRule {
    // Boolean gamerules
    AdvanceTime,
    AdvanceWeather,
    AllowEnteringNetherUsingPortals,
    BlockDrops,
    BlockExplosionDropDecay,
    CommandBlocksWork,
    CommandBlockOutput,
    DrowningDamage,
    ElytraMovementCheck,
    EnderPearlsVanishOnDeath,
    EntityDrops,
    FallDamage,
    FireDamage,
    ForgiveDeadPlayers,
    FreezeDamage,
    GlobalSoundEvents,
    ImmediateRespawn,
    KeepInventory,
    LavaSourceConversion,
    LimitedCrafting,
    LocatorBar,
    LogAdminCommands,
    MobDrops,
    MobExplosionDropDecay,
    MobGriefing,
    NaturalHealthRegeneration,
    PlayerMovementCheck,
    ProjectilesCanBreakBlocks,
    Pvp,
    Raids,
    ReducedDebugInfo,
    SendCommandFeedback,
    ShowAdvancementMessages,
    ShowDeathMessages,
    SpawnerBlocksWork,
    SpawnMobs,
    SpawnMonsters,
    SpawnPatrols,
    SpawnPhantoms,
    SpawnWanderingTraders,
    SpawnWardens,
    SpectatorsGenerateChunks,
    SpreadVines,
    TntExplodes,
    TntExplosionDropDecay,
    UniversalAnger,
    WaterSourceConversion,

    // Integer gamerules
    FireSpreadRadiusAroundPlayer,
    MaxBlockModifications,
    MaxCommandForks,
    MaxCommandSequenceLength,
    MaxEntityCramming,
    MaxSnowAccumulationHeight,
    PlayersNetherPortalCreativeDelay,
    PlayersNetherPortalDefaultDelay,
    PlayersSleepingPercentage,
    RandomTickSpeed,
    RespawnRadius,
}

impl GameRule {
    /// All game rule values
    pub const VALUES: &'static [GameRule] = &[
        GameRule::AdvanceTime,
        GameRule::AdvanceWeather,
        GameRule::AllowEnteringNetherUsingPortals,
        GameRule::BlockDrops,
        GameRule::BlockExplosionDropDecay,
        GameRule::CommandBlocksWork,
        GameRule::CommandBlockOutput,
        GameRule::DrowningDamage,
        GameRule::ElytraMovementCheck,
        GameRule::EnderPearlsVanishOnDeath,
        GameRule::EntityDrops,
        GameRule::FallDamage,
        GameRule::FireDamage,
        GameRule::FireSpreadRadiusAroundPlayer,
        GameRule::ForgiveDeadPlayers,
        GameRule::FreezeDamage,
        GameRule::GlobalSoundEvents,
        GameRule::ImmediateRespawn,
        GameRule::KeepInventory,
        GameRule::LavaSourceConversion,
        GameRule::LimitedCrafting,
        GameRule::LocatorBar,
        GameRule::LogAdminCommands,
        GameRule::MaxBlockModifications,
        GameRule::MaxCommandForks,
        GameRule::MaxCommandSequenceLength,
        GameRule::MaxEntityCramming,
        GameRule::MaxSnowAccumulationHeight,
        GameRule::MobDrops,
        GameRule::MobExplosionDropDecay,
        GameRule::MobGriefing,
        GameRule::NaturalHealthRegeneration,
        GameRule::PlayerMovementCheck,
        GameRule::PlayersNetherPortalCreativeDelay,
        GameRule::PlayersNetherPortalDefaultDelay,
        GameRule::PlayersSleepingPercentage,
        GameRule::ProjectilesCanBreakBlocks,
        GameRule::Pvp,
        GameRule::Raids,
        GameRule::RandomTickSpeed,
        GameRule::ReducedDebugInfo,
        GameRule::RespawnRadius,
        GameRule::SendCommandFeedback,
        GameRule::ShowAdvancementMessages,
        GameRule::ShowDeathMessages,
        GameRule::SpawnerBlocksWork,
        GameRule::SpawnMobs,
        GameRule::SpawnMonsters,
        GameRule::SpawnPatrols,
        GameRule::SpawnPhantoms,
        GameRule::SpawnWanderingTraders,
        GameRule::SpawnWardens,
        GameRule::SpectatorsGenerateChunks,
        GameRule::SpreadVines,
        GameRule::TntExplodes,
        GameRule::TntExplosionDropDecay,
        GameRule::UniversalAnger,
        GameRule::WaterSourceConversion,
    ];

    /// Get the Java protocol ID for this gamerule
    ///
    /// Returns the lowercase enum name (e.g., "advance_time", "keep_inventory").
    /// In 1.21.11+, Java gamerule names use snake_case.
    pub fn java_id(&self) -> &'static str {
        match self {
            GameRule::AdvanceTime => "advance_time",
            GameRule::AdvanceWeather => "advance_weather",
            GameRule::AllowEnteringNetherUsingPortals => "allow_entering_nether_using_portals",
            GameRule::BlockDrops => "block_drops",
            GameRule::BlockExplosionDropDecay => "block_explosion_drop_decay",
            GameRule::CommandBlocksWork => "command_blocks_work",
            GameRule::CommandBlockOutput => "command_block_output",
            GameRule::DrowningDamage => "drowning_damage",
            GameRule::ElytraMovementCheck => "elytra_movement_check",
            GameRule::EnderPearlsVanishOnDeath => "ender_pearls_vanish_on_death",
            GameRule::EntityDrops => "entity_drops",
            GameRule::FallDamage => "fall_damage",
            GameRule::FireDamage => "fire_damage",
            GameRule::FireSpreadRadiusAroundPlayer => "fire_spread_radius_around_player",
            GameRule::ForgiveDeadPlayers => "forgive_dead_players",
            GameRule::FreezeDamage => "freeze_damage",
            GameRule::GlobalSoundEvents => "global_sound_events",
            GameRule::ImmediateRespawn => "immediate_respawn",
            GameRule::KeepInventory => "keep_inventory",
            GameRule::LavaSourceConversion => "lava_source_conversion",
            GameRule::LimitedCrafting => "limited_crafting",
            GameRule::LocatorBar => "locator_bar",
            GameRule::LogAdminCommands => "log_admin_commands",
            GameRule::MaxBlockModifications => "max_block_modifications",
            GameRule::MaxCommandForks => "max_command_forks",
            GameRule::MaxCommandSequenceLength => "max_command_sequence_length",
            GameRule::MaxEntityCramming => "max_entity_cramming",
            GameRule::MaxSnowAccumulationHeight => "max_snow_accumulation_height",
            GameRule::MobDrops => "mob_drops",
            GameRule::MobExplosionDropDecay => "mob_explosion_drop_decay",
            GameRule::MobGriefing => "mob_griefing",
            GameRule::NaturalHealthRegeneration => "natural_health_regeneration",
            GameRule::PlayerMovementCheck => "player_movement_check",
            GameRule::PlayersNetherPortalCreativeDelay => "players_nether_portal_creative_delay",
            GameRule::PlayersNetherPortalDefaultDelay => "players_nether_portal_default_delay",
            GameRule::PlayersSleepingPercentage => "players_sleeping_percentage",
            GameRule::ProjectilesCanBreakBlocks => "projectiles_can_break_blocks",
            GameRule::Pvp => "pvp",
            GameRule::Raids => "raids",
            GameRule::RandomTickSpeed => "random_tick_speed",
            GameRule::ReducedDebugInfo => "reduced_debug_info",
            GameRule::RespawnRadius => "respawn_radius",
            GameRule::SendCommandFeedback => "send_command_feedback",
            GameRule::ShowAdvancementMessages => "show_advancement_messages",
            GameRule::ShowDeathMessages => "show_death_messages",
            GameRule::SpawnerBlocksWork => "spawner_blocks_work",
            GameRule::SpawnMobs => "spawn_mobs",
            GameRule::SpawnMonsters => "spawn_monsters",
            GameRule::SpawnPatrols => "spawn_patrols",
            GameRule::SpawnPhantoms => "spawn_phantoms",
            GameRule::SpawnWanderingTraders => "spawn_wandering_traders",
            GameRule::SpawnWardens => "spawn_wardens",
            GameRule::SpectatorsGenerateChunks => "spectators_generate_chunks",
            GameRule::SpreadVines => "spread_vines",
            GameRule::TntExplodes => "tnt_explodes",
            GameRule::TntExplosionDropDecay => "tnt_explosion_drop_decay",
            GameRule::UniversalAnger => "universal_anger",
            GameRule::WaterSourceConversion => "water_source_conversion",
        }
    }

    /// Get the translation key for this gamerule (used in settings form)
    ///
    /// Returns the translation key like "gamerule.doDaylightCycle".
    /// Added in bd4387aba to replace "gamerule." + javaID concatenation.
    pub fn translation(&self) -> &'static str {
        match self {
            GameRule::AdvanceTime => "gamerule.doDaylightCycle",
            GameRule::AdvanceWeather => "gamerule.doWeatherCycle",
            GameRule::AllowEnteringNetherUsingPortals => "gamerule.allowEnteringNetherUsingPortals",
            GameRule::BlockDrops => "gamerule.doTileDrops",
            GameRule::BlockExplosionDropDecay => "gamerule.blockExplosionDropDecay",
            GameRule::CommandBlocksWork => "gamerule.commandBlocksEnabled",
            GameRule::CommandBlockOutput => "gamerule.commandBlockOutput",
            GameRule::DrowningDamage => "gamerule.drowningDamage",
            GameRule::ElytraMovementCheck => "gamerule.minecraft.elytra_movement_check",
            GameRule::EnderPearlsVanishOnDeath => "gamerule.enderPearlsVanishOnDeath",
            GameRule::EntityDrops => "gamerule.doEntityDrops",
            GameRule::FallDamage => "gamerule.fallDamage",
            GameRule::FireDamage => "gamerule.fireDamage",
            GameRule::FireSpreadRadiusAroundPlayer => {
                "gamerule.minecraft.fire_spread_radius_around_player"
            }
            GameRule::ForgiveDeadPlayers => "gamerule.forgiveDeadPlayers",
            GameRule::FreezeDamage => "gamerule.freezeDamage",
            GameRule::GlobalSoundEvents => "gamerule.globalSoundEvents",
            GameRule::ImmediateRespawn => "gamerule.doImmediateRespawn",
            GameRule::KeepInventory => "gamerule.keepInventory",
            GameRule::LavaSourceConversion => "gamerule.lavaSourceConversion",
            GameRule::LimitedCrafting => "gamerule.doLimitedCrafting",
            GameRule::LocatorBar => "gamerule.locatorBar",
            GameRule::LogAdminCommands => "gamerule.logAdminCommands",
            GameRule::MaxBlockModifications => "gamerule.commandModificationBlockLimit",
            GameRule::MaxCommandForks => "gamerule.maxCommandForkCount",
            GameRule::MaxCommandSequenceLength => "gamerule.maxCommandChainLength",
            GameRule::MaxEntityCramming => "gamerule.maxEntityCramming",
            GameRule::MaxSnowAccumulationHeight => "gamerule.snowAccumulationHeight",
            GameRule::MobDrops => "gamerule.doMobLoot",
            GameRule::MobExplosionDropDecay => "gamerule.mobExplosionDropDecay",
            GameRule::MobGriefing => "gamerule.mobGriefing",
            GameRule::NaturalHealthRegeneration => "gamerule.naturalRegeneration",
            GameRule::PlayerMovementCheck => "gamerule.minecraft.player_movement_check",
            GameRule::PlayersNetherPortalCreativeDelay => {
                "gamerule.playersNetherPortalCreativeDelay"
            }
            GameRule::PlayersNetherPortalDefaultDelay => "gamerule.playersNetherPortalDefaultDelay",
            GameRule::PlayersSleepingPercentage => "gamerule.playersSleepingPercentage",
            GameRule::ProjectilesCanBreakBlocks => "gamerule.projectilesCanBreakBlocks",
            GameRule::Pvp => "gamerule.pvp",
            GameRule::Raids => "gamerule.minecraft.raids",
            GameRule::RandomTickSpeed => "gamerule.randomTickSpeed",
            GameRule::ReducedDebugInfo => "gamerule.reducedDebugInfo",
            GameRule::RespawnRadius => "gamerule.spawnRadius",
            GameRule::SendCommandFeedback => "gamerule.sendCommandFeedback",
            GameRule::ShowAdvancementMessages => "gamerule.announceAdvancements",
            GameRule::ShowDeathMessages => "gamerule.showDeathMessages",
            GameRule::SpawnerBlocksWork => "gamerule.spawnerBlocksEnabled",
            GameRule::SpawnMobs => "gamerule.doMobSpawning",
            GameRule::SpawnMonsters => "gamerule.spawnMonsters",
            GameRule::SpawnPatrols => "gamerule.doPatrolSpawning",
            GameRule::SpawnPhantoms => "gamerule.doInsomnia",
            GameRule::SpawnWanderingTraders => "gamerule.doTraderSpawning",
            GameRule::SpawnWardens => "gamerule.doWardenSpawning",
            GameRule::SpectatorsGenerateChunks => "gamerule.spectatorsGenerateChunks",
            GameRule::SpreadVines => "gamerule.doVinesSpread",
            GameRule::TntExplodes => "gamerule.tntExplodes",
            GameRule::TntExplosionDropDecay => "gamerule.tntExplosionDropDecay",
            GameRule::UniversalAnger => "gamerule.universalAnger",
            GameRule::WaterSourceConversion => "gamerule.waterSourceConversion",
        }
    }

    /// Get the type of this gamerule
    pub fn rule_type(&self) -> GameRuleType {
        match self {
            GameRule::FireSpreadRadiusAroundPlayer
            | GameRule::MaxBlockModifications
            | GameRule::MaxCommandForks
            | GameRule::MaxCommandSequenceLength
            | GameRule::MaxEntityCramming
            | GameRule::MaxSnowAccumulationHeight
            | GameRule::PlayersNetherPortalCreativeDelay
            | GameRule::PlayersNetherPortalDefaultDelay
            | GameRule::PlayersSleepingPercentage
            | GameRule::RandomTickSpeed
            | GameRule::RespawnRadius => GameRuleType::Integer,
            _ => GameRuleType::Boolean,
        }
    }

    /// Get the default boolean value
    pub fn default_bool(&self) -> bool {
        match self {
            GameRule::AdvanceTime => true,
            GameRule::AdvanceWeather => true,
            GameRule::AllowEnteringNetherUsingPortals => true,
            GameRule::BlockDrops => true,
            GameRule::BlockExplosionDropDecay => true,
            GameRule::CommandBlocksWork => true,
            GameRule::CommandBlockOutput => true,
            GameRule::DrowningDamage => true,
            GameRule::ElytraMovementCheck => true,
            GameRule::EnderPearlsVanishOnDeath => true,
            GameRule::EntityDrops => true,
            GameRule::FallDamage => true,
            GameRule::FireDamage => true,
            GameRule::ForgiveDeadPlayers => true,
            GameRule::FreezeDamage => true,
            GameRule::GlobalSoundEvents => true,
            GameRule::ImmediateRespawn => false,
            GameRule::KeepInventory => false,
            GameRule::LavaSourceConversion => false,
            GameRule::LimitedCrafting => false,
            GameRule::LocatorBar => true,
            GameRule::LogAdminCommands => true,
            GameRule::MobDrops => true,
            GameRule::MobExplosionDropDecay => true,
            GameRule::MobGriefing => true,
            GameRule::NaturalHealthRegeneration => true,
            GameRule::PlayerMovementCheck => true,
            GameRule::ProjectilesCanBreakBlocks => true,
            GameRule::Pvp => true,
            GameRule::Raids => true,
            GameRule::ReducedDebugInfo => false,
            GameRule::SendCommandFeedback => true,
            GameRule::ShowAdvancementMessages => true,
            GameRule::ShowDeathMessages => true,
            GameRule::SpawnerBlocksWork => true,
            GameRule::SpawnMobs => true,
            GameRule::SpawnMonsters => true,
            GameRule::SpawnPatrols => true,
            GameRule::SpawnPhantoms => true,
            GameRule::SpawnWanderingTraders => true,
            GameRule::SpawnWardens => true,
            GameRule::SpectatorsGenerateChunks => true,
            GameRule::SpreadVines => true,
            GameRule::TntExplodes => true,
            GameRule::TntExplosionDropDecay => false,
            GameRule::UniversalAnger => false,
            GameRule::WaterSourceConversion => true,
            // Integer types return false
            _ => false,
        }
    }

    /// Get the default integer value
    pub fn default_int(&self) -> i32 {
        match self {
            GameRule::FireSpreadRadiusAroundPlayer => 128,
            GameRule::MaxBlockModifications => 32768,
            GameRule::MaxCommandForks => 65536,
            GameRule::MaxCommandSequenceLength => 65536,
            GameRule::MaxEntityCramming => 24,
            GameRule::MaxSnowAccumulationHeight => 1,
            GameRule::PlayersNetherPortalCreativeDelay => 0,
            GameRule::PlayersNetherPortalDefaultDelay => 80,
            GameRule::PlayersSleepingPercentage => 100,
            GameRule::RandomTickSpeed => 3,
            GameRule::RespawnRadius => 10,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gamerule_types() {
        assert_eq!(GameRule::AdvanceTime.rule_type(), GameRuleType::Boolean);
        assert_eq!(GameRule::RandomTickSpeed.rule_type(), GameRuleType::Integer);
    }

    #[test]
    fn test_gamerule_java_ids() {
        assert_eq!(GameRule::AdvanceTime.java_id(), "advance_time");
        assert_eq!(GameRule::KeepInventory.java_id(), "keep_inventory");
    }

    #[test]
    fn test_gamerule_translations() {
        assert_eq!(
            GameRule::AdvanceTime.translation(),
            "gamerule.doDaylightCycle"
        );
        assert_eq!(
            GameRule::KeepInventory.translation(),
            "gamerule.keepInventory"
        );
    }

    #[test]
    fn test_gamerule_defaults() {
        assert!(GameRule::AdvanceTime.default_bool());
        assert!(!GameRule::KeepInventory.default_bool());
        assert_eq!(GameRule::RandomTickSpeed.default_int(), 3);
        assert_eq!(GameRule::RespawnRadius.default_int(), 10);
    }

    #[test]
    fn test_gamerule_count() {
        // 1.21.11 has 58 gamerules (47 boolean + 11 integer)
        assert_eq!(GameRule::VALUES.len(), 58);
    }
}
