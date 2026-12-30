//! Shows the emotes of a player to the other Bedrock players
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockEmoteTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockEmoteTranslator.java

use std::collections::HashSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{EmoteFlag, EmotePacket};
use geyserite_api::{ClientEmoteEvent, EventBus};
use uuid::Uuid;

use crate::entity::Entity;
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct BedrockEmoteTranslator;

impl PacketTranslator<EmotePacket> for BedrockEmoteTranslator {
    fn translate(&self, session: &GeyserSession, packet: EmotePacket) {
        let is_uuid = packet.emote_id.len() == 36 && Uuid::try_parse(&packet.emote_id).is_ok();
        if !session.is_spawned() || !is_uuid || !session.player_entity().start_emote() {
            return;
        }

        let geyser = Geyser::instance();
        let mut event = ClientEmoteEvent::new(session.session_id(), packet.emote_id.clone());
        event.set_cancelled(!session.emotes_enabled());
        geyser.event_bus().fire(&mut event);
        // Not in this class of Java. Geyser once had it as an option, and now as the extension EmoteOffhand,
        // which doesn't care either whether others see the emote
        if geyser.config().gameplay.emote_offhand_swap {
            session.request_offhand_swap();
        }
        if event.is_cancelled() {
            return;
        }

        let emoter = session.player_entity().base().uuid();
        let xuid = session.xuid().unwrap_or_default();
        let others: Vec<Arc<GeyserSession>> =
            geyser.session_manager().sessions().iter().map(|entry| entry.value().clone()).collect();
        for other in others {
            if !std::ptr::eq(other.as_ref(), session) && !other.is_closed() {
                let (xuid, emote_id, silent) = (xuid.clone(), packet.emote_id.clone(), event.silent());
                other.ensure_in_event_loop(move |other| play_emote(other, emoter, &xuid, &emote_id, silent));
            }
        }
    }
}

/// Shows the emote to one session, if it sees the player. Behind a proxy the sessions can be on
/// different servers, where the same entity id is someone else.
fn play_emote(session: &GeyserSession, emoter: Uuid, xuid: &str, emote_id: &str, silent: bool) {
    let emoter = session.entity_cache().read().get_player_entity(&emoter);
    let Some(emoter) = emoter.filter(|emoter| emoter.is_valid()) else { return };
    let mut flags = HashSet::from([EmoteFlag::ServerSide]);
    if silent {
        flags.insert(EmoteFlag::MuteEmoteChat);
    }
    session.send_packet(&EmotePacket {
        runtime_entity_id: emoter.geyser_id(),
        xuid: xuid.to_string(),
        // The dedicated server of Bedrock sends an empty one
        platform_id: String::new(),
        emote_id: emote_id.to_string(),
        flags,
        emote_duration: 0,
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::entity::PlayerEntity;

    const WAVE: &str = "4c8ae710-df2e-47cd-814d-cc7bf21a3d67";
    const ALEX: Uuid = Uuid::from_u128(7);

    /// Adds the player with the UUID, as another entity than in their own session
    fn meet_alex(session: &GeyserSession) -> Arc<PlayerEntity> {
        let alex = Arc::new(PlayerEntity::new(70, ALEX, Some("Alex".to_string()), None));
        alex.base().set_entity_id(7);
        assert!(session.entity_cache().read().add_player_entity(alex.clone()));
        alex
    }

    #[tokio::test]
    async fn only_who_sees_the_player_sees_the_emote() {
        let session = GeyserSession::for_test().await;
        play_emote(&session, ALEX, "42", WAVE, false);
        let alex = meet_alex(&session);
        // They are in the tab list, but not close
        play_emote(&session, ALEX, "42", WAVE, false);
        assert!(session.take_sent::<EmotePacket>().is_empty());

        alex.base().set_valid(true);
        play_emote(&session, Uuid::from_u128(8), "42", WAVE, false);
        play_emote(&session, ALEX, "42", WAVE, false);
        play_emote(&session, ALEX, "42", WAVE, true);
        let sent = session.take_sent::<EmotePacket>();
        assert_eq!(sent.len(), 2);
        assert!(sent.iter().all(|emote| emote.runtime_entity_id == 70 && emote.xuid == "42" && emote.emote_id == WAVE));
        assert_eq!(sent[0].flags, HashSet::from([EmoteFlag::ServerSide]));
        assert_eq!(sent[1].flags, HashSet::from([EmoteFlag::ServerSide, EmoteFlag::MuteEmoteChat]));
    }

    #[tokio::test]
    async fn an_emote_can_swap_the_hands() {
        use geyserite_protocol_java::packets::serverbound::ServerboundPlayerActionPacket;

        let session = GeyserSession::shared_for_test().await;
        session.set_spawned(true);
        let swaps = async |emotes_enabled: bool, emote_offhand_swap: bool| {
            let geyser = Geyser::instance();
            let mut config = (*geyser.config()).clone();
            config.gameplay.emotes_enabled = emotes_enabled;
            config.gameplay.emote_offhand_swap = emote_offhand_swap;
            geyser.set_config(config);
            // Only one emote each half a second counts
            tokio::time::sleep(Duration::from_millis(510)).await;
            for _ in 0..2 {
                BedrockEmoteTranslator.translate(&session, EmotePacket::new(1, WAVE));
            }
            let sent = std::mem::take(&mut *session.sent_java_packets.lock());
            sent.iter().filter(|(id, _)| *id == ServerboundPlayerActionPacket::PACKET_ID).count()
        };
        assert_eq!(swaps(true, true).await, 1);
        assert_eq!(swaps(false, true).await, 1, "even if others don't see the emote");
        // The defaults, which the other tests expect
        assert_eq!(swaps(true, false).await, 0);
    }

    #[tokio::test]
    async fn emotes_reach_other_players_every_half_second() {
        let alex = GeyserSession::shared_for_test().await;
        alex.player_entity().base().set_uuid(ALEX);
        let steve = GeyserSession::shared_for_test().await;
        meet_alex(&steve).base().set_valid(true);
        steve.player_entity().base().set_uuid(Uuid::from_u128(8));
        let sessions = Geyser::instance().session_manager();
        for session in [&alex, &steve] {
            sessions.sessions().insert(session.player_entity().base().uuid(), session.clone());
        }

        let emote = async |id: &str| {
            BedrockEmoteTranslator.translate(&alex, EmotePacket::new(1, id));
            steve.wait_for_event_loop().await;
            steve.take_sent::<EmotePacket>().len()
        };
        assert_eq!(emote(WAVE).await, 0, "not in the world yet");
        alex.set_spawned(true);
        assert_eq!(emote("wave").await, 0, "not an id of an emote");
        assert_eq!(emote(WAVE).await, 1);
        assert_eq!(emote(WAVE).await, 0, "too fast");
        tokio::time::sleep(Duration::from_millis(510)).await;
        assert_eq!(emote(WAVE).await, 1);
        assert!(alex.take_sent::<EmotePacket>().is_empty());

        for session in [&alex, &steve] {
            sessions.sessions().remove(&session.player_entity().base().uuid());
        }
    }
}
