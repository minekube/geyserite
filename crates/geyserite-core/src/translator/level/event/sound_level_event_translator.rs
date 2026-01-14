//! Sound level event translator
//!
//! Ported from: org/geysermc/geyser/translator/level/event/SoundLevelEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/event/SoundLevelEventTranslator.java

use crate::session::GeyserSession;
use bedrockrs_proto::packets::LevelEventPacket;
use bedrockrs_proto_core::types::enums::LevelEventType;
use bedrockrs_proto_core::types::Vec3;
use geyserite_protocol_java::packet::ingame::clientbound::level::ClientboundLevelEventPacket;

/// Level event translator using Bedrock LevelEventType
#[derive(Debug, Clone)]
pub struct SoundLevelEventTranslator {
    /// The Bedrock level event type
    level_event_type: LevelEventType,
    /// Event data
    data: i32,
}

impl SoundLevelEventTranslator {
    /// Creates a new sound level event translator
    pub fn new(level_event_type: LevelEventType, data: i32) -> Self {
        Self {
            level_event_type,
            data,
        }
    }

    /// Gets the level event type
    pub fn level_event_type(&self) -> LevelEventType {
        self.level_event_type
    }

    /// Gets the event data
    pub fn data(&self) -> i32 {
        self.data
    }

    /// Translates a level event packet to a Bedrock level event packet
    pub fn translate(&self, session: &mut GeyserSession, packet: &ClientboundLevelEventPacket) {
        let mut event_packet = LevelEventPacket::new();
        event_packet.event_type = self.level_event_type;
        event_packet.data = self.data;

        let pos = packet.position();
        event_packet.position = Vec3 {
            x: pos.x as f32 + 0.5,
            y: pos.y as f32 + 0.5,
            z: pos.z as f32 + 0.5,
        };

        session.send_upstream_packet(event_packet);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translator_creation() {
        let translator = SoundLevelEventTranslator::new(LevelEventType::SoundClick, 1000);

        assert_eq!(translator.level_event_type(), LevelEventType::SoundClick);
        assert_eq!(translator.data(), 1000);
    }
}
