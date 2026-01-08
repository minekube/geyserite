//! Java open sign editor translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaOpenSignEditorTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaOpenSignEditorTranslator.java
//!
//! This translator handles opening the sign editing interface.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::{ClientboundOpenSignEditorPacket, BlockPos};

/// Translator for Java open sign editor packets
pub struct JavaOpenSignEditorTranslator;

impl PacketTranslator<ClientboundOpenSignEditorPacket> for JavaOpenSignEditorTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenSignEditorPacket) {
        use bedrock_protocol_rs::packet::OpenSignPacket;

        let open_sign_packet = OpenSignPacket {
            position: bedrock_protocol_rs::packet::BlockPos {
                x: packet.position.x,
                y: packet.position.y,
                z: packet.position.z,
            },
            is_front: packet.is_front_text,
        };

        session.send_packet(&open_sign_packet);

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
            position: BlockPos::new(100, 64, 200),
            is_front_text: true,
        };

        assert_eq!(packet.position.x, 100);
        assert_eq!(packet.position.y, 64);
        assert_eq!(packet.position.z, 200);
        assert!(packet.is_front_text);
    }
}
