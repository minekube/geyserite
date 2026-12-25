//! Java set entity link translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityLinkTranslator.java
//!
//! Handles leash attachment and detachment for entities.

use bedrock_protocol_rs::packet::EntityEventType;
use geyserite_protocol_java::packets::ClientboundSetEntityLinkPacket;

use crate::entity::EntityFlag;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaSetEntityLinkTranslator;

impl PacketTranslator<ClientboundSetEntityLinkPacket> for JavaSetEntityLinkTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityLinkPacket) {
        let Some(leashed) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = leashed.cx(session);
        if !cx.is_leashable() {
            return;
        }
        // 0 is nobody
        let holder = session.get_entity_by_java_id(packet.attached_to_id).filter(|_| packet.attached_to_id != 0);
        cx.set_flag(EntityFlag::Leashed, holder.is_some());
        cx.class().set_leash_holder(cx, holder.as_ref().map_or(-1, |holder| holder.geyser_id() as i64));
        cx.update_bedrock_metadata();
        if holder.is_none() {
            cx.play_entity_event(EntityEventType::RemoveLeash, 0);
        }
    }
}
