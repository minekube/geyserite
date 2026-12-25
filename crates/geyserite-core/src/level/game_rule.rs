//! Game rules model, categories, and settings-menu data building
//!
//! Ported from:
//! - org/geysermc/geyser/level/gamerule/GameRule.java
//! - org/geysermc/geyser/level/gamerule/GameRuleCategory.java
//! - org/geysermc/geyser/level/gamerule/GameRules.java
//! - org/geysermc/geyser/level/gamerule/GameRuleHandler.java (partial - see below)
//! - org/geysermc/geyser/util/TypeAdapter.java (static Rust equivalent - see below)
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/gamerule
//!
//! Ported from upstream commit `0ab613f01` ("Implement new gamerule menu (#6304)"),
//! within the unported `7ccf9d3a0..ee8e3d5c0` range. This replaces Java's old flat
//! `org/geysermc/geyser/level/GameRule.java` enum with a richer per-rule model
//! (category, min/max bounds for integer rules) and adds the `max_minecart_speed`
//! gamerule (previously tracked by a `// TODO gamerules with feature flags` comment
//! on the old enum).
//!
//! ## Settings-menu request/response flow
//!
//! The request/response flow itself (`GameRuleHandler.requestGamerules()`/
//! `onGamerulesReceived()`, `GameruleCommand.java`, `JavaGameRuleValuesTranslator.java`) was
//! deferred pending `ClientboundGameRuleValuesPacket`/`ServerboundSetGameRulePacket`/
//! `ClientCommand.REQUEST_GAMERULE_VALUES` (MCProtocolLib `39fa9e82`, "26.1-snapshot-3") - a
//! blocker also hit independently by `crates/geyserite-core/src/util/settings_utils.rs` for the
//! old gamerule section of the `/settings` form. All three packet/command pieces now exist
//! (registered at protocol 775's real IDs 39/57 - see `geyserite-protocol-java`'s
//! `minecraft_codec.rs`), so the flow is now wired: [`GameRuleRequestState`] plus
//! `GeyserSession::request_gamerules`/`on_gamerules_received`/`show_gamerule_waiting_form` (in
//! `session/session.rs`) and the `GameruleCommand` in
//! `command/defaults/gamerule.rs`.
//!
//! What's built here (needs no packets, reuses this port's existing forms infrastructure -
//! `CustomFormElement`, matching Java's `cumulus` `Component`/`ToggleComponent`/`InputComponent`):
//! - The full data model: [`GameRuleCategory`], the per-rule category/min/max/default,
//!   and the new `max_minecart_speed` rule ([`GameRule::MaxMinecartSpeed`]).
//! - [`GameRule::to_component`] - per-rule form component building (`GameRule.toComponent`).
//! - [`build_gamerule_menu`] - per-category grouped, sorted form assembly
//!   (the pure part of `GameRuleHandler.onGamerulesReceived`, minus the packet
//!   receive/send and `State` scheduling machinery).
//! - [`handle_update`] - per-entry parse/validate/diff logic (`GameRuleHandler.handleUpdate`).
//!
//! ## Note: no separate `TypeAdapter` port
//!
//! Java's `util/TypeAdapter.java` is a small generic `record TypeAdapter<T>(Class<T> type,
//! Function<Object, T> parser)` used so `GameRule<T>` can hold a type-erased parser for its
//! generic value type. Rust's `GameRule` already dispatches statically per rule kind via
//! [`GameRuleType`] (`Boolean` vs `Integer`), so the two concrete parsers Java defines
//! (`TypeAdapter.BOOLEAN`, `TypeAdapter.INTEGER`) are inlined directly as the boolean/integer
//! parsing behavior in [`GameRule::to_component`] and [`handle_update`] below (matching
//! `Boolean.parseBoolean`/`Integer.parseInt` semantics exactly) instead of being ported as a
//! separate generic type - a reflection-style `Class<T>` + type-erased parser has no
//! idiomatic Rust equivalent and would add no behavior.
//!
//! ## Note: a likely upstream data bug, preserved as-is
//!
//! `GameRules.java`'s `GameRule.Int` constructor is `Int(String key, GameRuleCategory
//! category, Integer defaultValue, int max, int min)` (`defaultValue` then `max` then
//! `min`). For every *pre-existing* integer gamerule, the literal `defaultValue` argument
//! at the call site does not match this port's already-established, independently-sourced
//! "true" default (ported earlier from the old flat `GameRule.java`, which only had a
//! single default field, no min/max) - instead, the literal `min` argument matches it,
//! for all 11 entries, with no exceptions. That is consistent with the `defaultValue` and
//! `min` positional arguments having been swapped at every call site (the commit's own
//! history mentions a "min/max swap" fix, so this may be a related, not-fully-fixed
//! instance). This port does **not** silently "fix" that: `default_bool()`/`default_int()`
//! below are left exactly as this port already had them (unrelated to, and unmodified by,
//! this port), while [`GameRule::min_bound`]/[`GameRule::max_bound`]/[`GameRule::validate_int`]
//! faithfully mirror Java's literal (possibly buggy) `min`/`max` fields, including for the
//! new `max_minecart_speed` rule below, whose *literal* Java default (`1`) does not even
//! satisfy its own literal `min` bound (`8`) - ported exactly as written, not guessed at or
//! corrected. Worth an upstream bug report if/when this subsystem gets wired up for real.

