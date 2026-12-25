//! Shows the emotes of a player to the other Bedrock players
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockEmoteTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockEmoteTranslator.java

use std::collections::HashSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{EmoteFlag, EmotePacket};
use geyserite_api::{ClientEmoteEvent, EventBus};

use crate::geyser::Geyser;
use crate::session::{EntityRef, GeyserSession};
use crate::translator::PacketTranslator;

pub struct BedrockEmoteTranslator;

impl PacketTranslator<EmotePacket> for BedrockEmoteTranslator {
    fn translate(&self, session: &GeyserSession, packet: EmotePacket) {
        let geyser = Geyser::instance();
        let mut event = ClientEmoteEvent::new(session.session_id(), packet.emote_id.clone());
        event.set_cancelled(!session.emotes_enabled());
        geyser.event_bus().fire(&mut event);
        if event.is_cancelled() {
            return;
        }

        let java_id = session.player_entity().entity_id();
        let xuid = session.xuid().unwrap_or_default();
        let others: Vec<Arc<GeyserSession>> =
            geyser.session_manager().sessions().iter().map(|entry| entry.value().clone()).collect();
        for other in others {
            if !std::ptr::eq(other.as_ref(), session) && !other.is_closed() {
                let (xuid, emote_id, silent) = (xuid.clone(), packet.emote_id.clone(), event.silent());
                other.ensure_in_event_loop(move |other| play_emote(other, java_id, &xuid, &emote_id, silent));
            }
        }
    }
}

/// Shows the emote to one session, if it knows the player
fn play_emote(session: &GeyserSession, emoter_java_id: i32, xuid: &str, emote_id: &str, silent: bool) {
    let emoter = match session.get_entity_by_java_id(emoter_java_id) {
        Some(EntityRef::Cached(entity)) if entity.clone().as_player().is_none() => return,
        Some(emoter) => emoter.geyser_id(),
        None => return,
    };
    let mut flags = HashSet::from([EmoteFlag::ServerSide]);
    if silent {
        flags.insert(EmoteFlag::MuteEmoteChat);
    }
    session.send_packet(&EmotePacket {
        runtime_entity_id: emoter,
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
    use geyserite_protocol_java::data::EntityType;

    use super::*;
    use crate::entity::{Entity, PlayerEntity};
    use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;

    #[tokio::test]
    async fn only_players_are_shown_with_an_emote() {
        let session = GeyserSession::shared_for_test().await;
        let player = PlayerEntity::new(70, uuid::Uuid::from_u128(7), Some("Alex".to_string()), None);
        player.base().set_entity_id(7);
        assert!(session.entity_cache().read().cache_entity(Arc::new(player)));
        spawn(&session, 8, EntityType::Cow, (0.0, 0.0, 0.0));

        for id in [7, 8, 9] {
            play_emote(&session, id, "42", "wave", false);
        }
        play_emote(&session, 7, "42", "wave", true);

        let sent = session.take_sent::<EmotePacket>();
        assert_eq!(sent.len(), 2);
        assert!(sent.iter().all(|emote| emote.runtime_entity_id == 70 && emote.xuid == "42" && emote.emote_id == "wave"));
        assert_eq!(sent[0].flags, HashSet::from([EmoteFlag::ServerSide]));
        assert_eq!(sent[1].flags, HashSet::from([EmoteFlag::ServerSide, EmoteFlag::MuteEmoteChat]));
    }
}
