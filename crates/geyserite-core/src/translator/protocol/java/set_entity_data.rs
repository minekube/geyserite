//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityDataTranslator.java

use crate::entity::class::Cx;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::repeats::keep_last_entries;

pub use geyserite_protocol_java::packets::ClientboundSetEntityDataPacket;

#[derive(Default)]
pub struct JavaSetEntityDataTranslator;

impl PacketTranslator<ClientboundSetEntityDataPacket> for JavaSetEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, mut packet: ClientboundSetEntityDataPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else {
            return;
        };
        let cx = Cx::new(session, entity.as_entity());
        // The id is a byte
        keep_last_entries(&mut packet.metadata, 256, |metadata| metadata.id);
        for metadata in &packet.metadata {
            cx.definition().translate_metadata(cx, metadata.id, &metadata.value);
        }
        cx.update_bedrock_metadata();

        // What the player can do with it may have changed
        if session.mouseover_entity() == Some(entity.geyser_id()) {
            cx.update_interactive_tag();
        }
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
    use geyserite_protocol_java::packets::clientbound::{BlockPos, EntityMetadataEntry, EntityMetadataValue};

    use super::*;
    use crate::entity::player::PLAYER_OFFSET;
    use crate::entity::Vec3f;
    use crate::translator::protocol::bedrock::player_auth_input::tests::standing_player;

    fn set_own_data(session: &GeyserSession, metadata: Vec<(u8, EntityMetadataValue)>) {
        session.player_entity().base().set_entity_id(1);
        let metadata =
            metadata.into_iter().map(|(id, value)| EntityMetadataEntry { id, value }).collect();
        let packet = ClientboundSetEntityDataPacket { entity_id: 1, metadata };
        JavaSetEntityDataTranslator.translate(session, packet);
    }

    #[tokio::test]
    async fn sleeping_players_lie_in_their_bed() {
        const SLEEPING: i32 = 2;
        let session = standing_player().await;
        let player = session.player_entity();
        let data = |id| player.base().build_entity_data().entries.get(&id).cloned();

        let bed = Some(BlockPos { x: 3, y: 64, z: 4 });
        let sleep = vec![
            (6, EntityMetadataValue::Pose(SLEEPING)),
            (14, EntityMetadataValue::OptionalBlockPos(bed)),
        ];
        set_own_data(&session, sleep);
        assert_eq!(player.position(), Vec3f::new(3.5, 64.6875, 4.5));
        assert_eq!(player.offset(), 0.2);
        let position = EntityDataValue::Vector3i(3, 64, 4);
        assert_eq!(data(entity_data_id::BED_POSITION), Some(position));
        assert_eq!(data(entity_data_id::PLAYER_FLAGS), Some(EntityDataValue::Byte(2)));

        let wake_up = vec![
            (6, EntityMetadataValue::Pose(0)),
            (14, EntityMetadataValue::OptionalBlockPos(None)),
        ];
        set_own_data(&session, wake_up);
        assert_eq!(player.offset(), PLAYER_OFFSET);
        assert_eq!(data(entity_data_id::PLAYER_FLAGS), Some(EntityDataValue::Byte(0)));
    }
}
