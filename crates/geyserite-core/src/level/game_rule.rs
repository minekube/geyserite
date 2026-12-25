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
    Bool { default: bool },
    Int { min: i32, max: i32, default: i32 },
}

#[derive(Debug, PartialEq, Eq)]
pub struct GameRule {
    /// Without the minecraft namespace
    pub name: &'static str,
    pub category: GameRuleCategory,
    pub value: GameRuleType,
}

/// In the order of their ids, which isn't the one of the names
static GAME_RULES: [GameRule; 59] = [
    GameRule::bool("advance_time", Updates, true),
    GameRule::bool("advance_weather", Updates, true),
    GameRule::bool("allow_entering_nether_using_portals", Misc, true),
    GameRule::bool("block_drops", Drops, true),
    GameRule::bool("block_explosion_drop_decay", Drops, true),
    GameRule::bool("command_blocks_work", Misc, true),
    GameRule::bool("command_block_output", Chat, true),
    GameRule::bool("drowning_damage", Player, true),
    GameRule::bool("elytra_movement_check", Player, true),
    GameRule::bool("ender_pearls_vanish_on_death", Player, true),
    GameRule::bool("entity_drops", Drops, true),
    GameRule::bool("fall_damage", Player, true),
    GameRule::bool("fire_damage", Player, true),
    GameRule::int("fire_spread_radius_around_player", Updates, -1, i32::MAX, 128),
    GameRule::bool("forgive_dead_players", Mobs, true),
    GameRule::bool("freeze_damage", Player, true),
    GameRule::bool("global_sound_events", Misc, true),
    GameRule::bool("immediate_respawn", Player, false),
    GameRule::bool("keep_inventory", Player, false),
    GameRule::bool("lava_source_conversion", Updates, false),
    GameRule::bool("limited_crafting", Player, false),
    GameRule::bool("locator_bar", Player, true),
    GameRule::bool("log_admin_commands", Chat, true),
    GameRule::int("max_block_modifications", Misc, 1, i32::MAX, 32768),
    GameRule::int("max_command_forks", Misc, 0, i32::MAX, 65536),
    GameRule::int("max_command_sequence_length", Misc, 0, i32::MAX, 65536),
    GameRule::int("max_entity_cramming", Mobs, 0, i32::MAX, 24),
    GameRule::int("max_minecart_speed", Misc, 1, 1000, 8),
    GameRule::int("max_snow_accumulation_height", Updates, 0, 8, 1),
    GameRule::bool("mob_drops", Drops, true),
    GameRule::bool("mob_explosion_drop_decay", Drops, true),
    GameRule::bool("mob_griefing", Mobs, true),
    GameRule::bool("natural_health_regeneration", Player, true),
    GameRule::bool("player_movement_check", Player, true),
    GameRule::int("players_nether_portal_creative_delay", Player, 0, i32::MAX, 0),
    GameRule::int("players_nether_portal_default_delay", Player, 0, i32::MAX, 80),
    GameRule::int("players_sleeping_percentage", Player, 0, i32::MAX, 100),
    GameRule::bool("projectiles_can_break_blocks", Drops, true),
    GameRule::bool("pvp", Player, true),
    GameRule::bool("raids", Mobs, true),
    GameRule::int("random_tick_speed", Updates, 0, i32::MAX, 3),
    GameRule::bool("reduced_debug_info", Misc, false),
    GameRule::int("respawn_radius", Player, 0, i32::MAX, 10),
    GameRule::bool("send_command_feedback", Chat, true),
    GameRule::bool("show_advancement_messages", Chat, true),
    GameRule::bool("show_death_messages", Chat, true),
    GameRule::bool("spawner_blocks_work", Misc, true),
    GameRule::bool("spawn_mobs", Spawning, true),
    GameRule::bool("spawn_monsters", Spawning, true),
    GameRule::bool("spawn_patrols", Spawning, true),
    GameRule::bool("spawn_phantoms", Spawning, true),
    GameRule::bool("spawn_wandering_traders", Spawning, true),
    GameRule::bool("spawn_wardens", Spawning, true),
    GameRule::bool("spectators_generate_chunks", Player, true),
    GameRule::bool("spread_vines", Updates, true),
    GameRule::bool("tnt_explodes", Misc, true),
    GameRule::bool("tnt_explosion_drop_decay", Drops, false),
    GameRule::bool("universal_anger", Mobs, false),
    GameRule::bool("water_source_conversion", Updates, true),
];

impl GameRule {
    const fn bool(name: &'static str, category: GameRuleCategory, default: bool) -> Self {
        Self { name, category, value: GameRuleType::Bool { default } }
    }

    const fn int(name: &'static str, category: GameRuleCategory, min: i32, max: i32, default: i32) -> Self {
        Self { name, category, value: GameRuleType::Int { min, max, default } }
    }

    /// `None` for one that Geyser doesn't know
    pub fn from_key(key: &str) -> Option<&'static Self> {
        let name = key.strip_prefix("minecraft:")?;
        GAME_RULES.iter().find(|rule| rule.name == name)
    }

    /// The position in the registry of the game rules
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

#[cfg(test)]
mod tests {
    use super::*;

    fn int(name: &str) -> (i32, i32, i32) {
        match GameRule::from_key(&format!("minecraft:{name}")).unwrap().value {
            GameRuleType::Int { min, max, default } => (min, max, default),
            GameRuleType::Bool { .. } => panic!("{name} is no number"),
        }
    }

    #[test]
    fn numbers_allow_their_own_default() {
        for rule in &GAME_RULES {
            if let GameRuleType::Int { min, max, default } = rule.value {
                assert!((min..=max).contains(&default), "{}", rule.name);
            }
        }
    }

    #[test]
    fn the_values_are_in_the_right_fields() {
        assert_eq!(int("random_tick_speed"), (0, i32::MAX, 3));
        assert_eq!(int("players_sleeping_percentage"), (0, i32::MAX, 100));
        assert_eq!(int("max_minecart_speed"), (1, 1000, 8));
        assert_eq!(int("fire_spread_radius_around_player"), (-1, i32::MAX, 128));
    }

    /// Minecraft has these two before the ones a sorted list would start with
    #[test]
    fn the_ids_are_those_of_minecraft() {
        let id = |name| GAME_RULES.iter().position(|rule| rule.name == name).unwrap();
        assert_eq!((id("command_blocks_work"), id("command_block_output")), (5, 6));
        assert_eq!((id("spawner_blocks_work"), id("spawn_mobs"), id("spawn_wardens")), (46, 47, 52));
        assert_eq!(id("water_source_conversion"), 58);
    }
}
