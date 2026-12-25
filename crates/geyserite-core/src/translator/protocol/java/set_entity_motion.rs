//! Java entity motion/velocity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityMotionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityMotionTranslator.java
//!
//! Handles entity velocity updates from the Java server.

use bedrock_protocol_rs::packet::SetEntityMotionPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundSetEntityMotionPacket;

use crate::entity::class::living::AbstractHorseEntity;
use crate::entity::class::projectile::ItemEntity;
use crate::entity::Vec3f;
use crate::session::{EntityRef, GeyserSession};
use crate::translator::PacketTranslator;

pub struct JavaSetEntityMotionTranslator;

impl PacketTranslator<ClientboundSetEntityMotionPacket> for JavaSetEntityMotionTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityMotionPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let motion = Vec3f::new(packet.velocity_x as f32, packet.velocity_y as f32, packet.velocity_z as f32);
        let cx = entity.cx(session);
        cx.class().set_motion(cx, motion);
        send_motion(session, &entity);
    }
}

/// Tells the client how fast the entity moves now
pub(super) fn send_motion(session: &GeyserSession, entity: &EntityRef) {
    let cx = entity.cx(session);
    let class = cx.class();
    // Horses teleport back if they get it while the player rides them. Java ignores it as well.
    let is_ridden = session.player_entity().vehicle() == Some(entity.geyser_id());
    // The client doesn't care about the motion of items
    if is_ridden && class.is::<AbstractHorseEntity>() || class.is::<ItemEntity>() {
        return;
    }
    session.send_packet(&SetEntityMotionPacket {
        runtime_entity_id: entity.geyser_id(),
        motion: class.motion(cx).into(),
        tick: 0,
    });
}
