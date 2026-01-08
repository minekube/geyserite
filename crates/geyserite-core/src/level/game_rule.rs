//! Game rules enum and utilities
//!
//! Ported from: org/geysermc/geyser/level/GameRule.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GameRule.java
//!
//! This enum stores each gamerule along with the value type and the default.
//! It is used to construct the list for the settings menu.

/// Game rule type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleType {
    Boolean,
    Integer,
}

/// Minecraft game rules
///
/// Each gamerule has a Java ID, type, and default value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameRule {
    // Boolean gamerules
    AnnounceAdvancements,
    CommandBlockOutput,
    DisableElytraMovementCheck,
    DisableRaids,
    DoDaylightCycle,
    DoEntityDrops,
    DoFireTick,
    DoImmediateRespawn,
    DoInsomnia,
    DoLimitedCrafting,
    DoMobLoot,
    DoMobSpawning,
    DoPatrolSpawning,
    DoTileDrops,
    DoTraderSpawning,
    DoWeatherCycle,
    DrowningDamage,
    FallDamage,
    FireDamage,
    FreezeDamage,
    ForgiveDeadPlayers,
    KeepInventory,
    LogAdminCommands,
    MobGriefing,
    NaturalRegeneration,
    ReducedDebugInfo,
    SendCommandFeedback,
    ShowDeathMessages,
    SpectatorsGenerateChunks,
    UniversalAnger,
    LocatorBar,
    AllowEnteringNetherUsingPortals,
    CommandBlocksEnabled,
    Pvp,
    SpawnMonsters,
    SpawnerBlocksEnabled,

    // Integer gamerules
    MaxCommandChainLength,
    MaxEntityCramming,
    PlayersSleepingPercentage,
    RandomTickSpeed,
    SpawnRadius,
}

