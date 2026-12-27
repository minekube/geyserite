//! Java entity position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosPacket;

use crate::entity::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaMoveEntityPosTranslator;

impl PacketTranslator<ClientboundMoveEntityPosPacket> for JavaMoveEntityPosTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = entity.cx(session);
        let delta = blocks(packet.delta.total());
        cx.class().move_relative(cx, delta, cx.rotation(), packet.on_ground);
    }
}

/// Java sends the movement in steps of 1/4096 blocks
pub(super) fn blocks(steps: [f64; 3]) -> Vec3f {
    let [x, y, z] = steps.map(|steps| (steps / 4096.0) as f32);
    Vec3f::new(x, y, z)
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::clientbound::{
        ClientboundEntityPositionSyncPacket, ClientboundMoveEntityPosRotPacket, DeltaStep, EntityDelta, PositionStep,
        SyncedPosition,
    };

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{spawn, standing_player};
    use crate::translator::protocol::java::{JavaEntityPositionSyncTranslator, JavaMoveEntityPosRotTranslator};

    /// Each step goes on from the one before it. The client gets the end of the way.
    #[tokio::test]
    async fn entities_go_all_steps_of_a_move() {
        let session = standing_player().await;
        let tnt = spawn(&session, 5, EntityType::Tnt, (8.5, 64.0, 8.5));
        let step = |x, z| DeltaStep { ticks: 1, delta: [x, 0, z] };
        let steps = || EntityDelta::Steps {
            start_immediately: false,
            steps: vec![step(4096, 0), step(2048, 1024), step(0, -4096)],
        };

        let packet = ClientboundMoveEntityPosPacket { entity_id: 5, delta: steps(), on_ground: true };
        JavaMoveEntityPosTranslator.translate(&session, packet);
        assert_eq!(tnt.position(), Vec3f::new(10.0, 64.0, 7.75));
        let packet =
            ClientboundMoveEntityPosRotPacket { entity_id: 5, delta: steps(), yaw: 90.0, pitch: 10.0, on_ground: true };
        JavaMoveEntityPosRotTranslator.translate(&session, packet);
        assert_eq!(tnt.position(), Vec3f::new(11.5, 64.0, 7.0));
        assert_eq!((tnt.base().yaw(), tnt.base().pitch()), (90.0, 10.0));

        let step = |x| PositionStep { x, y: 65.0, z: 2.5, tick_offset: 1 };
        let steps = SyncedPosition::Steps { steps: vec![step(9.5), step(4.5)], start_immediately: true };
        JavaEntityPositionSyncTranslator.translate(
            &session,
            ClientboundEntityPositionSyncPacket {
                id: 5,
                position: steps,
                yaw: 0.0,
                pitch: 0.0,
                head_yaw: 0.0,
                on_ground: true,
            },
        );
        assert_eq!(tnt.position(), Vec3f::new(4.5, 65.0, 2.5));
    }
}
