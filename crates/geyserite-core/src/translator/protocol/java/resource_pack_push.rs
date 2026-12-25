//! Java resource pack push translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaClientboundResourcePackPushPacket.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaClientboundResourcePackPushPacket.java

pub use geyserite_protocol_java::packets::ClientboundResourcePackPushPacket;
use geyserite_protocol_java::packets::serverbound::{
    ResourcePackResponseStatus as Status, ServerboundResourcePackResponsePacket,
};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaResourcePackPushTranslator;

impl PacketTranslator<ClientboundResourcePackPushPacket> for JavaResourcePackPushTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundResourcePackPushPacket) {
        // The server waits for an answer. Bedrock can't use the pack, but the server kicks everybody
        // who doesn't accept one that is required.
        let answers: &[Status] = if packet.required {
            &[Status::Accepted, Status::Downloaded, Status::SuccessfullyLoaded]
        } else {
            &[Status::Declined]
        };
        for &status in answers {
            session.send_java_packet(&ServerboundResourcePackResponsePacket::new(packet.id, status));
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::{BufMut, BytesMut};
    use uuid::Uuid;

    use super::*;

    #[tokio::test]
    async fn a_required_pack_is_accepted_and_any_other_is_declined() {
        let session = GeyserSession::for_test().await;
        for (required, statuses) in [(true, &[3, 4, 0][..]), (false, &[1])] {
            session.sent_java_packets.lock().clear();
            let id = Uuid::from_u128(7);
            let (url, hash) = ("https://example.com/pack.zip".to_owned(), String::new());
            let packet = ClientboundResourcePackPushPacket { id, url, hash, required, prompt: None };
            JavaResourcePackPushTranslator.translate(&session, packet);
            let answers = statuses.iter().map(|&status| {
                let mut answer = BytesMut::new();
                answer.put_u128(7);
                answer.put_u8(status);
                answer.freeze()
            });
            let sent: Vec<_> = session.sent_java_packets.lock().iter().map(|(_, body)| body.clone()).collect();
            assert_eq!(sent, answers.collect::<Vec<_>>());
        }
    }
}
