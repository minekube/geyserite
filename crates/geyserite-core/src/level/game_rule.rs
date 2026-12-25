//! The game rules of Java, with what is needed to change them in a form
//!
//! Ported from: org/geysermc/geyser/level/gamerule/GameRule.java
//! Ported from: org/geysermc/geyser/level/gamerule/GameRuleCategory.java
//! Ported from: org/geysermc/geyser/level/gamerule/GameRules.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/gamerule

use crate::translator::text::convert_message;

use GameRuleCategory::*;

/// In the order of the form
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GameRuleCategory {
    Chat,
    Drops,
    Misc,
    Mobs,
    Player,
    Spawning,
    Updates,
}

impl GameRuleCategory {
    pub fn label(self, locale: &str) -> String {
        let id = format!("{self:?}").to_lowercase();
        let label = serde_json::json!({
            "translate": format!("gamerule.category.minecraft.{id}"),
            "color": "yellow",
            "bold": true,
        });
        convert_message(&label.to_string(), locale)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleType {
    Bool,
    Int { min: i32, max: i32 },
}

#[derive(Debug, PartialEq, Eq)]
pub struct GameRule {
    /// Without the minecraft namespace
    pub name: &'static str,
    pub category: GameRuleCategory,
    pub value: GameRuleType,
}

/// Sorted by name. The lowest value of some numbers is their default in Minecraft, as in Geyser.
const GAME_RULES: [GameRule; 59] = [
    GameRule::bool("advance_time", Updates),
    GameRule::bool("advance_weather", Updates),
    GameRule::bool("allow_entering_nether_using_portals", Misc),
    GameRule::bool("block_drops", Drops),
    GameRule::bool("block_explosion_drop_decay", Drops),
    GameRule::bool("command_block_output", Chat),
    GameRule::bool("command_blocks_work", Misc),
    GameRule::bool("drowning_damage", Player),
    GameRule::bool("elytra_movement_check", Player),
    GameRule::bool("ender_pearls_vanish_on_death", Player),
    GameRule::bool("entity_drops", Drops),
    GameRule::bool("fall_damage", Player),
    GameRule::bool("fire_damage", Player),
    GameRule::int("fire_spread_radius_around_player", Updates, 128, i32::MAX),
    GameRule::bool("forgive_dead_players", Mobs),
    GameRule::bool("freeze_damage", Player),
    GameRule::bool("global_sound_events", Misc),
    GameRule::bool("immediate_respawn", Player),
    GameRule::bool("keep_inventory", Player),
    GameRule::bool("lava_source_conversion", Updates),
    GameRule::bool("limited_crafting", Player),
    GameRule::bool("locator_bar", Player),
    GameRule::bool("log_admin_commands", Chat),
    GameRule::int("max_block_modifications", Misc, 32768, i32::MAX),
    GameRule::int("max_command_forks", Misc, 65536, i32::MAX),
    GameRule::int("max_command_sequence_length", Misc, 65536, i32::MAX),
    GameRule::int("max_entity_cramming", Mobs, 24, i32::MAX),
    GameRule::int("max_minecart_speed", Misc, 8, 1000),
    GameRule::int("max_snow_accumulation_height", Updates, 1, 8),
    GameRule::bool("mob_drops", Drops),
    GameRule::bool("mob_explosion_drop_decay", Drops),
    GameRule::bool("mob_griefing", Mobs),
    GameRule::bool("natural_health_regeneration", Player),
    GameRule::bool("player_movement_check", Player),
    GameRule::int("players_nether_portal_creative_delay", Player, 0, i32::MAX),
    GameRule::int("players_nether_portal_default_delay", Player, 80, i32::MAX),
    GameRule::int("players_sleeping_percentage", Player, 100, i32::MAX),
    GameRule::bool("projectiles_can_break_blocks", Drops),
    GameRule::bool("pvp", Player),
    GameRule::bool("raids", Mobs),
    GameRule::int("random_tick_speed", Updates, 3, i32::MAX),
    GameRule::bool("reduced_debug_info", Misc),
    GameRule::int("respawn_radius", Player, 10, i32::MAX),
    GameRule::bool("send_command_feedback", Chat),
    GameRule::bool("show_advancement_messages", Chat),
    GameRule::bool("show_death_messages", Chat),
    GameRule::bool("spawn_mobs", Spawning),
    GameRule::bool("spawn_monsters", Spawning),
    GameRule::bool("spawn_patrols", Spawning),
    GameRule::bool("spawn_phantoms", Spawning),
    GameRule::bool("spawn_wandering_traders", Spawning),
    GameRule::bool("spawn_wardens", Spawning),
    GameRule::bool("spawner_blocks_work", Misc),
    GameRule::bool("spectators_generate_chunks", Player),
    GameRule::bool("spread_vines", Updates),
    GameRule::bool("tnt_explodes", Misc),
    GameRule::bool("tnt_explosion_drop_decay", Drops),
    GameRule::bool("universal_anger", Mobs),
    GameRule::bool("water_source_conversion", Updates),
];

impl GameRule {
    const fn bool(name: &'static str, category: GameRuleCategory) -> Self {
        Self { name, category, value: GameRuleType::Bool }
    }

    const fn int(name: &'static str, category: GameRuleCategory, min: i32, max: i32) -> Self {
        Self { name, category, value: GameRuleType::Int { min, max } }
    }

    /// `None` for one that Geyser doesn't know
    pub fn from_key(key: &str) -> Option<&'static Self> {
        let name = key.strip_prefix("minecraft:")?;
        GAME_RULES.iter().find(|rule| rule.name == name)
    }

    /// The position in the registry of the game rules, which is sorted by name too
    pub fn id(&self) -> i32 {
        GAME_RULES.iter().position(|rule| rule.name == self.name).expect("a known rule") as i32
    }

    pub fn key(&self) -> String {
        format!("minecraft:{}", self.name)
    }

    pub fn label(&self, locale: &str) -> String {
        let label = serde_json::json!({ "translate": format!("gamerule.minecraft.{}", self.name) });
        convert_message(&label.to_string(), locale)
    }
}
