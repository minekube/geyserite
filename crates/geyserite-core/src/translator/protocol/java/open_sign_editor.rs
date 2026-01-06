//! Java open sign editor translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaOpenSignEditorTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaOpenSignEditorTranslator.java
//!
//! This translator handles opening the sign editing interface.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java open sign editor packet
#[derive(Debug, Clone)]
pub struct ClientboundOpenSignEditorPacket {
    /// Position of the sign
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Whether editing the front side of the sign
    pub is_front_text: bool,
}

/// Translator for Java open sign editor packets
pub struct JavaOpenSignEditorTranslator;

impl PacketTranslator<ClientboundOpenSignEditorPacket> for JavaOpenSignEditorTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenSignEditorPacket) {
        use bedrockrs_proto::v786::packets::OpenSignPacket;
        use bedrockrs_proto::v786::types::NetworkBlockPosition;
        use bedrockrs_proto::v786::GamePackets;

        let open_sign_packet = OpenSignPacket {
            pos: NetworkBlockPosition {
                x: packet.x,
                y: packet.y as u32,
                z: packet.z,
            },
            is_front: packet.is_front_text,
        };

        session.queue_upstream_packet(GamePackets::OpenSign(open_sign_packet));

        // Update world cache to track which side we're editing
        session.world_cache().set_editing_sign_on_front(packet.is_front_text);
    }
}

impl JavaOpenSignEditorTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaOpenSignEditorTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundOpenSignEditorPacket {
            x: 100,
            y: 64,
            z: 200,
            is_front_text: true,
        };

        assert_eq!(packet.x, 100);
        assert!(packet.is_front_text);
    }
}
