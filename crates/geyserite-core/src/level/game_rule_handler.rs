//! Shows a form with the game rules of the Java server to operators, and sends back what they change
//!
//! Ported from: org/geysermc/geyser/level/gamerule/GameRuleHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/gamerule/GameRuleHandler.java

use std::time::Duration;

use geyserite_protocol_java::packets::serverbound::{
    ClientCommand, ServerboundClientCommandPacket, ServerboundSetGameRulePacket,
};
use geyserite_protocol_java::packets::ClientboundGameRuleValuesPacket;
use parking_lot::Mutex;

use crate::level::game_rule::{GameRule, GameRuleType};
use crate::registry::java::JavaRegistries;
use crate::session::form::{Form, FormValues};
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    NotRequested,
    Waiting,
    Shown,
}

#[derive(Default)]
pub struct GameRuleHandler {
    state: Mutex<State>,
}

impl GameRuleHandler {
    fn state(&self) -> State {
        *self.state.lock()
    }

    fn set_state(&self, state: State) {
        *self.state.lock() = state;
    }

    /// Whether the player sees the game rules or waits for them
    pub fn is_open(&self) -> bool {
        self.state() != State::NotRequested
    }

    pub fn request_gamerules(&self, session: &GeyserSession) {
        self.set_state(State::Waiting);
        // If the server answers right away, the form to wait would show up after the one with the
        // rules
        session.schedule_in_event_loop(Duration::from_millis(500), |session| {
            if session.game_rule_handler().state() == State::Waiting {
                show_waiting_form(&session);
            }
        });
        session.send_java_packet(&ServerboundClientCommandPacket::new(ClientCommand::RequestGameRuleValues));
    }

