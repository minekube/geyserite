//! What the settings change

use std::sync::Arc;

use bedrock_protocol_rs::packet::{GameRuleData, GameRulesChangedPacket, ServerSettingsRequestPacket};
use serde_json::Value;

use super::*;
use crate::translator::protocol::bedrock::BedrockServerSettingsRequestTranslator;
use crate::translator::PacketTranslator;

async fn session() -> Arc<GeyserSession> {
    let session = Arc::new(GeyserSession::for_test().await);
    session.set_self_ref(&session);
    session.set_logged_in(true);
    session.set_reduced_debug_info(false);
    session.sent_packets.lock().clear();
    session
}

fn coordinates(session: &GeyserSession) -> Vec<bool> {
    let packets = session.take_sent::<GameRulesChangedPacket>();
    let shown = [GameRuleData::bool_rule("showcoordinates", true)];
    packets.iter().map(|packet| packet.game_rules == shown).collect()
}

#[tokio::test]
async fn the_player_changes_the_settings() {
    let session = session().await;
    let (id, form) = register_form(&session);
    let form: Value = serde_json::from_str(&form).unwrap();
    assert_eq!(form["icon"], serde_json::json!({ "type": "path", "data": ICON }));
    let types: Vec<_> = form["content"].as_array().unwrap().iter().map(|it| it["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["label", "toggle", "dropdown", "toggle"]);

    session.form_cache().handle_response(id, Some("[null,false,2,false]"));
    assert_eq!(coordinates(&session), [false]);
    let preferences = session.preferences_cache().read();
    assert_eq!(preferences.cooldown_preference, CooldownType::Disabled);
    assert!(!preferences.show_custom_skulls());
    // The player can turn it on again, because the config allows it
    assert!(preferences.has_cooldown());
}

#[tokio::test]
async fn coordinates_are_hidden_from_players_with_reduced_debug_info() {
    let session = session().await;
    let (id, _) = register_form(&session);
    session.set_reduced_debug_info(true);
    assert_eq!(coordinates(&session), [false]);

    let (_, form) = register_form(&session);
    let form: Value = serde_json::from_str(&form).unwrap();
    assert_eq!(form["content"].as_array().unwrap().len(), 3);

    // Answering the old form doesn't show them either
    session.form_cache().handle_response(id, Some("[null,true,1,true]"));
    assert!(coordinates(&session).is_empty());
    session.set_reduced_debug_info(false);
    assert_eq!(coordinates(&session), [true]);
}

#[tokio::test]
async fn the_settings_screen_shows_that_the_world_is_peaceful() {
    let session = session().await;
    session.world_cache().set_difficulty(Difficulty::Peaceful);
    BedrockServerSettingsRequestTranslator.translate(&session, ServerSettingsRequestPacket::default());
    let difficulty = || session.take_sent::<SetDifficultyPacket>().into_iter().map(|it| it.difficulty).collect::<Vec<_>>();
    assert_eq!(difficulty(), [Difficulty::Peaceful.to_id()]);

    session.close_forms();
    assert_eq!(difficulty(), [Difficulty::Easy.to_id()]);
}