use crate::session::cache::FormValue;
use crate::session::CustomFormElement;

/// Category grouping for the gamerule settings menu.
///
/// Ported from: `org/geysermc/geyser/level/gamerule/GameRuleCategory.java`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameRuleCategory {
    Player,
    Mobs,
    Spawning,
    Drops,
    Updates,
    Chat,
    Misc,
}

impl GameRuleCategory {
    /// All categories, matching Java's `GameRuleCategory.values()` declaration order.
    pub const VALUES: &'static [GameRuleCategory] = &[
        GameRuleCategory::Player,
        GameRuleCategory::Mobs,
        GameRuleCategory::Spawning,
        GameRuleCategory::Drops,
        GameRuleCategory::Updates,
        GameRuleCategory::Chat,
        GameRuleCategory::Misc,
    ];

    /// Namespaced id, matches Java's `id()` (`MinecraftKey.key(name().toLowerCase())`).
    pub fn id(&self) -> &'static str {
        match self {
            GameRuleCategory::Player => "minecraft:player",
            GameRuleCategory::Mobs => "minecraft:mobs",
            GameRuleCategory::Spawning => "minecraft:spawning",
            GameRuleCategory::Drops => "minecraft:drops",
            GameRuleCategory::Updates => "minecraft:updates",
            GameRuleCategory::Chat => "minecraft:chat",
            GameRuleCategory::Misc => "minecraft:misc",
        }
    }

    /// Translation key for the category label.
    ///
    /// Matches Java's `label()`: `"gamerule.category." + id().namespace() + "." + id().value()`.
    pub fn translation_key(&self) -> &'static str {
        match self {
            GameRuleCategory::Player => "gamerule.category.minecraft.player",
            GameRuleCategory::Mobs => "gamerule.category.minecraft.mobs",
            GameRuleCategory::Spawning => "gamerule.category.minecraft.spawning",
            GameRuleCategory::Drops => "gamerule.category.minecraft.drops",
            GameRuleCategory::Updates => "gamerule.category.minecraft.updates",
            GameRuleCategory::Chat => "gamerule.category.minecraft.chat",
            GameRuleCategory::Misc => "gamerule.category.minecraft.misc",
        }
    }

    /// Translated, bold-yellow label for this category's menu header.
    ///
    /// Matches Java's `label()` (`Component.translatable(...).color(YELLOW).style(BOLD)`)
    /// run through `MessageTranslator.convertMessage`. Takes `locale` directly (rather than
    /// a full `GeyserSession`, which Java's `label()` doesn't even take - only
    /// `GameRuleHandler` extracts `session.locale()` before calling `MessageTranslator`)
    /// to keep this pure and independently testable.
    pub fn label(&self, locale: &str) -> String {
        let json = format!(
            r#"{{"translate":"{}","color":"yellow","bold":true}}"#,
            self.translation_key()
        );
        crate::translator::text::convert_message(&json, locale)
    }
}

