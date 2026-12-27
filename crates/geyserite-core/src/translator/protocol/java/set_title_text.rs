//! Shows a big text in the middle of the screen
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/title/JavaSetTitleTextTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/title/JavaSetTitleTextTranslator.java

use bedrock_protocol_rs::packet::SetTitlePacket;
use geyserite_protocol_java::packets::clientbound::ClientboundSetTitleTextPacket;

use crate::session::GeyserSession;
use crate::translator::text::{convert_message, is_empty_component};
use crate::translator::PacketTranslator;

pub struct JavaSetTitleTextTranslator;

impl PacketTranslator<ClientboundSetTitleTextPacket> for JavaSetTitleTextTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetTitleTextPacket) {
        session.world_cache().synchronize_correct_title_times(session);
        // Bedrock doesn't show the subtitle of an empty title
        let text = if is_empty_component(&packet.text) {
            " ".to_string()
        } else {
            convert_message(&packet.text, &session.locale())
        };
        session.send_packet(&SetTitlePacket::title(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::protocol::java::{
        JavaClearTitlesTranslator, JavaSetSubtitleTextTranslator, JavaSetTitlesAnimationTranslator,
    };
    use bedrock_protocol_rs::packet::TitleType;
    use geyserite_protocol_java::packets::clientbound::{
        ClientboundClearTitlesPacket, ClientboundSetSubtitleTextPacket, ClientboundSetTitlesAnimationPacket,
    };

    /// The type, text and times of the sent titles
    fn sent(session: &GeyserSession) -> Vec<(TitleType, String, [i32; 3])> {
        let titles = session.take_sent::<SetTitlePacket>().into_iter();
        titles
            .map(|title| (title.title_type, title.text, [title.fade_in_time, title.stay_time, title.fade_out_time]))
            .collect()
    }

    #[tokio::test]
    async fn an_empty_title_still_shows_the_subtitle() {
        let session = GeyserSession::for_test().await;
        for text in [r#""""#, r#"{"text":""}"#] {
            JavaSetTitleTextTranslator.translate(&session, ClientboundSetTitleTextPacket { text: text.to_string() });
            assert_eq!(sent(&session), [(TitleType::Title, " ".to_string(), [0; 3])]);
        }
        JavaSetSubtitleTextTranslator.translate(
            &session,
            ClientboundSetSubtitleTextPacket { text: r#"{"text":"Hi","color":"red"}"#.to_string() },
        );
        assert_eq!(sent(&session), [(TitleType::Subtitle, "§r§cHi".to_string(), [0; 3])]);
    }

    #[tokio::test]
    async fn times_are_restored_after_a_cooldown() {
        let session = GeyserSession::for_test().await;
        let title = || ClientboundSetTitleTextPacket { text: r#""Hi""#.to_string() };
        let times = ClientboundSetTitlesAnimationPacket { fade_in: 1, stay: 2, fade_out: 3 };
        JavaSetTitlesAnimationTranslator.translate(&session, times);
        assert_eq!(sent(&session), [(TitleType::Times, String::new(), [1, 2, 3])]);

        session.world_cache().mark_title_times_as_incorrect();
        JavaSetTitleTextTranslator.translate(&session, title());
        assert_eq!(sent(&session)[0], (TitleType::Times, String::new(), [1, 2, 3]));
        JavaSetTitleTextTranslator.translate(&session, title());
        assert_eq!(sent(&session).len(), 1);

        JavaClearTitlesTranslator.translate(&session, ClientboundClearTitlesPacket { reset: true });
        let titles = sent(&session);
        assert_eq!(titles[0].0, TitleType::Clear);
        assert_eq!(titles[1], (TitleType::Times, String::new(), [10, 70, 20]));
    }

    #[tokio::test]
    async fn times_are_longer_with_a_slow_tick_rate() {
        let session = GeyserSession::for_test().await;
        session.update_ticking_state(5.0, false);
        let times = ClientboundSetTitlesAnimationPacket { fade_in: 1, stay: 2, fade_out: 3 };
        JavaSetTitlesAnimationTranslator.translate(&session, times);
        assert_eq!(sent(&session)[0].2, [4, 8, 12]);
    }
}
