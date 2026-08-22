//! Resource packs info packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePacksInfoPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePacksInfoPacket.java
//!
//! Serializers: v291, v332, v422, v448, v618, v662, v712, v729, v748, v766, v818
//!
//! Packet ID: 6
//!
//! Tier 2 packet: Complex version evolution with many field additions and format changes.
//!
//! Version History:
//! - v291: Basic format with behavior and resource packs
//! - v332: Adds scripting flag to entries
//! - v422: Adds raytracingCapable to resource pack entries
//! - v448: Adds forcingServerPacksEnabled flag
//! - v618: Adds CDN entries list
//! - v662: Adds hasAddonPacks flag
//! - v712: Adds isAddonPack to entries
//! - v729: Removes behavior packs, removes forcingServerPacksEnabled
//! - v748: Adds cdnUrl to entries
//! - v766: Adds worldTemplateId/Version, uses binary UUID instead of string
//! - v818: Adds vibrantVisualsForceDisabled

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Resource pack entry
///
/// Ported from: ResourcePacksInfoPacket.Entry in Java
#[derive(Debug, Clone, Default)]
pub struct ResourcePackEntry {
    /// Pack UUID
    pub pack_id: Uuid,
    /// Pack version string
    pub pack_version: String,
    /// Pack size in bytes
    pub pack_size: u64,
    /// Encryption content key
    pub content_key: String,
    /// Sub-pack name
    pub sub_pack_name: String,
    /// Content ID
    pub content_id: String,
    /// Whether pack contains scripts (v332+)
    pub scripting: bool,
    /// Whether pack is raytracing capable (v422+, resource packs only)
    pub raytracing_capable: bool,
    /// Whether pack is an addon pack (v712+)
    pub addon_pack: bool,
    /// CDN URL for downloading (v748+)
    pub cdn_url: String,
}

impl ResourcePackEntry {
    /// Create a new resource pack entry
    pub fn new(pack_id: Uuid, pack_version: impl Into<String>, pack_size: u64) -> Self {
        Self {
            pack_id,
            pack_version: pack_version.into(),
            pack_size,
            ..Default::default()
        }
    }
}

/// Packet ID: 6
///
/// Sent from server to client with available resource packs info.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePacksInfoPacket.java
#[derive(Debug, Clone, Default)]
pub struct ResourcePacksInfoPacket {
    /// Whether the client is forced to accept resource packs
    pub forced_to_accept: bool,
    /// Whether the server has addon packs (v662+)
    pub has_addon_packs: bool,
    /// Whether scripting is enabled (v291+)
    pub scripting_enabled: bool,
    /// Whether forcing server packs is enabled (v448-v728, deprecated in v729)
    pub forcing_server_packs_enabled: bool,
    /// Behavior pack infos (deprecated in v729)
    pub behavior_pack_infos: Vec<ResourcePackEntry>,
    /// Resource pack infos
    pub resource_pack_infos: Vec<ResourcePackEntry>,
    /// World template ID (v766+)
    pub world_template_id: Uuid,
    /// World template version (v766+)
    pub world_template_version: String,
    /// Force disable vibrant visuals (v818+)
    pub vibrant_visuals_force_disabled: bool,
}

impl ResourcePacksInfoPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 6;

    /// Create a new empty ResourcePacksInfoPacket
    pub fn new() -> Self {
        Self::default()
    }
}

