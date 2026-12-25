//! Which game rules are shown and which changes reach the server

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::ModalFormRequestPacket;
use geyserite_protocol_java::registry::MinecraftPacket;
use serde_json::Value;

use super::*;

/// An operator who asked for the game rules and got them
async fn session_with_form() -> (Arc<GeyserSession>, u32, Value) {
    let session = Arc::new(GeyserSession::for_test().await);
    session.set_self_ref(&session);
    session.set_upstream_initialized(true);
    session.set_op_permission_level(4);
    session.request_gamerules();
    session.on_gamerules_received(&values());
    let form = session.take_sent::<ModalFormRequestPacket>().pop().expect("a form is open");
    session.sent_java_packets.lock().clear();
    let json = serde_json::from_str(&form.form_data).unwrap();
    (session, form.form_id, json)
}

fn values() -> ClientboundGameRuleValuesPacket {
    let values = [
        ("minecraft:tnt_explodes", "true"),
        ("minecraft:max_minecart_speed", "8"),
        ("minecraft:advance_time", "true"),
        ("minecraft:random_tick_speed", "3"),
        ("other:rule", "true"),
    ];
    let values = values.map(|(key, value)| (ResourceKey::parse(key), value.to_string()));
    ClientboundGameRuleValuesPacket { values: HashMap::from(values) }
}

/// The changes that were sent to the server
fn changes(session: &GeyserSession) -> Vec<Vec<(String, String)>> {
    std::mem::take(&mut *session.sent_java_packets.lock())
        .into_iter()
        .map(|(_, mut data)| {
            let packet = ServerboundSetGameRulePacket::deserialize(&mut data).unwrap();
            let mut entries: Vec<_> =
                packet.entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect();
            entries.sort();
            entries
        })
        .collect()
}

#[tokio::test]
async fn rules_are_sorted_by_category_and_name() {
    let (_, _, form) = session_with_form().await;
    let types: Vec<_> = form["content"].as_array().unwrap().iter().map(|it| it["type"].as_str().unwrap()).collect();
    // Misc and then updates
    assert_eq!(types, ["label", "input", "toggle", "label", "toggle", "input"]);
    assert_eq!(form["content"][1]["default"], "8");
    assert_eq!(form["content"][2]["default"], true);
}

#[tokio::test]
async fn only_changes_that_are_possible_are_sent() {
    let (session, id, _) = session_with_form().await;
    session.form_cache().handle_response(id, Some(r#"[null,"1001",false,null,true,"20"]"#));
    let expected = [("minecraft:random_tick_speed", "20"), ("minecraft:tnt_explodes", "false")];
    assert_eq!(changes(&session), [expected.map(|(key, value)| (key.to_string(), value.to_string())).to_vec()]);
    assert_eq!(session.game_rule_state(), GameRuleRequestState::NotRequested);
}

#[tokio::test]
async fn nothing_is_sent_without_changes() {
    let (session, id, _) = session_with_form().await;
    session.form_cache().handle_response(id, Some(r#"[null,"8",true,null,true," 20"]"#));
    assert!(changes(&session).is_empty());
}

#[tokio::test]
async fn the_form_closes_when_the_player_is_no_operator_anymore() {
    let (session, id, _) = session_with_form().await;
    session.set_op_permission_level(0);
    assert_eq!(session.game_rule_state(), GameRuleRequestState::NotRequested);
    assert!(!session.form_cache().handle_response(id, None));
}

#[tokio::test]
async fn values_nobody_asked_for_are_ignored() {
    let session = GeyserSession::for_test().await;
    session.set_upstream_initialized(true);
    session.on_gamerules_received(&values());
    assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());
}
