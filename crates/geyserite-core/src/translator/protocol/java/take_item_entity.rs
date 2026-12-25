//! Items and experience orbs that fly to who picks them up
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaTakeItemEntityTranslator.java

use bedrock_protocol_rs::packet::{level_events, LevelEventPacket, TakeItemEntityPacket};
pub use geyserite_protocol_java::packets::ClientboundTakeItemEntityPacket;

use crate::entity::class::ExpOrbEntity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaTakeItemEntityTranslator;

impl PacketTranslator<ClientboundTakeItemEntityPacket> for JavaTakeItemEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTakeItemEntityPacket) {
        let Some(collected) = session.get_entity_by_java_id(packet.collected_entity_id) else { return };
        let Some(collector) = session.get_entity_by_java_id(packet.collector_entity_id) else { return };
        if collected.class().is::<ExpOrbEntity>() {
            let sound = level_events::SOUND_EXPERIENCE_ORB_PICKUP;
            session.send_packet(&LevelEventPacket::new(sound, collected.bedrock_position(session).into(), 0));
        } else {
            session.send_packet(&TakeItemEntityPacket::new(collected.geyser_id(), collector.geyser_id()));
        }
    }
}
