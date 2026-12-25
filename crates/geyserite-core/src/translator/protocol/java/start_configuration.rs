//! Java start configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaStartConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaStartConfigurationTranslator.java
//!
//! Handles the transition from play phase to configuration phase.
//! This occurs during dimension changes or when the server needs to reconfigure.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::chunk;

/// Java start configuration packet
///
/// Sent when the server wants to transition back to configuration phase
/// (e.g., for dimension changes in 1.20.2+).
#[derive(Debug, Clone)]
pub struct ClientboundStartConfigurationPacket;

/// Translator for Java start configuration packets
pub struct JavaStartConfigurationTranslator;

impl PacketTranslator<ClientboundStartConfigurationPacket> for JavaStartConfigurationTranslator {
    fn translate(&self, session: &GeyserSession, _: ClientboundStartConfigurationPacket) {
        // ErosionHandler handles world data streaming for external world providers.
        // Java Geyser resets it here:
        //   if erosion_handler.isActive() {
        //       session.setErosionHandler(new GeyserboundHandshakePacketHandler(session));
        //       erosion_handler.close();
        //   }
        // ErosionHandler requires separate port - see org/geysermc/geyser/erosion/

        // Reset code of conduct state
        session.set_accepted_code_of_conduct(false);

        // Send empty chunks to the player to prepare for reconfiguration
        // This clears the world before dimension change
        let player_pos = session.player_entity().base().position();
        let render_distance = session.server_render_distance();
        chunk::send_empty_chunks(
            session,
            player_pos.x.floor() as i32,
            player_pos.z.floor() as i32,
            render_distance,
            false, // not extended
        );

        tracing::debug!("Starting configuration phase transition");
    }
}

impl JavaStartConfigurationTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaStartConfigurationTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let _packet = ClientboundStartConfigurationPacket;
    }
}
