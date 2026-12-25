//! Java start configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaStartConfigurationTranslator.java
//! Ported from: org/geysermc/mcprotocollib/protocol/ClientListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaStartConfigurationTranslator.java

use geyserite_protocol_java::packets::serverbound::ServerboundConfigurationAcknowledgedPacket;
use geyserite_protocol_java::ProtocolState;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::chunk;

/// The server configures the player again, for example because a proxy switches servers
#[derive(Debug, Clone)]
pub struct ClientboundStartConfigurationPacket;

pub struct JavaStartConfigurationTranslator;

impl PacketTranslator<ClientboundStartConfigurationPacket> for JavaStartConfigurationTranslator {
    fn translate(&self, session: &GeyserSession, _: ClientboundStartConfigurationPacket) {
        session.custom_biome_cache().start_configuration(session.sent_spawn_packet());
        // The next server may not have Erosion
        session.erosion().reset();
        session.forget_chunk_batches();
        let acknowledge = || session.send_java_packet(&ServerboundConfigurationAcknowledgedPacket::new());
        // Not locked meanwhile, as sending needs it too
        let downstream = session.downstream().read().clone();
        match downstream {
            Some(downstream) => downstream.in_state(|_| {
                acknowledge();
                downstream.set_state_sync(ProtocolState::Configuration);
            }),
            None => acknowledge(),
        }

        // Reset code of conduct being accepted
        session.set_accepted_code_of_conduct(false);

        session.increase_reconfig_count();

        let position = session.player_entity().base().position();
        let (x, z) = (position.x.floor() as i32, position.z.floor() as i32);
        chunk::send_empty_chunks(session, x, z, session.server_render_distance(), false);

        // The server sends new ones
        session.java_registry_cache().clear();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use geyserite_protocol_java::packets::serverbound::ServerboundKeepAlivePacket;
    use geyserite_protocol_java::registry::MinecraftPacket;

    use super::*;
    use crate::network::downstream::DownstreamSession;

    #[tokio::test]
    async fn other_threads_do_not_send_with_the_ids_of_the_game_afterwards() {
        let session = GeyserSession::shared_for_test().await;
        let (downstream, _reader, mut take) = DownstreamSession::with_queue().await;
        session.set_downstream(downstream.clone());
        for _ in 0..200 {
            downstream.set_state_sync(ProtocolState::Game);
            let done = AtomicBool::new(false);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        session.send_java_packet(&ServerboundKeepAlivePacket::new(1));
                    }
                });
                std::thread::yield_now();
                JavaStartConfigurationTranslator.translate(&session, ClientboundStartConfigurationPacket);
                done.store(true, Ordering::Relaxed);
            });
            let sent: Vec<_> = take().iter().map(|packet| packet.id).collect();
            let acknowledged = |id: &i32| *id == ServerboundConfigurationAcknowledgedPacket::PACKET_ID;
            let last_of_game = sent.iter().position(acknowledged).unwrap();
            assert!(sent[..last_of_game].iter().all(|id| *id == ServerboundKeepAlivePacket::PACKET_ID));
            assert!(sent[last_of_game + 1..].iter().all(|id| *id == 4), "{:?}", &sent[last_of_game..]);
        }
    }
}
