//! What the client thinks of its own movement
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MovementPredictionSyncPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MovementPredictionSyncPacket.java

use std::collections::BTreeSet;

use bytes::{Bytes, BytesMut};

use crate::types::{EntityFlag, ProtocolResult};
use crate::wire::{prelude::*, read_big_flags, write_big_flags, Codec};

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 322, internal = true)]
pub struct MovementPredictionSyncPacket {
    #[wire(super::movement_prediction_sync::Flags)]
    pub flags: BTreeSet<EntityFlag>,
    pub bounding_box: Vector3f,
    pub speed: f32,
    pub underwater_speed: f32,
    pub lava_speed: f32,
    pub jump_strength: f32,
    pub health: f32,
    pub hunger: f32,
    #[since(975)]
    pub unknown1: f32,
    #[since(975)]
    pub unknown2: f32,
    #[since(975)]
    pub unknown3: f32,
    #[wire(VarLong)]
    pub unique_entity_id: i64,
    pub flying: bool,
}

pub(super) struct Flags;
impl Codec<BTreeSet<EntityFlag>> for Flags {
    fn write(flags: &BTreeSet<EntityFlag>, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        write_big_flags(buf, flags.iter().map(EntityFlag::bit_index));
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<BTreeSet<EntityFlag>> {
        Ok(read_big_flags(buf, EntityFlag::COUNT)?.into_iter().filter_map(EntityFlag::from_bit_index).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;

    fn packet() -> MovementPredictionSyncPacket {
        MovementPredictionSyncPacket {
            unique_entity_id: 123,
            flags: BTreeSet::from([
                EntityFlag::OnFire,
                EntityFlag::NameplateDepthTested,
            ]),
            bounding_box: Vector3f::new(0.6, 1.8, 0.6),
            speed: 1.0,
            underwater_speed: 2.0,
            lava_speed: 3.0,
            jump_strength: 4.0,
            health: 5.0,
            hunger: 6.0,
            unknown1: 7.0,
            unknown2: 8.0,
            unknown3: 9.0,
            flying: true,
        }
    }

    #[test]
    fn has_the_bytes_of_cloudburst() {
        let mut bytes = BytesMut::new();
        packet().serialize(&mut bytes, 2169).unwrap();
        // Flag 0 and flag 129
        assert_eq!(bytes[..19], [&[0x81][..], &[0x80; 17], &[8]].concat());
        // The id is signed, and `flying` comes last
        assert_eq!(bytes[19 + 12 * 4..], [0xf6, 1, 1]);

        let mut bytes = BytesMut::new();
        packet().serialize(&mut bytes, 924).unwrap();
        assert_eq!(bytes[19 + 9 * 4..], [0xf6, 1, 1]);
    }

    #[test]
    fn too_many_flag_bytes_are_an_error() {
        let bytes = Bytes::from(vec![0xff; 200]);
        assert!(MovementPredictionSyncPacket::deserialize(&mut bytes.clone(), 2169).is_err());
    }

    #[test]
    fn v975_inserts_three_values_before_entity_id() {
        let packet = packet();
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 975).unwrap();
        let decoded = MovementPredictionSyncPacket::deserialize(&mut bytes.freeze(), 975).unwrap();
        assert_eq!(decoded, packet);
    }
}