impl GameRule {
    /// All game rule values
    pub const VALUES: &'static [GameRule] = &[
        GameRule::AnnounceAdvancements,
        GameRule::CommandBlockOutput,
        GameRule::DisableElytraMovementCheck,
        GameRule::DisableRaids,
        GameRule::DoDaylightCycle,
        GameRule::DoEntityDrops,
        GameRule::DoFireTick,
        GameRule::DoImmediateRespawn,
        GameRule::DoInsomnia,
        GameRule::DoLimitedCrafting,
        GameRule::DoMobLoot,
        GameRule::DoMobSpawning,
        GameRule::DoPatrolSpawning,
        GameRule::DoTileDrops,
        GameRule::DoTraderSpawning,
        GameRule::DoWeatherCycle,
        GameRule::DrowningDamage,
        GameRule::FallDamage,
        GameRule::FireDamage,
        GameRule::FreezeDamage,
        GameRule::ForgiveDeadPlayers,
        GameRule::KeepInventory,
        GameRule::LogAdminCommands,
        GameRule::MaxCommandChainLength,
        GameRule::MaxEntityCramming,
        GameRule::MobGriefing,
        GameRule::NaturalRegeneration,
        GameRule::PlayersSleepingPercentage,
        GameRule::RandomTickSpeed,
        GameRule::ReducedDebugInfo,
        GameRule::SendCommandFeedback,
        GameRule::ShowDeathMessages,
        GameRule::SpawnRadius,
        GameRule::SpectatorsGenerateChunks,
        GameRule::UniversalAnger,
        GameRule::LocatorBar,
        GameRule::AllowEnteringNetherUsingPortals,
        GameRule::CommandBlocksEnabled,
        GameRule::Pvp,
        GameRule::SpawnMonsters,
        GameRule::SpawnerBlocksEnabled,
    ];

    /// Get the Java ID for this gamerule
    pub fn java_id(&self) -> &'static str {
        match self {
            GameRule::AnnounceAdvancements => "announceAdvancements",
            GameRule::CommandBlockOutput => "commandBlockOutput",
            GameRule::DisableElytraMovementCheck => "disableElytraMovementCheck",
            GameRule::DisableRaids => "disableRaids",
            GameRule::DoDaylightCycle => "doDaylightCycle",
            GameRule::DoEntityDrops => "doEntityDrops",
            GameRule::DoFireTick => "doFireTick",
            GameRule::DoImmediateRespawn => "doImmediateRespawn",
            GameRule::DoInsomnia => "doInsomnia",
            GameRule::DoLimitedCrafting => "doLimitedCrafting",
            GameRule::DoMobLoot => "doMobLoot",
            GameRule::DoMobSpawning => "doMobSpawning",
            GameRule::DoPatrolSpawning => "doPatrolSpawning",
            GameRule::DoTileDrops => "doTileDrops",
            GameRule::DoTraderSpawning => "doTraderSpawning",
            GameRule::DoWeatherCycle => "doWeatherCycle",
            GameRule::DrowningDamage => "drowningDamage",
            GameRule::FallDamage => "fallDamage",
            GameRule::FireDamage => "fireDamage",
            GameRule::FreezeDamage => "freezeDamage",
            GameRule::ForgiveDeadPlayers => "forgiveDeadPlayers",
            GameRule::KeepInventory => "keepInventory",
            GameRule::LogAdminCommands => "logAdminCommands",
            GameRule::MaxCommandChainLength => "maxCommandChainLength",
            GameRule::MaxEntityCramming => "maxEntityCramming",
            GameRule::MobGriefing => "mobGriefing",
            GameRule::NaturalRegeneration => "naturalRegeneration",
            GameRule::PlayersSleepingPercentage => "playersSleepingPercentage",
            GameRule::RandomTickSpeed => "randomTickSpeed",
            GameRule::ReducedDebugInfo => "reducedDebugInfo",
            GameRule::SendCommandFeedback => "sendCommandFeedback",
            GameRule::ShowDeathMessages => "showDeathMessages",
            GameRule::SpawnRadius => "spawnRadius",
            GameRule::SpectatorsGenerateChunks => "spectatorsGenerateChunks",
            GameRule::UniversalAnger => "universalAnger",
            GameRule::LocatorBar => "locatorBar",
            GameRule::AllowEnteringNetherUsingPortals => "allowEnteringNetherUsingPortals",
            GameRule::CommandBlocksEnabled => "commandBlocksEnabled",
            GameRule::Pvp => "pvp",
            GameRule::SpawnMonsters => "spawnMonsters",
            GameRule::SpawnerBlocksEnabled => "spawnerBlocksEnabled",
        }
    }

    /// Get the type of this gamerule
    pub fn rule_type(&self) -> GameRuleType {
        match self {
            GameRule::MaxCommandChainLength
            | GameRule::MaxEntityCramming
            | GameRule::PlayersSleepingPercentage
            | GameRule::RandomTickSpeed
            | GameRule::SpawnRadius => GameRuleType::Integer,
            _ => GameRuleType::Boolean,
        }
    }

    /// Get the default boolean value
    pub fn default_bool(&self) -> bool {
        match self {
            GameRule::AnnounceAdvancements => true,
            GameRule::CommandBlockOutput => true,
            GameRule::DisableElytraMovementCheck => false,
            GameRule::DisableRaids => false,
            GameRule::DoDaylightCycle => true,
            GameRule::DoEntityDrops => true,
            GameRule::DoFireTick => true,
            GameRule::DoImmediateRespawn => false,
            GameRule::DoInsomnia => true,
            GameRule::DoLimitedCrafting => false,
            GameRule::DoMobLoot => true,
            GameRule::DoMobSpawning => true,
            GameRule::DoPatrolSpawning => true,
            GameRule::DoTileDrops => true,
            GameRule::DoTraderSpawning => true,
            GameRule::DoWeatherCycle => true,
            GameRule::DrowningDamage => true,
            GameRule::FallDamage => true,
            GameRule::FireDamage => true,
            GameRule::FreezeDamage => true,
            GameRule::ForgiveDeadPlayers => true,
            GameRule::KeepInventory => false,
            GameRule::LogAdminCommands => true,
            GameRule::MobGriefing => true,
            GameRule::NaturalRegeneration => true,
            GameRule::ReducedDebugInfo => false,
            GameRule::SendCommandFeedback => true,
            GameRule::ShowDeathMessages => true,
            GameRule::SpectatorsGenerateChunks => true,
            GameRule::UniversalAnger => false,
            GameRule::LocatorBar => true,
            GameRule::AllowEnteringNetherUsingPortals => true,
            GameRule::CommandBlocksEnabled => true,
            GameRule::Pvp => true,
            GameRule::SpawnMonsters => true,
            GameRule::SpawnerBlocksEnabled => true,
            // Integer types return false
            _ => false,
        }
    }

    /// Get the default integer value
    pub fn default_int(&self) -> i32 {
        match self {
            GameRule::MaxCommandChainLength => 65536,
            GameRule::MaxEntityCramming => 24,
            GameRule::PlayersSleepingPercentage => 100,
            GameRule::RandomTickSpeed => 3,
            GameRule::SpawnRadius => 10,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gamerule_types() {
        assert_eq!(GameRule::DoDaylightCycle.rule_type(), GameRuleType::Boolean);
        assert_eq!(GameRule::RandomTickSpeed.rule_type(), GameRuleType::Integer);
    }

    #[test]
    fn test_gamerule_java_ids() {
        assert_eq!(GameRule::DoDaylightCycle.java_id(), "doDaylightCycle");
        assert_eq!(GameRule::KeepInventory.java_id(), "keepInventory");
    }

    #[test]
    fn test_gamerule_defaults() {
        assert!(GameRule::DoDaylightCycle.default_bool());
        assert!(!GameRule::KeepInventory.default_bool());
        assert_eq!(GameRule::RandomTickSpeed.default_int(), 3);
        assert_eq!(GameRule::SpawnRadius.default_int(), 10);
    }
}