impl BedrockPacket for ResourcePacksInfoPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePacksInfo
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ResourcePacksInfoPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // forcedToAccept
        buf.write_bool(self.forced_to_accept);

        // hasAddonPacks (v662+)
        if version >= 662 {
            buf.write_bool(self.has_addon_packs);
        }

        // scriptingEnabled (different position based on version)
        if version >= 448 {
            buf.write_bool(self.scripting_enabled);
        }

        // vibrantVisualsForceDisabled (v818+)
        if version >= 818 {
            buf.write_bool(self.vibrant_visuals_force_disabled);
        }

        // forcingServerPacksEnabled (v448-v728)
        if (448..729).contains(&version) {
            buf.write_bool(self.forcing_server_packs_enabled);
        }

        // worldTemplateId and worldTemplateVersion (v766+)
        if version >= 766 {
            Self::write_uuid(buf, &self.world_template_id, version);
            buf.write_string(&self.world_template_version);
        }

        // Behavior packs (deprecated in v729)
        if version < 729 {
            Self::write_packs(buf, &self.behavior_pack_infos, version, false)?;
        }

        // Resource packs
        Self::write_packs(buf, &self.resource_pack_infos, version, true)?;

        // CDN entries (v618-v728, moved into entries in v748)
        if (618..729).contains(&version) {
            Self::write_cdn_entries(buf, &self.resource_pack_infos)?;
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let forced_to_accept = buf.read_bool()?;

        let has_addon_packs = if version >= 662 {
            buf.read_bool()?
        } else {
            false
        };

        let scripting_enabled = if version >= 448 {
            buf.read_bool()?
        } else {
            false
        };

        let vibrant_visuals_force_disabled = if version >= 818 {
            buf.read_bool()?
        } else {
            false
        };

        let forcing_server_packs_enabled = if (448..729).contains(&version) {
            buf.read_bool()?
        } else {
            false
        };

        let (world_template_id, world_template_version) = if version >= 766 {
            let id = Self::read_uuid(buf, version)?;
            let ver = buf.read_string()?;
            (id, ver)
        } else {
            (Uuid::nil(), String::new())
        };

        // Behavior packs
        let behavior_pack_infos = if version < 729 {
            Self::read_packs(buf, version, false)?
        } else {
            Vec::new()
        };

        // Resource packs
        let mut resource_pack_infos = Self::read_packs(buf, version, true)?;

        // CDN entries (v618-v728)
        if (618..729).contains(&version) {
            Self::read_cdn_entries(buf, &mut resource_pack_infos)?;
        }

        Ok(Self {
            forced_to_accept,
            has_addon_packs,
            scripting_enabled,
            forcing_server_packs_enabled,
            behavior_pack_infos,
            resource_pack_infos,
            world_template_id,
            world_template_version,
            vibrant_visuals_force_disabled,
        })
    }
}

impl ResourcePacksInfoPacket {
    fn write_packs(buf: &mut BytesMut, packs: &[ResourcePackEntry], version: i32, is_resource: bool) -> Result<(), ProtocolError> {
        // Pack-count encoding changed from a fixed u16 LE to an unsigned VarInt at v2168
        // (ResourcePacksInfoSerializer_v2168 overrides readPacks/writePacks to use
        // BedrockCodecHelper.writeArray/readArray, which count via VarInts.writeUnsignedInt).
        if version >= 2168 {
            buf.write_unsigned_var_int(packs.len() as u32);
        } else {
            buf.put_u16_le(packs.len() as u16);
        }

        for entry in packs {
            Self::write_entry(buf, entry, version, is_resource)?;
        }

        Ok(())
    }

    fn read_packs(buf: &mut Bytes, version: i32, is_resource: bool) -> Result<Vec<ResourcePackEntry>, ProtocolError> {
        let count = if version >= 2168 {
            buf.read_unsigned_var_int()? as usize
        } else {
            buf.get_u16_le() as usize
        };
        let mut packs = Vec::with_capacity(count.min(4096));

        for _ in 0..count {
            packs.push(Self::read_entry(buf, version, is_resource)?);
        }

        Ok(packs)
    }

    fn write_entry(buf: &mut BytesMut, entry: &ResourcePackEntry, version: i32, is_resource: bool) -> Result<(), ProtocolError> {
        // Pack ID - string UUID before v766, binary UUID in v766+
        if version >= 766 {
            Self::write_uuid(buf, &entry.pack_id, version);
        } else {
            buf.write_string(&entry.pack_id.to_string());
        }

        buf.write_string(&entry.pack_version);
        buf.put_u64_le(entry.pack_size);
        buf.write_string(&entry.content_key);
        buf.write_string(&entry.sub_pack_name);
        buf.write_string(&entry.content_id);

        // Scripting flag (v332+)
        if version >= 332 {
            buf.write_bool(entry.scripting);
        }

        // Addon pack flag (v712+)
        if version >= 712 {
            buf.write_bool(entry.addon_pack);
        }

        // Raytracing capable (v422+, resource packs only)
        if version >= 422 && is_resource {
            buf.write_bool(entry.raytracing_capable);
        }

        // CDN URL (v748+)
        if version >= 748 {
            buf.write_string(&entry.cdn_url);
        }

        Ok(())
    }

