//! Resource pack stack packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java
//!
//! Packet ID: 7
//!
//! Sent by the server to specify the resource pack stack order.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Information about a resource pack in the stack
#[derive(Debug, Clone, Default)]
pub struct ResourcePackStackEntry {
    /// Pack ID (UUID format)
    pub pack_id: String,
    /// Pack version string
    pub version: String,
    /// Sub-pack name (empty for main pack)
    pub sub_pack_name: String,
}

impl ResourcePackStackEntry {
    pub fn serialize(&self, buf: &mut BytesMut, _version: i32) {
        buf.write_string(&self.pack_id);
        buf.write_string(&self.version);
        buf.write_string(&self.sub_pack_name);
    }

    pub fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            pack_id: buf.read_string()?,
            version: buf.read_string()?,
            sub_pack_name: buf.read_string()?,
        })
    }
}

/// Experiment data for behavior pack experiments
#[derive(Debug, Clone, Default)]
pub struct ExperimentData {
    /// Experiment name
    pub name: String,
    /// Whether the experiment is enabled
    pub enabled: bool,
}

impl ExperimentData {
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.name);
        buf.put_u8(self.enabled as u8);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        Ok(Self {
            name: buf.read_string()?,
            enabled: buf.get_u8() != 0,
        })
    }
}

/// Packet ID: 7
///
/// Sent by the server to specify the resource pack stack order.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java
#[derive(Debug, Clone, Default)]
pub struct ResourcePackStackPacket {
    /// Whether texture packs are required
    pub texture_pack_required: bool,
    /// Behavior packs in order
    pub behavior_packs: Vec<ResourcePackStackEntry>,
    /// Resource/texture packs in order
    pub resource_packs: Vec<ResourcePackStackEntry>,
    /// Base game version string
    pub game_version: String,
    /// Experiments enabled for this world
    pub experiments: Vec<ExperimentData>,
    /// Whether experiments have ever been toggled
    pub experiments_previously_toggled: bool,
    /// Whether to include editor packs (v630+)
    pub include_editor_packs: bool,
}

impl BedrockPacket for ResourcePackStackPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePackStack
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ResourcePackStackPacket {
    fn packet_id() -> u32 {
        7
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.texture_pack_required as u8);

        // Behavior packs
        buf.write_unsigned_var_int(self.behavior_packs.len() as u32);
        for pack in &self.behavior_packs {
            pack.serialize(buf, version);
        }

        // Resource packs
        buf.write_unsigned_var_int(self.resource_packs.len() as u32);
        for pack in &self.resource_packs {
            pack.serialize(buf, version);
        }

        // Game version
        buf.write_string(&self.game_version);

        // Experiments
        buf.put_i32_le(self.experiments.len() as i32);
        for exp in &self.experiments {
            exp.serialize(buf);
        }
        buf.put_u8(self.experiments_previously_toggled as u8);

        // Editor packs (v630+)
        if version >= 630 {
            buf.put_u8(self.include_editor_packs as u8);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let texture_pack_required = buf.get_u8() != 0;

        // Behavior packs
        let behavior_count = buf.read_unsigned_var_int()? as usize;
        let mut behavior_packs = Vec::with_capacity(behavior_count);
        for _ in 0..behavior_count {
            behavior_packs.push(ResourcePackStackEntry::deserialize(buf, version)?);
        }

        // Resource packs
        let resource_count = buf.read_unsigned_var_int()? as usize;
        let mut resource_packs = Vec::with_capacity(resource_count);
        for _ in 0..resource_count {
            resource_packs.push(ResourcePackStackEntry::deserialize(buf, version)?);
        }

        // Game version
        let game_version = buf.read_string()?;

        // Experiments
        let exp_count = buf.get_i32_le() as usize;
        let mut experiments = Vec::with_capacity(exp_count);
        for _ in 0..exp_count {
            experiments.push(ExperimentData::deserialize(buf)?);
        }
        let experiments_previously_toggled = buf.get_u8() != 0;

        // Editor packs (v630+)
        let include_editor_packs = if version >= 630 {
            buf.get_u8() != 0
        } else {
            false
        };

        Ok(Self {
            texture_pack_required,
            behavior_packs,
            resource_packs,
            game_version,
            experiments,
            experiments_previously_toggled,
            include_editor_packs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let original = ResourcePackStackPacket {
            texture_pack_required: false,
            behavior_packs: vec![],
            resource_packs: vec![],
            game_version: "*".to_string(),
            experiments: vec![],
            experiments_previously_toggled: false,
            include_editor_packs: false,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 685).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackStackPacket::deserialize(&mut read_buf, 685).unwrap();

        assert_eq!(decoded.texture_pack_required, false);
        assert_eq!(decoded.game_version, "*");
    }
}
