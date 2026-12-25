//! The form of the game rule command, which asks the server for its game rules and changes them
//!
//! Ported from: org/geysermc/geyser/level/gamerule/GameRuleHandler.java
//! Ported from: org/geysermc/geyser/level/gamerule/GameRules.java
//! Ported from: org/geysermc/geyser/level/gamerule/GameRule.java
//! Ported from: org/geysermc/geyser/level/gamerule/GameRuleCategory.java
//! Ported from: org/geysermc/geyser/util/TypeAdapter.java
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaGameRuleValuesTranslator.java

use std::time::Duration;

use geyserite_protocol_java::data::ResourceKey;
use geyserite_protocol_java::packets::serverbound::{
    ClientCommand, ServerboundClientCommandPacket, ServerboundSetGameRulePacket,
};
use geyserite_protocol_java::packets::ClientboundGameRuleValuesPacket;

use crate::session::cache::{FormResponse, FormValue};
use crate::session::{CustomFormElement, GeyserSession};
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;

use GameRuleCategory::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GameRuleCategory {
    Player,
    Mobs,
    Spawning,
    Drops,
    Updates,
    Chat,
    Misc,
}

impl GameRuleCategory {
    /// In the order of the form
    const SORTED: [Self; 7] = [Chat, Drops, Misc, Mobs, Player, Spawning, Updates];

    fn label(self, locale: &str) -> String {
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
enum GameRuleType {
    Bool,
    Int { min: i32, max: i32 },
}

#[derive(Debug, PartialEq, Eq)]
struct GameRule {
    /// Without the minecraft namespace
    name: &'static str,
    category: GameRuleCategory,
    value: GameRuleType,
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

    fn component(&self, value: &str, locale: &str) -> CustomFormElement {
        let label = serde_json::json!({ "translate": format!("gamerule.minecraft.{}", self.name) });
        let label = convert_message(&label.to_string(), locale);
        match self.value {
            GameRuleType::Bool => CustomFormElement::toggle(label, value.eq_ignore_ascii_case("true")),
            GameRuleType::Int { .. } => CustomFormElement::input(label, value, value),
        }
    }

    /// The new value, if the player has changed it to one that is possible
    fn changed(&self, previous: &str, answer: &FormValue) -> Option<String> {
        match (self.value, answer) {
            (GameRuleType::Bool, FormValue::Bool(value)) => {
                (*value != previous.eq_ignore_ascii_case("true")).then(|| value.to_string())
            }
            (GameRuleType::Int { min, max }, FormValue::String(value)) => {
                let value: i32 = value.parse().ok()?;
                let is_changed = previous.parse() != Ok(value);
                (is_changed && (min..=max).contains(&value)).then(|| value.to_string())
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameRuleRequestState {
    #[default]
    NotRequested,
    Waiting,
    Shown,
}

impl GeyserSession {
    /// Asks the server for its game rules. The form is shown when they arrive.
    pub fn request_gamerules(&self) {
        self.set_game_rule_state(GameRuleRequestState::Waiting);
        // Otherwise, the waiting form shows up after the edit form if the server responds too quickly
        self.schedule_in_event_loop(Duration::from_millis(500), |session| {
            if session.game_rule_state() == GameRuleRequestState::Waiting {
                session.show_gamerule_waiting_form();
            }
        });
        self.send_java_packet(&ServerboundClientCommandPacket::new(ClientCommand::RequestGameRuleValues));
    }

    fn show_gamerule_waiting_form(&self) {
        let title =
            MinecraftLocale::get_locale_string("editGamerule.inGame.downloadingGamerules", &self.locale());
        let handler = self.form_handler(|session, response| match response {
            // Can only be closed
            FormResponse::CustomData(_) => session.show_gamerule_waiting_form(),
            _ if session.game_rule_state() != GameRuleRequestState::Shown => {
                session.set_game_rule_state(GameRuleRequestState::NotRequested);
            }
            _ => {}
        });
        self.send_custom_form_with_handler(&title, &[], Some(handler));
    }

    pub fn on_gamerules_received(&self, packet: &ClientboundGameRuleValuesPacket) {
        if self.game_rule_state() != GameRuleRequestState::Waiting {
            return;
        }
        self.set_game_rule_state(GameRuleRequestState::Shown);

        let locale = self.locale();
        let value_of = |rule: &GameRule| {
            let key = format!("minecraft:{}", rule.name);
            packet.values.iter().find(|(it, _)| it.to_string() == key).map(|(_, value)| value.clone())
        };
        let mut elements = Vec::new();
        // The game rule and its value for each element, except for the labels
        let mut shown = Vec::new();
        for category in GameRuleCategory::SORTED {
            let rules = GAME_RULES.iter().filter(|rule| rule.category == category);
            let rules: Vec<_> = rules.filter_map(|rule| Some((rule, value_of(rule)?))).collect();
            if rules.is_empty() {
                continue;
            }
            elements.push(CustomFormElement::label(category.label(&locale)));
            shown.push(None);
            for (rule, value) in rules {
                elements.push(rule.component(&value, &locale));
                shown.push(Some((rule, value)));
            }
        }

        let handler = self.form_handler(move |session, response| {
            session.set_game_rule_state(GameRuleRequestState::NotRequested);
            let FormResponse::CustomData(answers) = response else { return };
            let changed: Vec<_> = shown
                .iter()
                .zip(&answers)
                .filter_map(|(shown, answer)| {
                    let (rule, previous) = shown.as_ref()?;
                    let key = ResourceKey::parse(&format!("minecraft:{}", rule.name));
                    Some((key, rule.changed(previous, answer)?))
                })
                .collect();
            if session.op_permission_level() >= 2 && !changed.is_empty() {
                session.send_java_packet(&ServerboundSetGameRulePacket::new(changed.into_iter().collect()));
            }
        });
        let title = convert_message(r#"{"translate":"editGamerule.title"}"#, &locale);
        self.send_custom_form_with_handler(&title, &elements, Some(handler));
    }
}

#[cfg(test)]
#[path = "game_rule_tests.rs"]
mod tests;