/// Game rule value type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleType {
    Boolean,
    Integer,
}

/// State of the settings-menu request/response flow for gamerules.
///
/// Matches Java's `GameRuleHandler.State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameRuleRequestState {
    #[default]
    NotRequested,
    Waiting,
    Shown,
}

/// Minecraft game rules
///
/// Each gamerule has a translation key, a Java ID (derived from enum name),
/// type, category, and default value (integer rules also carry min/max bounds).
///
/// Updated in bd4387aba to match 1.21.11 gamerule names; updated again porting
/// upstream `0ab613f01` to add categories, min/max bounds, and `max_minecart_speed`.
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
    MaxMinecartSpeed,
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
        GameRule::MaxMinecartSpeed,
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
            GameRule::MaxMinecartSpeed => "max_minecart_speed",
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

    /// The id in the registry of the game rules, which has them in the order of `VALUES`
    pub fn id(self) -> i32 {
        Self::VALUES.iter().position(|&rule| rule == self).expect("VALUES has every rule") as i32
    }

    /// Namespaced key, matches Java's `key()` (`MinecraftKey.key(javaId)`, which defaults
    /// the namespace to `minecraft` for an unprefixed value - see adventure's `Key.key(String)`).
    pub fn key(&self) -> String {
        format!("minecraft:{}", self.java_id())
    }

    /// Look up a gamerule by its namespaced key (the reverse of [`GameRule::key`]).
    ///
    /// Matches Java's `Registries.GAME_RULES.get(entry.getKey())` in
    /// `GameRuleHandler.onGamerulesReceived` - `None` for an unknown key (e.g. a future
    /// gamerule this port hasn't caught up on yet), matching Java's null-check-and-skip.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::VALUES.iter().copied().find(|rule| rule.key() == key)
    }

    /// Get the category of this gamerule, used to group it in the settings menu.
    ///
    /// Ported from the category argument of each `GameRules.java` registration.
    pub fn category(&self) -> GameRuleCategory {
        match self {
            GameRule::AdvanceTime => GameRuleCategory::Updates,
            GameRule::AdvanceWeather => GameRuleCategory::Updates,
            GameRule::AllowEnteringNetherUsingPortals => GameRuleCategory::Misc,
            GameRule::BlockDrops => GameRuleCategory::Drops,
            GameRule::BlockExplosionDropDecay => GameRuleCategory::Drops,
            GameRule::CommandBlocksWork => GameRuleCategory::Misc,
            GameRule::CommandBlockOutput => GameRuleCategory::Chat,
            GameRule::DrowningDamage => GameRuleCategory::Player,
            GameRule::ElytraMovementCheck => GameRuleCategory::Player,
            GameRule::EnderPearlsVanishOnDeath => GameRuleCategory::Player,
            GameRule::EntityDrops => GameRuleCategory::Drops,
            GameRule::FallDamage => GameRuleCategory::Player,
            GameRule::FireDamage => GameRuleCategory::Player,
            GameRule::FireSpreadRadiusAroundPlayer => GameRuleCategory::Updates,
            GameRule::ForgiveDeadPlayers => GameRuleCategory::Mobs,
            GameRule::FreezeDamage => GameRuleCategory::Player,
            GameRule::GlobalSoundEvents => GameRuleCategory::Misc,
            GameRule::ImmediateRespawn => GameRuleCategory::Player,
            GameRule::KeepInventory => GameRuleCategory::Player,
            GameRule::LavaSourceConversion => GameRuleCategory::Updates,
            GameRule::LimitedCrafting => GameRuleCategory::Player,
            GameRule::LocatorBar => GameRuleCategory::Player,
            GameRule::LogAdminCommands => GameRuleCategory::Chat,
            GameRule::MaxBlockModifications => GameRuleCategory::Misc,
            GameRule::MaxCommandForks => GameRuleCategory::Misc,
            GameRule::MaxCommandSequenceLength => GameRuleCategory::Misc,
            GameRule::MaxEntityCramming => GameRuleCategory::Mobs,
            GameRule::MaxMinecartSpeed => GameRuleCategory::Misc,
            GameRule::MaxSnowAccumulationHeight => GameRuleCategory::Updates,
            GameRule::MobDrops => GameRuleCategory::Drops,
            GameRule::MobExplosionDropDecay => GameRuleCategory::Drops,
            GameRule::MobGriefing => GameRuleCategory::Mobs,
            GameRule::NaturalHealthRegeneration => GameRuleCategory::Player,
            GameRule::PlayerMovementCheck => GameRuleCategory::Player,
            GameRule::PlayersNetherPortalCreativeDelay => GameRuleCategory::Player,
            GameRule::PlayersNetherPortalDefaultDelay => GameRuleCategory::Player,
            GameRule::PlayersSleepingPercentage => GameRuleCategory::Player,
            GameRule::ProjectilesCanBreakBlocks => GameRuleCategory::Drops,
            GameRule::Pvp => GameRuleCategory::Player,
            GameRule::Raids => GameRuleCategory::Mobs,
            GameRule::RandomTickSpeed => GameRuleCategory::Updates,
            GameRule::ReducedDebugInfo => GameRuleCategory::Misc,
            GameRule::RespawnRadius => GameRuleCategory::Player,
            GameRule::SendCommandFeedback => GameRuleCategory::Chat,
            GameRule::ShowAdvancementMessages => GameRuleCategory::Chat,
            GameRule::ShowDeathMessages => GameRuleCategory::Chat,
            GameRule::SpawnerBlocksWork => GameRuleCategory::Misc,
            GameRule::SpawnMobs => GameRuleCategory::Spawning,
            GameRule::SpawnMonsters => GameRuleCategory::Spawning,
            GameRule::SpawnPatrols => GameRuleCategory::Spawning,
            GameRule::SpawnPhantoms => GameRuleCategory::Spawning,
            GameRule::SpawnWanderingTraders => GameRuleCategory::Spawning,
            GameRule::SpawnWardens => GameRuleCategory::Spawning,
            GameRule::SpectatorsGenerateChunks => GameRuleCategory::Player,
            GameRule::SpreadVines => GameRuleCategory::Updates,
            GameRule::TntExplodes => GameRuleCategory::Misc,
            GameRule::TntExplosionDropDecay => GameRuleCategory::Drops,
            GameRule::UniversalAnger => GameRuleCategory::Mobs,
            GameRule::WaterSourceConversion => GameRuleCategory::Updates,
        }
    }

    /// Get the translation key for this gamerule (used in the settings form).
    ///
    /// Matches Java's `GameRule.translate()` static helper: `"gamerule." + key.namespace()
    /// + "." + key.value().replace('/', '.')`, e.g. `"gamerule.minecraft.advance_time"`.
    ///
    /// Note this is a *different* (newer) key format than the hardcoded, vanilla-lang-file
    /// keys this port previously used here (e.g. `"gamerule.doDaylightCycle"`) - matching
    /// Java's actual new source exactly, as required. Since the settings-menu flow that
    /// would consume this is deferred (see module docs), no live locale lookup currently
    /// depends on this format either way.
    pub fn translation(&self) -> String {
        format!("gamerule.minecraft.{}", self.java_id())
    }

    /// Get the type of this gamerule
    pub fn rule_type(&self) -> GameRuleType {
        match self {
            GameRule::FireSpreadRadiusAroundPlayer
            | GameRule::MaxBlockModifications
            | GameRule::MaxCommandForks
            | GameRule::MaxCommandSequenceLength
            | GameRule::MaxEntityCramming
            | GameRule::MaxMinecartSpeed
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
            // Java's literal `GameRule.Int` `defaultValue` argument for this rule is `1` -
            // ported exactly as written; see the module-level doc comment on the likely
            // upstream default/min argument swap (this literal default does not even
            // satisfy this same rule's own literal `min` bound of `8`, i.e. `validate_int(1)`
            // is `false`).
            GameRule::MaxMinecartSpeed => 1,
            GameRule::MaxSnowAccumulationHeight => 1,
            GameRule::PlayersNetherPortalCreativeDelay => 0,
            GameRule::PlayersNetherPortalDefaultDelay => 80,
            GameRule::PlayersSleepingPercentage => 100,
            GameRule::RandomTickSpeed => 3,
            GameRule::RespawnRadius => 10,
            _ => 0,
        }
    }

    /// Minimum valid value for an integer gamerule, matching Java's literal `GameRule.Int.min`
    /// field. Returns `None` for boolean gamerules (Java's `Bool.validate()` only checks
    /// non-null, which is unreachable for Rust's `bool`).
    ///
    /// See the module-level doc comment: this mirrors Java's *literal* field value, which for
    /// every entry here does not match [`GameRule::default_int`] (that method is this port's
    /// pre-existing, unrelated "true default" and is intentionally left untouched).
    pub fn min_bound(&self) -> Option<i32> {
        match self {
            GameRule::FireSpreadRadiusAroundPlayer => Some(128),
            GameRule::MaxBlockModifications => Some(32768),
            GameRule::MaxCommandForks => Some(65536),
            GameRule::MaxCommandSequenceLength => Some(65536),
            GameRule::MaxEntityCramming => Some(24),
            GameRule::MaxMinecartSpeed => Some(8),
            GameRule::MaxSnowAccumulationHeight => Some(1),
            GameRule::PlayersNetherPortalCreativeDelay => Some(0),
            GameRule::PlayersNetherPortalDefaultDelay => Some(80),
            GameRule::PlayersSleepingPercentage => Some(100),
            GameRule::RandomTickSpeed => Some(3),
            GameRule::RespawnRadius => Some(10),
            _ => None,
        }
    }

    /// Maximum valid value for an integer gamerule, matching Java's literal `GameRule.Int.max`
    /// field. Returns `None` for boolean gamerules.
    pub fn max_bound(&self) -> Option<i32> {
        match self {
            GameRule::FireSpreadRadiusAroundPlayer => Some(i32::MAX),
            GameRule::MaxBlockModifications => Some(i32::MAX),
            GameRule::MaxCommandForks => Some(i32::MAX),
            GameRule::MaxCommandSequenceLength => Some(i32::MAX),
            GameRule::MaxEntityCramming => Some(i32::MAX),
            GameRule::MaxMinecartSpeed => Some(1000),
            GameRule::MaxSnowAccumulationHeight => Some(8),
            GameRule::PlayersNetherPortalCreativeDelay => Some(i32::MAX),
            GameRule::PlayersNetherPortalDefaultDelay => Some(i32::MAX),
            GameRule::PlayersSleepingPercentage => Some(i32::MAX),
            GameRule::RandomTickSpeed => Some(i32::MAX),
            GameRule::RespawnRadius => Some(i32::MAX),
            _ => None,
        }
    }

    /// Validate an integer value against this rule's bounds.
    ///
    /// Matches Java's `GameRule.Int.validate()`: `value <= max && value >= min`. Only
    /// meaningful for `GameRuleType::Integer` rules; returns `false` for boolean rules
    /// (there is no integer value to validate).
    pub fn validate_int(&self, value: i32) -> bool {
        match (self.min_bound(), self.max_bound()) {
            (Some(min), Some(max)) => value <= max && value >= min,
            _ => false,
        }
    }

    /// Build the settings-menu form component for this gamerule at its current value.
    ///
    /// Matches Java's `GameRule.toComponent(GeyserSession, String)`. Takes `locale`
    /// directly rather than a full `GeyserSession` (Java only used the session to read
    /// `session.locale()`), keeping this pure and independently testable.
    ///
    /// `current_value` is the value as received from the (not-yet-ported) Java server
    /// gamerule-values packet, formatted the same way Java's `String` values are: `"true"`/
    /// `"false"` for booleans (parsed with `Boolean.parseBoolean` semantics - case-insensitive
    /// `"true"`, anything else `false`), or a plain integer string for integer rules.
    pub fn to_component(&self, locale: &str, current_value: &str) -> CustomFormElement {
        let text = self.label(locale);
        match self.rule_type() {
            GameRuleType::Boolean => {
                let value = current_value.eq_ignore_ascii_case("true");
                CustomFormElement::toggle(text, value)
            }
            GameRuleType::Integer => {
                // Matches Java's `InputComponent.of(text, currentValue, currentValue)` -
                // placeholder and default text are both the current value.
                CustomFormElement::input(text, current_value, current_value)
            }
        }
    }

    /// Translated label text for this gamerule, matching Java's private static
    /// `GameRule.translate(session, key)` helper.
    fn label(&self, locale: &str) -> String {
        let json = format!(r#"{{"translate":"{}"}}"#, self.translation());
        crate::translator::text::convert_message(&json, locale)
    }
}