    fn read_entry(buf: &mut Bytes, version: i32, is_resource: bool) -> Result<ResourcePackEntry, ProtocolError> {
        // Pack ID
        let pack_id = if version >= 766 {
            Self::read_uuid(buf, version)?
        } else {
            let uuid_str = buf.read_string()?;
            Uuid::parse_str(&uuid_str).unwrap_or_default()
        };

        let pack_version = buf.read_string()?;
        let pack_size = buf.get_u64_le();
        let content_key = buf.read_string()?;
        let sub_pack_name = buf.read_string()?;
        let content_id = buf.read_string()?;

        let scripting = if version >= 332 {
            buf.read_bool()?
        } else {
            false
        };

        let addon_pack = if version >= 712 {
            buf.read_bool()?
        } else {
            false
        };

        let raytracing_capable = if version >= 422 && is_resource {
            buf.read_bool()?
        } else {
            false
        };

        let cdn_url = if version >= 748 {
            buf.read_string()?
        } else {
            String::new()
        };

        Ok(ResourcePackEntry {
            pack_id,
            pack_version,
            pack_size,
            content_key,
            sub_pack_name,
            content_id,
            scripting,
            raytracing_capable,
            addon_pack,
            cdn_url,
        })
    }

    fn write_cdn_entries(buf: &mut BytesMut, packs: &[ResourcePackEntry]) -> Result<(), ProtocolError> {
        // Write CDN entries count and list
        buf.write_unsigned_var_int(packs.len() as u32);
        for entry in packs {
            buf.write_string(&entry.pack_id.to_string());
            buf.write_string(&entry.cdn_url);
        }
        Ok(())
    }

    fn read_cdn_entries(buf: &mut Bytes, packs: &mut [ResourcePackEntry]) -> Result<(), ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;

        // Create a map of pack_id -> cdn_url
        for _ in 0..count {
            let pack_id_str = buf.read_string()?;
            let cdn_url = buf.read_string()?;

            // Find matching pack and update cdn_url
            if let Ok(pack_id) = Uuid::parse_str(&pack_id_str) {
                if let Some(entry) = packs.iter_mut().find(|p| p.pack_id == pack_id) {
                    entry.cdn_url = cdn_url;
                }
            }
        }

