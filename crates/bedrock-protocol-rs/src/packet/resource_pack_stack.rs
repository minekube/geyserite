//! Resource pack stack packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackStackPacket.java
//!
//! Serializer versions:
//! - v291: forcedToAccept, behaviorPacks, resourcePacks
//! - v419: + gameVersion, experiments, experimentsPreviouslyToggled
//! - v671: + hasEditorPacks
//! - v898: RESTRUCTURED - removes behaviorPacks from wire format, only resourcePacks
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
    /// Whether the player is forced to accept resource packs
    pub forced_to_accept: bool,
    /// Behavior packs in order (not serialized in v898+)
    pub behavior_packs: Vec<ResourcePackStackEntry>,
    /// Resource/texture packs in order
    pub resource_packs: Vec<ResourcePackStackEntry>,
    /// Base game version string (v419+)
    pub game_version: String,
    /// Experiments enabled for this world (v419+)
    pub experiments: Vec<ExperimentData>,
    /// Whether experiments have ever been toggled (v419+)
    pub experiments_previously_toggled: bool,
    /// Whether this world has editor packs (v671+)
    pub has_editor_packs: bool,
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
        buf.put_u8(self.forced_to_accept as u8);

        if version >= 898 {
            // v898+: Only resource packs, no behavior packs
            // Format: forcedToAccept, resourcePacks, gameVersion, experiments, experimentsPreviouslyToggled, hasEditorPacks
            buf.write_unsigned_var_int(self.resource_packs.len() as u32);
            for pack in &self.resource_packs {
                pack.serialize(buf, version);
            }

            buf.write_string(&self.game_version);

            // Experiments
            buf.put_i32_le(self.experiments.len() as i32);
            for exp in &self.experiments {
                exp.serialize(buf);
            }
            buf.put_u8(self.experiments_previously_toggled as u8);

            buf.put_u8(self.has_editor_packs as u8);
        } else {
            // v291-v697: Both behavior packs and resource packs
            buf.write_unsigned_var_int(self.behavior_packs.len() as u32);
            for pack in &self.behavior_packs {
                pack.serialize(buf, version);
            }

            buf.write_unsigned_var_int(self.resource_packs.len() as u32);
            for pack in &self.resource_packs {
                pack.serialize(buf, version);
            }

            // v419+: gameVersion, experiments, experimentsPreviouslyToggled
            if version >= 419 {
                buf.write_string(&self.game_version);

                buf.put_i32_le(self.experiments.len() as i32);
                for exp in &self.experiments {
                    exp.serialize(buf);
                }
                buf.put_u8(self.experiments_previously_toggled as u8);
            }

            // v671+: hasEditorPacks
            if version >= 671 {
                buf.put_u8(self.has_editor_packs as u8);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let forced_to_accept = buf.get_u8() != 0;

        let (
            behavior_packs,
            resource_packs,
            game_version,
            experiments,
            experiments_previously_toggled,
            has_editor_packs,
        ) = if version >= 898 {
            // v898+: Only resource packs, no behavior packs
            let resource_count = buf.read_unsigned_var_int()? as usize;
            let mut resource_packs = Vec::with_capacity(resource_count);
            for _ in 0..resource_count {
                resource_packs.push(ResourcePackStackEntry::deserialize(buf, version)?);
            }

            let game_version = buf.read_string()?;

            let exp_count = buf.get_i32_le() as usize;
            let mut experiments = Vec::with_capacity(exp_count);
            for _ in 0..exp_count {
                experiments.push(ExperimentData::deserialize(buf)?);
            }
            let experiments_previously_toggled = buf.get_u8() != 0;

            let has_editor_packs = buf.get_u8() != 0;

            (
                Vec::new(),
                resource_packs,
                game_version,
                experiments,
                experiments_previously_toggled,
                has_editor_packs,
            )
        } else {
            // v291-v697: Both behavior packs and resource packs
            let behavior_count = buf.read_unsigned_var_int()? as usize;
            let mut behavior_packs = Vec::with_capacity(behavior_count);
            for _ in 0..behavior_count {
                behavior_packs.push(ResourcePackStackEntry::deserialize(buf, version)?);
            }

            let resource_count = buf.read_unsigned_var_int()? as usize;
            let mut resource_packs = Vec::with_capacity(resource_count);
            for _ in 0..resource_count {
                resource_packs.push(ResourcePackStackEntry::deserialize(buf, version)?);
            }

            // v419+: gameVersion, experiments, experimentsPreviouslyToggled
            let (game_version, experiments, experiments_previously_toggled) = if version >= 419 {
                let game_version = buf.read_string()?;

                let exp_count = buf.get_i32_le() as usize;
                let mut experiments = Vec::with_capacity(exp_count);
                for _ in 0..exp_count {
                    experiments.push(ExperimentData::deserialize(buf)?);
                }
                let experiments_previously_toggled = buf.get_u8() != 0;

                (game_version, experiments, experiments_previously_toggled)
            } else {
                (String::new(), Vec::new(), false)
            };

            // v671+: hasEditorPacks
            let has_editor_packs = if version >= 671 {
                buf.get_u8() != 0
            } else {
                false
            };

            (
                behavior_packs,
                resource_packs,
                game_version,
                experiments,
                experiments_previously_toggled,
                has_editor_packs,
            )
        };

        Ok(Self {
            forced_to_accept,
            behavior_packs,
            resource_packs,
            game_version,
            experiments,
            experiments_previously_toggled,
            has_editor_packs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v685() {
        let original = ResourcePackStackPacket {
            forced_to_accept: false,
            behavior_packs: vec![],
            resource_packs: vec![],
            game_version: "*".to_string(),
            experiments: vec![],
            experiments_previously_toggled: false,
            has_editor_packs: false,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 685).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackStackPacket::deserialize(&mut read_buf, 685).unwrap();

        assert!(!decoded.forced_to_accept);
        assert_eq!(decoded.game_version, "*");
        assert!(decoded.behavior_packs.is_empty());
        assert!(decoded.resource_packs.is_empty());
        assert!(!decoded.has_editor_packs);
    }

    #[test]
    fn test_roundtrip_v898() {
        // v898 does NOT serialize behavior_packs
        let original = ResourcePackStackPacket {
            forced_to_accept: true,
            behavior_packs: vec![ResourcePackStackEntry {
                pack_id: "behavior-pack-1".to_string(),
                version: "1.0.0".to_string(),
                sub_pack_name: "".to_string(),
            }],
            resource_packs: vec![ResourcePackStackEntry {
                pack_id: "resource-pack-1".to_string(),
                version: "2.0.0".to_string(),
                sub_pack_name: "subpack".to_string(),
            }],
            game_version: "1.21.0".to_string(),
            experiments: vec![ExperimentData {
                name: "test_experiment".to_string(),
                enabled: true,
            }],
            experiments_previously_toggled: true,
            has_editor_packs: true,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackStackPacket::deserialize(&mut read_buf, 898).unwrap();

        assert!(decoded.forced_to_accept);
        // behavior_packs are NOT serialized in v898, so they're empty after roundtrip
        assert!(decoded.behavior_packs.is_empty());
        assert_eq!(decoded.resource_packs.len(), 1);
        assert_eq!(decoded.resource_packs[0].pack_id, "resource-pack-1");
        assert_eq!(decoded.resource_packs[0].version, "2.0.0");
        assert_eq!(decoded.resource_packs[0].sub_pack_name, "subpack");
        assert_eq!(decoded.game_version, "1.21.0");
        assert_eq!(decoded.experiments.len(), 1);
        assert_eq!(decoded.experiments[0].name, "test_experiment");
        assert!(decoded.experiments[0].enabled);
        assert!(decoded.experiments_previously_toggled);
        assert!(decoded.has_editor_packs);
    }

    #[test]
    fn test_roundtrip_v671_with_behavior_packs() {
        // v671 still serializes behavior_packs
        let original = ResourcePackStackPacket {
            forced_to_accept: true,
            behavior_packs: vec![ResourcePackStackEntry {
                pack_id: "behavior-pack-1".to_string(),
                version: "1.0.0".to_string(),
                sub_pack_name: "".to_string(),
            }],
            resource_packs: vec![ResourcePackStackEntry {
                pack_id: "resource-pack-1".to_string(),
                version: "2.0.0".to_string(),
                sub_pack_name: "".to_string(),
            }],
            game_version: "1.20.0".to_string(),
            experiments: vec![],
            experiments_previously_toggled: false,
            has_editor_packs: true,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 671).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackStackPacket::deserialize(&mut read_buf, 671).unwrap();

        assert!(decoded.forced_to_accept);
        // behavior_packs ARE serialized in v671
        assert_eq!(decoded.behavior_packs.len(), 1);
        assert_eq!(decoded.behavior_packs[0].pack_id, "behavior-pack-1");
        assert_eq!(decoded.resource_packs.len(), 1);
        assert_eq!(decoded.resource_packs[0].pack_id, "resource-pack-1");
        assert_eq!(decoded.game_version, "1.20.0");
        assert!(decoded.has_editor_packs);
    }

    #[test]
    fn test_roundtrip_v291_minimal() {
        // v291 only has forcedToAccept, behaviorPacks, resourcePacks
        let original = ResourcePackStackPacket {
            forced_to_accept: false,
            behavior_packs: vec![],
            resource_packs: vec![],
            game_version: String::new(), // Not serialized in v291
            experiments: vec![],
            experiments_previously_toggled: false,
            has_editor_packs: false,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackStackPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(!decoded.forced_to_accept);
        assert!(decoded.behavior_packs.is_empty());
        assert!(decoded.resource_packs.is_empty());
        // These are not serialized in v291, so defaults
        assert!(decoded.game_version.is_empty());
        assert!(decoded.experiments.is_empty());
        assert!(!decoded.experiments_previously_toggled);
        assert!(!decoded.has_editor_packs);
    }
}