/// The result of building the gamerule settings menu: title, ordered form elements
/// (category label followed by that category's rule components, categories sorted by
/// [`GameRuleCategory::id`], rules within a category sorted by [`GameRule::java_id`]),
/// and the gamerules in the same order as their components, for zipping form response
/// values back to the rule that produced each component.
///
/// Matches the pure data-building part of Java's `GameRuleHandler.onGamerulesReceived`
/// (everything after the packet is received, minus `session.sendForm(builder)` itself).
pub struct GameRuleMenu {
    pub title_key: &'static str,
    pub elements: Vec<CustomFormElement>,
    /// Gamerules in the same order as the non-label elements in `elements`.
    pub ordered_rules: Vec<GameRule>,
}

/// Build the per-category grouped gamerule settings-menu form.
///
/// `values` provides each gamerule's current value (as it would arrive from the
/// deferred `ClientboundGameRuleValuesPacket` - see module docs); only entries present in
/// `values` are included in the menu, matching Java iterating `packet.getValues()`.
///
/// Matches Java's `GameRuleHandler.onGamerulesReceived`'s form-building loop:
/// `builder.title(EDIT_TITLE)`, then for each category (sorted by `GameRuleCategory::id`)
/// a label followed by that category's rules (sorted by `GameRule::key`).
pub fn build_gamerule_menu(locale: &str, values: &[(GameRule, String)]) -> GameRuleMenu {
    let mut by_category: Vec<(GameRuleCategory, Vec<&(GameRule, String)>)> = Vec::new();
    for entry in values {
        let category = entry.0.category();
        if let Some((_, rules)) = by_category.iter_mut().find(|(c, _)| *c == category) {
            rules.push(entry);
        } else {
            by_category.push((category, vec![entry]));
        }
    }
    // Sort categories by their namespaced id, matching
    // `Comparator.comparing(GameRuleCategory::id)`.
    by_category.sort_by_key(|(category, _)| category.id());

    let mut elements = Vec::with_capacity(values.len() + by_category.len());
    let mut ordered_rules = Vec::with_capacity(values.len());

    for (category, mut rules) in by_category {
        // Sort rules within a category by their key, matching
        // `Comparator.comparing(GameRule::key)`.
        rules.sort_by_key(|(rule, _)| rule.key());

        elements.push(CustomFormElement::label(category.label(locale)));
        for (rule, current_value) in rules {
            elements.push(rule.to_component(locale, current_value));
            ordered_rules.push(*rule);
        }
    }

    GameRuleMenu {
        title_key: "editGamerule.title",
        elements,
        ordered_rules,
    }
}

