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
        session.send_java_packet(&ServerboundConfigurationAcknowledgedPacket::new());
        if let Some(downstream) = session.downstream().read().as_ref() {
            downstream.set_state_sync(ProtocolState::Configuration);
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