        Ok(())
    }

    // Protocol version reserved for future version-specific UUID encoding
    fn write_uuid(buf: &mut BytesMut, uuid: &Uuid, _: i32) {
        let (most, least) = uuid.as_u64_pair();
        buf.put_i64_le(most as i64);
        buf.put_i64_le(least as i64);
    }

    // Protocol version reserved for future version-specific UUID decoding
    fn read_uuid(buf: &mut Bytes, _: i32) -> Result<Uuid, ProtocolError> {
        let most = buf.get_i64_le() as u64;
        let least = buf.get_i64_le() as u64;
        Ok(Uuid::from_u64_pair(most, least))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: true,
            behavior_pack_infos: vec![
                ResourcePackEntry::new(Uuid::new_v4(), "1.0.0", 1000),
            ],
            resource_pack_infos: vec![
                ResourcePackEntry::new(Uuid::new_v4(), "2.0.0", 2000),
            ],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.forced_to_accept);
        assert_eq!(decoded.behavior_pack_infos.len(), 1);
        assert_eq!(decoded.resource_pack_infos.len(), 1);
    }

    #[test]
    fn test_roundtrip_v448() {
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: false,
            scripting_enabled: true,
            forcing_server_packs_enabled: true,
            behavior_pack_infos: vec![],
            resource_pack_infos: vec![
                ResourcePackEntry {
                    pack_id: Uuid::new_v4(),
                    pack_version: "1.2.3".to_string(),
                    pack_size: 5000,
                    content_key: "key123".to_string(),
                    scripting: true,
                    raytracing_capable: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 448).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 448).unwrap();

        assert!(decoded.scripting_enabled);
        assert!(decoded.forcing_server_packs_enabled);
        assert_eq!(decoded.resource_pack_infos.len(), 1);
        assert!(decoded.resource_pack_infos[0].scripting);
        assert!(decoded.resource_pack_infos[0].raytracing_capable);
    }

    #[test]
    fn test_roundtrip_v729() {
        // v729 removes behavior packs and forcingServerPacksEnabled
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: true,
            has_addon_packs: true,
            scripting_enabled: false,
            resource_pack_infos: vec![
                ResourcePackEntry {
                    pack_id: Uuid::new_v4(),
                    pack_version: "3.0.0".to_string(),
                    pack_size: 10000,
                    addon_pack: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 729).unwrap();

        assert!(decoded.forced_to_accept);
        assert!(decoded.has_addon_packs);
        assert!(decoded.behavior_pack_infos.is_empty()); // Should be empty in v729+
        assert!(decoded.resource_pack_infos[0].addon_pack);
    }

    #[test]
    fn test_roundtrip_v748_with_cdn() {
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: false,
            has_addon_packs: false,
            scripting_enabled: true,
            resource_pack_infos: vec![
                ResourcePackEntry {
                    pack_id: Uuid::new_v4(),
                    pack_version: "4.0.0".to_string(),
                    pack_size: 15000,
                    cdn_url: "https://example.com/pack.zip".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.resource_pack_infos[0].cdn_url, "https://example.com/pack.zip");
    }

    #[test]
    fn test_roundtrip_v766_with_world_template() {
        let template_id = Uuid::new_v4();
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: true,
            has_addon_packs: true,
            scripting_enabled: true,
            world_template_id: template_id,
            world_template_version: "1.0.0".to_string(),
            resource_pack_infos: vec![],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 766).unwrap();

        assert_eq!(decoded.world_template_id, template_id);
        assert_eq!(decoded.world_template_version, "1.0.0");
    }

    #[test]
    fn test_roundtrip_v818() {
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: false,
            has_addon_packs: false,
            scripting_enabled: false,
            vibrant_visuals_force_disabled: true,
            world_template_id: Uuid::nil(),
            world_template_version: String::new(),
            resource_pack_infos: vec![],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 818).unwrap();

        assert!(decoded.vibrant_visuals_force_disabled);
    }

    #[test]
    fn test_roundtrip_v2168_varint_pack_count() {
        let packet = ResourcePacksInfoPacket {
            forced_to_accept: true,
            has_addon_packs: true,
            scripting_enabled: true,
            vibrant_visuals_force_disabled: true,
            resource_pack_infos: vec![
                ResourcePackEntry {
                    pack_id: Uuid::new_v4(),
                    pack_version: "5.0.0".to_string(),
                    pack_size: 20000,
                    cdn_url: "https://example.com/pack.zip".to_string(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        // Pack count encodes as a single VarInt byte (1 pack) instead of 2 bytes (u16 LE).
        let mut pre_v2168 = BytesMut::new();
        packet.serialize(&mut pre_v2168, 1001).unwrap();
        assert_eq!(buf.len(), pre_v2168.len() - 1);

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.resource_pack_infos.len(), 1);
        assert_eq!(decoded.resource_pack_infos[0].pack_version, "5.0.0");
        assert_eq!(decoded.resource_pack_infos[0].cdn_url, "https://example.com/pack.zip");
    }

    #[test]
    fn test_empty_packet() {
        let packet = ResourcePacksInfoPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePacksInfoPacket::deserialize(&mut read_buf, 729).unwrap();

        assert!(!decoded.forced_to_accept);
        assert!(decoded.resource_pack_infos.is_empty());
    }
}