    pub fn on_gamerules_received(&self, session: &GeyserSession, packet: &ClientboundGameRuleValuesPacket) {
        if self.state() != State::Waiting {
            return;
        }
        self.set_state(State::Shown);

        let registries = session.java_registries();
        let game_rules = registries.registry(JavaRegistries::GAME_RULE);
        let mut rules: Vec<(i32, &'static GameRule, String)> = packet
            .values
            .iter()
            .filter_map(|(key, value)| {
                let id = game_rules.id(&key.to_string());
                let Some((id, rule)) = id.and_then(|id| Some((id, *game_rules.get(id)?))) else {
                    tracing::debug!("Unknown gamerule: {key}");
                    return None;
                };
                Some((id, rule, value.clone()))
            })
            .collect();
        rules.sort_by_key(|(_, rule, _)| (rule.category, rule.name));

        let locale = session.locale();
        let mut form = Form::custom(&convert_message(r#"{"translate":"editGamerule.title"}"#, &locale));
        let mut category = None;
        for (_, rule, value) in &rules {
            if category.replace(rule.category) != Some(rule.category) {
                form = form.label(&rule.category.label(&locale));
            }
            let label = rule.label(&locale);
            form = match rule.value {
                GameRuleType::Bool { .. } => form.toggle(&label, value.eq_ignore_ascii_case("true")),
                GameRuleType::Int { .. } => form.input(&label, value, value),
            };
        }
        session.send_form(form.on_values(move |session, values| {
            if let Some(mut values) = values {
                let changes = rules.iter().map(|(id, rule, previous)| Some((*id, change(rule, previous, &mut values)?)));
                let changes: Vec<(i32, String)> = changes.flatten().collect();
                if session.op_permission_level() >= 2 && !changes.is_empty() {
                    session.send_java_packet(&ServerboundSetGameRulePacket::new(changes.into_iter().collect()));
                }
            }
            session.game_rule_handler().set_state(State::NotRequested);
        }));
    }
}

fn show_waiting_form(session: &GeyserSession) {
    let form = Form::custom("editGamerule.inGame.downloadingGamerules")
        .translated(MinecraftLocale::get_locale_string, &session.locale());
    session.send_form(form.on_values(|session, submitted| {
        if submitted.is_some() {
            // Only closing the form ends the waiting
            show_waiting_form(session);
        } else if session.game_rule_handler().state() != State::Shown {
            session.game_rule_handler().set_state(State::NotRequested);
        }
    }));
}

/// The new value of a rule, if the player changed it to one that is allowed
///
/// Ported from: `GameRuleHandler.handleUpdate`
fn change(rule: &GameRule, previous: &str, values: &mut FormValues) -> Option<String> {
    let (changed, value) = match rule.value {
        GameRuleType::Bool { .. } => {
            let value = values.next_toggle();
            (previous.eq_ignore_ascii_case("true") != value, value.to_string())
        }
        GameRuleType::Int { min, max, .. } => {
            let value: i32 = values.next_text().parse().ok()?;
            ((min..=max).contains(&value) && previous.parse() != Ok(value), value.to_string())
        }
    };
    changed.then_some(value)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{ClientboundCloseFormPacket, ModalFormRequestPacket, ModalFormResponsePacket};
    use geyserite_protocol_java::data::ResourceKey;
    use geyserite_protocol_java::MinecraftPacket;

    use super::*;

    async fn operator() -> Arc<GeyserSession> {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(true);
        session.set_op_permission_level(2);
        session
    }

    fn answer(session: &GeyserSession, form_data: &str) {
        let form = session.take_sent::<ModalFormRequestPacket>().pop().expect("a form");
        let packet = ModalFormResponsePacket {
            form_id: form.form_id,
            form_data: Some(form_data.to_string()),
            cancel_reason: None,
        };
        session.form_cache().handle_response(session, &packet);
    }

    fn receive(session: &GeyserSession) {
        let rules = [
            ("minecraft:pvp", "true"),
            ("minecraft:mob_griefing", "true"),
            ("minecraft:keep_inventory", "false"),
            ("minecraft:max_minecart_speed", "8"),
            ("minecraft:random_tick_speed", "3"),
            ("other:rule", "1"),
        ];
        let values = rules.map(|(key, value)| (ResourceKey::parse(key), value.to_string())).into_iter().collect();
        let handler = session.game_rule_handler();
        handler.on_gamerules_received(session, &ClientboundGameRuleValuesPacket { values });
    }

    #[tokio::test]
    async fn only_valid_changes_are_sent() {
        let session = operator().await;
        session.game_rule_handler().request_gamerules(&session);
        session.sent_java_packets.lock().clear();
        receive(&session);
        let form = session.take_sent::<ModalFormRequestPacket>().pop().unwrap();
        let json: serde_json::Value = serde_json::from_str(&form.form_data).unwrap();
        // By category: misc, mobs, player and updates
        let kinds: Vec<_> = json["content"].as_array().unwrap().iter().map(|field| &field["type"]).collect();
        assert_eq!(
            kinds,
            ["label", "input", "label", "toggle", "label", "toggle", "toggle", "label", "input"]
        );

        // The speed of a minecart can be 1 to 1000
        session.form_cache().handle_response(
            &session,
            &ModalFormResponsePacket {
                form_id: form.form_id,
                form_data: Some(r#"[null,"1001",null,true,null,true,true,null,"40"]"#.to_string()),
                cancel_reason: None,
            },
        );
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        assert_eq!(sent.len(), 1);
        let mut changes: Vec<_> = ServerboundSetGameRulePacket::deserialize(&mut sent[0].1.clone())
            .unwrap()
            .entries
            .into_iter()
            .collect();
        changes.sort();
        // Keep inventory and the random tick speed
        assert_eq!(changes, [(18, "true".to_string()), (40, "40".to_string())]);
        assert!(!session.game_rule_handler().is_open());
    }

    #[tokio::test]
    async fn a_slow_server_makes_the_player_wait() {
        let session = operator().await;
        session.game_rule_handler().request_gamerules(&session);
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());
        while !session.form_cache().has_form_open() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        // Sending the form shows it again, closing it doesn't
        answer(&session, "[]");
        assert!(session.game_rule_handler().is_open());
        answer(&session, "null");
        assert!(!session.game_rule_handler().is_open());
        receive(&session);
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());
    }

    #[tokio::test]
    async fn the_form_closes_when_the_player_is_no_operator_anymore() {
        let session = operator().await;
        session.game_rule_handler().request_gamerules(&session);
        receive(&session);
        session.set_op_permission_level(0);
        assert_eq!(session.take_sent::<ClientboundCloseFormPacket>().len(), 1);
        assert!(!session.game_rule_handler().is_open());
    }
}