/// Parse, validate, and diff a single gamerule settings-menu response entry.
///
/// Matches Java's `GameRuleHandler.handleUpdate`: parses `new_value` using the rule's
/// type (boolean/integer, mirroring `TypeAdapter.BOOLEAN`/`TypeAdapter.INTEGER` -
/// see the module-level doc comment on why there's no separate `TypeAdapter` port),
/// validates it against the rule's bounds, and - if it parses, validates, and differs
/// from `previous` - returns `Some((key, new_value_string))` ready to send to the Java
/// server (matching `responses.put(gameRule.key(), value.toString())`). Returns `None`
/// if parsing fails, validation fails, or the value is unchanged (all logged-and-skipped
/// in Java; this port leaves logging to the caller).
pub fn handle_update(rule: GameRule, previous: &str, new_value: &FormValue) -> Option<(i32, String)> {
    match rule.rule_type() {
        GameRuleType::Boolean => {
            let value = match new_value {
                FormValue::Bool(b) => *b,
                FormValue::String(s) => s.eq_ignore_ascii_case("true"),
                _ => return None,
            };
            let old_value = previous.eq_ignore_ascii_case("true");
            if old_value == value {
                return None;
            }
            Some((rule.id(), value.to_string()))
        }
        GameRuleType::Integer => {
            let value = match new_value {
                FormValue::String(s) => s.trim().parse::<i32>().ok()?,
                FormValue::Number(n) => *n as i32,
                _ => return None,
            };
            if !rule.validate_int(value) {
                return None;
            }
            let old_value: i32 = previous.trim().parse().ok()?;
            if old_value == value {
                return None;
            }
            Some((rule.id(), value.to_string()))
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
        assert_eq!(GameRule::MaxMinecartSpeed.rule_type(), GameRuleType::Integer);
    }

    #[test]
    fn test_gamerule_java_ids() {
        assert_eq!(GameRule::AdvanceTime.java_id(), "advance_time");
        assert_eq!(GameRule::KeepInventory.java_id(), "keep_inventory");
        assert_eq!(GameRule::MaxMinecartSpeed.java_id(), "max_minecart_speed");
    }

    #[test]
    fn test_gamerule_key_format() {
        assert_eq!(GameRule::AdvanceTime.key(), "minecraft:advance_time");
        assert_eq!(GameRule::MaxMinecartSpeed.key(), "minecraft:max_minecart_speed");
    }

    #[test]
    fn test_from_key_round_trips_every_gamerule() {
        for rule in GameRule::VALUES {
            assert_eq!(GameRule::from_key(&rule.key()), Some(*rule));
        }
    }

    #[test]
    fn test_from_key_unknown_returns_none() {
        assert_eq!(GameRule::from_key("minecraft:not_a_real_gamerule"), None);
        assert_eq!(GameRule::from_key("advance_time"), None); // missing namespace
    }

    #[test]
    fn test_gamerule_translations() {
        assert_eq!(
            GameRule::AdvanceTime.translation(),
            "gamerule.minecraft.advance_time"
        );
        assert_eq!(
            GameRule::KeepInventory.translation(),
            "gamerule.minecraft.keep_inventory"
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
        // 1.21.11 had 58 gamerules (47 boolean + 11 integer); upstream `0ab613f01` adds
        // `max_minecart_speed`, bringing the total to 59 (47 boolean + 12 integer).
        assert_eq!(GameRule::VALUES.len(), 59);
    }

    #[test]
    fn test_max_minecart_speed_registered() {
        let rule = GameRule::MaxMinecartSpeed;
        assert!(GameRule::VALUES.contains(&rule));
        assert_eq!(rule.category(), GameRuleCategory::Misc);
        assert_eq!(rule.rule_type(), GameRuleType::Integer);
        assert_eq!(rule.min_bound(), Some(8));
        assert_eq!(rule.max_bound(), Some(1000));
        // See module docs: Java's own literal default (1) does not satisfy its own
        // literal min bound (8) - ported faithfully, not corrected.
        assert_eq!(rule.default_int(), 1);
        assert!(!rule.validate_int(rule.default_int()));
        assert!(rule.validate_int(8));
        assert!(rule.validate_int(1000));
        assert!(!rule.validate_int(1001));
        assert!(!rule.validate_int(7));
    }

    #[test]
    fn test_categories_cover_every_rule() {
        // Every rule must resolve to one of the 7 declared categories (exercises every
        // match arm without panicking).
        for rule in GameRule::VALUES {
            let category = rule.category();
            assert!(GameRuleCategory::VALUES.contains(&category));
        }
    }

    #[test]
    fn test_category_id_and_translation_key() {
        assert_eq!(GameRuleCategory::Player.id(), "minecraft:player");
        assert_eq!(
            GameRuleCategory::Player.translation_key(),
            "gamerule.category.minecraft.player"
        );
        assert_eq!(GameRuleCategory::Misc.id(), "minecraft:misc");
    }

    #[test]
    fn test_category_label_uses_message_translator() {
        let label = GameRuleCategory::Chat.label("en_US");
        // Bold + yellow formatting codes should be present around the (possibly
        // untranslated, key-echoing) text.
        assert!(label.contains('\u{a7}'));
    }

    #[test]
    fn test_validate_int_bounds() {
        assert!(GameRule::RandomTickSpeed.validate_int(3));
        assert!(GameRule::RandomTickSpeed.validate_int(i32::MAX));
        assert!(!GameRule::RandomTickSpeed.validate_int(2));
        // Boolean rules have no integer bounds.
        assert!(!GameRule::AdvanceTime.validate_int(1));
        assert_eq!(GameRule::AdvanceTime.min_bound(), None);
        assert_eq!(GameRule::AdvanceTime.max_bound(), None);
    }

    #[test]
    fn test_to_component_boolean() {
        let element = GameRule::KeepInventory.to_component("en_US", "true");
        match element {
            CustomFormElement::Toggle { default, .. } => assert!(default),
            _ => panic!("expected a Toggle element for a boolean gamerule"),
        }

        let element = GameRule::KeepInventory.to_component("en_US", "false");
        match element {
            CustomFormElement::Toggle { default, .. } => assert!(!default),
            _ => panic!("expected a Toggle element for a boolean gamerule"),
        }
    }

    #[test]
    fn test_to_component_integer() {
        let element = GameRule::MaxMinecartSpeed.to_component("en_US", "8");
        match element {
            CustomFormElement::Input { placeholder, default, .. } => {
                assert_eq!(placeholder, "8");
                assert_eq!(default, "8");
            }
            _ => panic!("expected an Input element for an integer gamerule"),
        }
    }

    #[test]
    fn test_build_gamerule_menu_groups_and_sorts() {
        let values = vec![
            (GameRule::Pvp, "true".to_string()),
            (GameRule::MobGriefing, "true".to_string()),
            (GameRule::KeepInventory, "false".to_string()),
            (GameRule::MaxMinecartSpeed, "8".to_string()),
        ];
        let menu = build_gamerule_menu("en_US", &values);

        // 3 category labels (Player has Pvp+KeepInventory, Mobs has MobGriefing, Misc has
        // MaxMinecartSpeed) + 4 rule components.
        assert_eq!(menu.elements.len(), 3 + 4);
        assert_eq!(menu.ordered_rules.len(), 4);

        // Categories sorted alphabetically by id: misc, mobs, player.
        assert_eq!(menu.ordered_rules[0], GameRule::MaxMinecartSpeed);
        assert_eq!(menu.ordered_rules[1], GameRule::MobGriefing);
        // Within "player", KeepInventory sorts before Pvp (by key).
        assert_eq!(menu.ordered_rules[2], GameRule::KeepInventory);
        assert_eq!(menu.ordered_rules[3], GameRule::Pvp);
    }

    #[test]
    fn test_handle_update_bool() {
        // Changed and valid -> Some.
        let result = handle_update(GameRule::KeepInventory, "false", &FormValue::Bool(true));
        assert_eq!(
            result,
            Some((18, "true".to_string()))
        );

        // Unchanged -> None.
        let result = handle_update(GameRule::KeepInventory, "true", &FormValue::Bool(true));
        assert_eq!(result, None);
    }

    #[test]
    fn test_handle_update_int() {
        // Changed and valid -> Some.
        let result = handle_update(
            GameRule::MaxMinecartSpeed,
            "8",
            &FormValue::String("100".to_string()),
        );
        assert_eq!(
            result,
            Some((27, "100".to_string()))
        );

        // Invalid (out of bounds) -> None.
        let result = handle_update(
            GameRule::MaxMinecartSpeed,
            "8",
            &FormValue::String("5".to_string()),
        );
        assert_eq!(result, None);

        // Unparseable -> None.
        let result = handle_update(
            GameRule::MaxMinecartSpeed,
            "8",
            &FormValue::String("not a number".to_string()),
        );
        assert_eq!(result, None);
    }
}
