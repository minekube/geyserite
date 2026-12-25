//! Bedrock server settings request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockServerSettingsRequestTranslator.java

use std::time::Duration;

use bedrock_protocol_rs::packet::{
    Difficulty as BedrockDifficulty, ServerSettingsRequestPacket, ServerSettingsResponsePacket, SetDifficultyPacket,
};

use crate::session::cache::Difficulty;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::settings_utils;

/// The client ignores a response that comes too fast: https://bugs.mojang.com/browse/MCPE-94012
const RESPONSE_DELAY: Duration = Duration::from_secs(1);

pub struct BedrockServerSettingsRequestTranslator;

impl PacketTranslator<ServerSettingsRequestPacket> for BedrockServerSettingsRequestTranslator {
    fn translate(&self, session: &GeyserSession, _: ServerSettingsRequestPacket) {
        if !session.is_logged_in() {
            return;
        }
        // A Bedrock client normally doesn't know about peaceful difficulty, because players couldn't
        // eat then. The settings should show it, though.
        if session.world_cache().difficulty() == Difficulty::Peaceful {
            session.send_packet(&SetDifficultyPacket::new(BedrockDifficulty::Peaceful));
        }

        session.close_form();
        let form = settings_utils::build_form(session);
        let data = form.json();
        let id = session.form_cache().add_form(form);
        session.schedule_in_event_loop(RESPONSE_DELAY, move |session| {
            session.send_packet(&ServerSettingsResponsePacket::new(id, data));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_settings_are_sent_after_a_second() {
        let session = GeyserSession::shared_for_test().await;
        session.world_cache().set_difficulty(Difficulty::Peaceful);
        session.set_logged_in(false);
        BedrockServerSettingsRequestTranslator.translate(&session, ServerSettingsRequestPacket);
        assert!(!session.has_form_open());

        session.set_logged_in(true);
        BedrockServerSettingsRequestTranslator.translate(&session, ServerSettingsRequestPacket);
        assert!(session.has_form_open());
        assert_eq!(session.take_sent::<SetDifficultyPacket>()[0].difficulty, BedrockDifficulty::Peaceful);
        assert!(session.take_sent::<ServerSettingsResponsePacket>().is_empty());
        tokio::time::sleep(Duration::from_millis(1100)).await;
        assert_eq!(session.take_sent::<ServerSettingsResponsePacket>().len(), 1);
    }
}
