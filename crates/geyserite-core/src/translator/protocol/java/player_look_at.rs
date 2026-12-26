//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerLookAtTranslator.java

use geyserite_protocol_java::packets::{ClientboundPlayerLookAtPacket, RotationOrigin};

use crate::entity::class::Cx;
use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::wrap_degrees;

pub struct JavaPlayerLookAtTranslator;

impl PacketTranslator<ClientboundPlayerLookAtPacket> for JavaPlayerLookAtTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerLookAtPacket) {
        let player = session.player_entity();
        let entity = packet.target_entity_id.and_then(|id| session.get_entity_by_java_id(id));
        let target = match (packet.target_entity_origin, entity) {
            (Some(origin), Some(entity)) => origin_of(Cx::new(session, entity.as_ref()), origin),
            _ => Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32),
        };
        let delta = target.sub(origin_of(Cx::new(session, player), packet.origin));
        let (x, y, z) = (delta.x as f64, delta.y as f64, delta.z as f64);

        let pitch = wrap_degrees(-y.atan2(x.hypot(z)).to_degrees()) as f32;
        let yaw = wrap_degrees(z.atan2(x).to_degrees() - 90.0) as f32;
        player.update_own_rotation(session, yaw, pitch, yaw);
    }
}

fn origin_of(cx: Cx, origin: RotationOrigin) -> Vec3f {
    match origin {
        RotationOrigin::Feet => cx.base().position(),
        RotationOrigin::Eyes => cx.base().position().up(cx.class().bounding_box_height(cx)),
    }
}
