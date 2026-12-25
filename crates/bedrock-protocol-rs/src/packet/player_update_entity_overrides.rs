//! Changes a property of an entity for this player only
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerUpdateEntityOverridesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerUpdateEntityOverridesPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{Codec, I32Le, VarUint, Wire, U8};

crate::wire::wire_enum! {
    pub enum PlayerUpdateEntityOverrideType {
        ClearOverrides = 0,
        RemoveOverride = 1,
        SetIntOverride = 2,
        SetFloatOverride = 3,
    }
}

const TYPE_NAMES: [&str; 4] = ["clearoverrides", "removeoverride", "setintoverride", "setfloatoverride"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerUpdateEntityOverridesPacket {
    pub entity_unique_id: i64,
    pub property_index: u32,
    pub update_type: PlayerUpdateEntityOverrideType,
    /// For `SetIntOverride`
    pub int_value: i32,
    /// For `SetFloatOverride`
    pub float_value: f32,
}

impl VersionedPacket for PlayerUpdateEntityOverridesPacket {
    fn packet_id() -> u32 {
        325
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.write_var_long(self.entity_unique_id);
        buf.write_unsigned_var_int(self.property_index);
        if version >= 2168 {
            VarUint::write(&self.update_type, buf, version)?;
            buf.write_string(TYPE_NAMES[self.update_type as usize]);
        } else {
            U8::write(&self.update_type, buf, version)?;
        }
        match self.update_type {
            PlayerUpdateEntityOverrideType::SetIntOverride => I32Le::write(&self.int_value, buf, version),
            PlayerUpdateEntityOverrideType::SetFloatOverride => self.float_value.write(buf, version),
            _ => Ok(()),
        }
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let (entity_unique_id, property_index) = (buf.read_var_long()?, buf.read_unsigned_var_int()?);
        let update_type = if version >= 2168 {
            let update_type: PlayerUpdateEntityOverrideType = VarUint::read(buf, version)?;
            let name = buf.read_string()?;
            if name != TYPE_NAMES[update_type as usize] {
                return Err(ProtocolError::DeserializeError(format!("{name} is not the name of {update_type:?}")));
            }
            update_type
        } else {
            U8::read(buf, version)?
        };
        let mut packet = Self { entity_unique_id, property_index, update_type, ..Default::default() };
        match update_type {
            PlayerUpdateEntityOverrideType::SetIntOverride => packet.int_value = I32Le::read(buf, version)?,
            PlayerUpdateEntityOverrideType::SetFloatOverride => packet.float_value = f32::read(buf, version)?,
            _ => {}
        }
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_type_since_2168() {
        let packet = PlayerUpdateEntityOverridesPacket {
            entity_unique_id: 1,
            property_index: 3,
            update_type: PlayerUpdateEntityOverrideType::SetIntOverride,
            int_value: 7,
            float_value: 0.0,
        };
        for (version, expected) in [
            (1001, [&[2, 3, 2][..], &[7, 0, 0, 0]].concat()),
            (2168, [&[2, 3, 2, 14][..], b"setintoverride", &[7, 0, 0, 0]].concat()),
        ] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            assert_eq!(&buf[..], expected);
            assert_eq!(PlayerUpdateEntityOverridesPacket::deserialize(&mut buf.freeze(), version).unwrap(), packet);
        }
    }

    #[test]
    fn the_name_must_fit_the_type() {
        let bytes = [&[2, 3, 1, 14][..], b"setintoverride", &[7, 0, 0, 0]].concat();
        assert!(PlayerUpdateEntityOverridesPacket::deserialize(&mut bytes.into(), 2168).is_err());
    }
}
