//! Java entity position translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaMoveEntityPosTranslator.java
//!
//! Handles relative entity position updates from the Java server.
//! Java: updatePosition() → moveRelative(dx, dy, dz, yaw, pitch, headYaw, onGround)

use geyserite_protocol_java::packets::clientbound::ClientboundMoveEntityPosPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java entity position packets to Bedrock MoveEntityDelta packets
pub struct JavaMoveEntityPosTranslator;

impl PacketTranslator<ClientboundMoveEntityPosPacket> for JavaMoveEntityPosTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMoveEntityPosPacket) {
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("MoveEntityPos for unknown entity {}", packet.entity_id);
                return;
            }
        };

        // Java: updatePosition → moveRelative(dx, dy, dz, yaw, pitch, headYaw, onGround)
        // The entity's move_relative handles lerping for living entities and
        // sends MoveEntityDeltaPacket directly for non-lerp cases.
        let head_yaw = entity.head_yaw();
        let [delta_x, delta_y, delta_z] = packet.delta.total();
        entity.move_relative(
            delta_x,
            delta_y,
            delta_z,
            entity.yaw(),
            entity.pitch(),
            head_yaw,
            packet.on_ground,
            session,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket, SetEntityDataPacket};
    use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue, Vector3f};
    use bytes::{BufMut, BytesMut};
    use geyserite_protocol_java::packets::{EntityMetadataEntry, EntityMetadataValue};
    use geyserite_protocol_java::MinecraftPacket;
    use uuid::Uuid;

    use super::*;
    use crate::entity::{Entity, PlayerEntity, Vec3f, PLAYER_OFFSET};
    use crate::translator::protocol::java::set_entity_data::{
        ClientboundSetEntityDataPacket, JavaSetEntityDataTranslator,
    };

    /// Another player with the entity id 7 at 1, 64, 1
    async fn session_with_player() -> (GeyserSession, Arc<PlayerEntity>) {
        let session = GeyserSession::for_test().await;
        let player = Arc::new(PlayerEntity::new(70, Uuid::from_u128(70), Some("Alex".into()), None));
        player.set_position(Vec3f::new(1.0, 64.0, 1.0));
        player.set_entity_id(7);
        session.entity_cache().write().add_player_entity(player.clone());
        player.send_player(&session);
        (session, player)
    }

    #[tokio::test]
    async fn players_walk_as_far_as_on_java() {
        let (session, player) = session_with_player().await;
        // The entity, on the ground without steps, and the way
        let mut packet = BytesMut::from(&[7, 1][..]);
        for steps in [4096, 2048, -4096] {
            packet.put_i16(steps);
        }
        let packet = ClientboundMoveEntityPosPacket::deserialize(&mut packet.freeze()).unwrap();

        JavaMoveEntityPosTranslator.translate(&session, packet);

        let position = player.base().position();
        assert_eq!([position.x, position.y, position.z], [2.0, 64.5, 0.0]);
        let [moved] = &session.take_sent::<MovePlayerPacket>()[..] else { panic!() };
        assert_eq!(moved.position, Vector3f::new(2.0, 64.5 + PLAYER_OFFSET, 0.0));
        assert_eq!((moved.mode, moved.on_ground), (MoveMode::Normal, true));
    }

    #[tokio::test]
    async fn teleported_players_look_in_the_right_direction() {
        let (session, player) = session_with_player().await;
        player.move_absolute(Vec3f::new(9.0, 70.0, 9.0), 10.0, 20.0, 30.0, true, true, &session);
        let [teleport, look] = &session.take_sent::<MovePlayerPacket>()[..] else { panic!() };
        assert_eq!((teleport.mode, look.mode), (MoveMode::Teleport, MoveMode::Normal));
        assert_eq!(teleport.position, Vector3f::new(9.0, 70.0 + PLAYER_OFFSET, 9.0));
        assert_eq!(look.position, teleport.position);
        assert_eq!(look.rotation, Vector3f::new(20.0, 10.0, 30.0));
    }

    #[tokio::test]
    async fn the_server_can_hide_layers_of_a_skin() {
        let (session, player) = session_with_player().await;
        let layers = || player.base().build_entity_data().entries[&entity_data_id::MARK_VARIANT].clone();
        assert_eq!(layers(), EntityDataValue::Int(0xff));

        // Everything but the cape and the hat
        let metadata = vec![EntityMetadataEntry { id: 16, value: EntityMetadataValue::Byte(0b0011_1110) }];
        let packet = ClientboundSetEntityDataPacket { entity_id: 7, metadata };
        JavaSetEntityDataTranslator.translate(&session, packet);

        let [sent] = &session.take_sent::<SetEntityDataPacket>()[..] else { panic!() };
        let sent = &sent.metadata.entries[&entity_data_id::MARK_VARIANT];
        assert_eq!(sent, &EntityDataValue::Int(0b1100_0001));
        player.despawn();
        assert_eq!(layers(), EntityDataValue::Int(0xff));
    }
}
