//! Java system chat translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSystemChatTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSystemChatTranslator.java

use bedrock_protocol_rs::packet::{LevelEventGenericPacket, TextPacket, TextType};
use bedrock_protocol_rs::types::LevelEvent;
use geyserite_protocol_java::data::component_from_json;
use geyserite_protocol_java::packets::clientbound::ClientboundSystemChatPacket;
use serde_json::Value;

use crate::session::GeyserSession;
use crate::text::{chat_color, GeyserLocale};
use crate::translator::text::convert_message;
use crate::translator::PacketTranslator;

/// Shows messages of the server, in the chat or above the hotbar
pub struct JavaSystemChatTranslator;

impl PacketTranslator<ClientboundSystemChatPacket> for JavaSystemChatTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSystemChatPacket) {
        let locale = session.locale();
        let component: Value = component_from_json(&packet.content).unwrap_or_default();
        let translation = if component.get("text").is_none() { component.get("translate") } else { None };
        match translation.and_then(Value::as_str) {
            Some("chat.disabled.missingProfileKey") => {
                // The system property `Geyser.PrintSecureChatInformation` in Java
                if !crate::config::is_on("GEYSER_PRINT_SECURE_CHAT_INFORMATION", true) {
                    return;
                }
                // We likely got this message as a response to a player trying to chat
                let info = |key, args: &[&str]| GeyserLocale::get_player_locale_string(key, &locale, args);
                session.send_message(&info("geyser.chat.secure_info_1", &[]));
                session.send_message(&info("geyser.chat.secure_info_2", &["https://geysermc.link/secure-chat"]));
            }
            Some("sleep.players_sleeping") => {
                // It allows Bedrock players to easily understand this information without it being
                // covered up or saying the night is being slept through.
                if let Some([sleeping, needed]) = component["with"].as_array().map(Vec::as_slice) {
                    if let (Some(sleeping), Some(needed)) = (to_int(sleeping), to_int(needed)) {
                        send_sleeping_players(session, sleeping, needed);
                    }
                }
            }
            Some("sleep.skipping_night") => send_sleeping_players(session, 1, 1),
            _ => {}
        }

        let message = convert_message(&packet.content, &locale);
        log_system_chat_send(packet.overlay, message.len());
        let (text_type, message) = if packet.overlay {
            (TextType::JukeboxPopup, format!("{}{message}", chat_color::WHITE))
        } else {
            (TextType::System, message)
        };
        session.queue_post_start_game_packet(&TextPacket {
            text_type,
            message,
            xuid: session.xuid().unwrap_or_default(),
            ..Default::default()
        });
    }
}

fn send_sleeping_players(session: &GeyserSession, sleeping: i32, needed: i32) {
    let event = LevelEvent::SleepingPlayers.id();
    let players = [
        ("ableToSleep", needed),
        ("overworldPlayerCount", needed),
        ("sleepingPlayerCount", sleeping),
    ];
    let tag = players.map(|(name, count)| (name.to_string(), nbtx::Value::Int(count)));
    session.send_packet(&LevelEventGenericPacket::new(event).with_tag(tag.into()));
}

/// The number of an argument, which can also be a text
fn to_int(argument: &Value) -> Option<i32> {
    match argument.get("text").unwrap_or(argument) {
        Value::Number(number) => number.as_f64().map(|number| number as i32),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

/// System-chat content can still contain player identity; retain only safe metadata.
pub(crate) fn log_system_chat_send(overlay: bool, message_len: usize) {
    tracing::debug!(
        "Sending system chat to Bedrock (overlay={overlay}, message_len={message_len}, content=redacted)"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn translate(content: &str, overlay: bool) -> GeyserSession {
        let session = GeyserSession::for_test().await;
        session.set_sent_spawn_packet(true);
        let content = content.to_string();
        JavaSystemChatTranslator.translate(&session, ClientboundSystemChatPacket { content, overlay });
        session
    }

    #[tokio::test]
    async fn messages_are_in_the_chat_or_above_the_hotbar() {
        let session = translate(r#"{"text":"Hi","color":"red"}"#, false).await;
        let sent = session.take_sent::<TextPacket>();
        assert_eq!((sent[0].text_type, sent[0].message.as_str()), (TextType::System, "§r§cHi"));

        let session = translate(r#""Hi""#, true).await;
        let sent = session.take_sent::<TextPacket>();
        assert_eq!((sent[0].text_type, sent[0].message.as_str()), (TextType::JukeboxPopup, "§f§rHi"));
    }

    #[tokio::test]
    async fn sleeping_players_are_shown() {
        let tag = |sleeping, needed| {
            let session = async move {
                let with = format!(r#"{{"translate":"sleep.players_sleeping","with":[{sleeping},{needed}]}}"#);
                translate(&with, true).await.take_sent::<LevelEventGenericPacket>()
            };
            session
        };
        let sent = tag("1", r#"{"text":"3"}"#).await;
        assert_eq!(sent[0].event_type, 9801);
        assert_eq!(sent[0].tag["sleepingPlayerCount"], nbtx::Value::Int(1));
        assert_eq!(sent[0].tag["ableToSleep"], nbtx::Value::Int(3));
        assert_eq!(sent[0].tag["overworldPlayerCount"], nbtx::Value::Int(3));
        assert!(tag("1", r#""many""#).await.is_empty());

        let sent = translate(r#"{"translate":"sleep.skipping_night"}"#, true).await.take_sent::<LevelEventGenericPacket>();
        assert_eq!(sent[0].tag["ableToSleep"], nbtx::Value::Int(1));
    }

    #[tokio::test]
    async fn missing_chat_keys_are_explained() {
        let session = translate(r#"{"translate":"chat.disabled.missingProfileKey"}"#, false).await;
        let sent = session.take_sent::<TextPacket>();
        assert_eq!(sent.len(), 3);
        assert!(sent[1].message.contains("https://geysermc.link/secure-chat"), "{}", sent[1].message);
    }

    #[tokio::test]
    async fn messages_wait_for_the_start_of_the_game() {
        let session = GeyserSession::for_test().await;
        let content = r#""Hi""#.to_string();
        JavaSystemChatTranslator.translate(&session, ClientboundSystemChatPacket { content, overlay: false });
        assert!(session.take_sent::<TextPacket>().is_empty());
    }
}
