//! New packet types introduced at protocol v944 (Minecraft 1.26.10)
//!
//! These four packet types are registered for the first time in `Bedrock_v944.java`
//! and are self-contained (no version history below v944 to reconcile), so each gets
//! a single, non-version-conditional implementation here.
//!
//! Two other packets registered at v944 - `SyncWorldClocksPacket` (344) and
//! `ClientboundAttributeLayerSyncPacket` (345) - are intentionally NOT ported here.
//! Both are `PacketRecipient.CLIENT`-only (server-to-client), both are explicitly
//! documented "(Currently disabled)" in their upstream Javadoc, and Geyser's Java
//! source (checked at GeyserMC/Geyser@b728af2e8, the commit that registers
//! `Bedrock_v944.CODEC`) never constructs or sends either type. Their payload types
//! (`SyncWorldClocksPayload`, `AttributeLayerSyncPayload`) are deep polymorphic
//! structures with no wire-format value until Geyser actually uses them - matching
//! the "Geyser-driven, not dependency-driven" porting rule (see `upstream/CLAUDE.md`).
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/{ResourcePacksReadyForValidationPacket,LocatorBarPacket,PartyChangedPacket,ServerboundDataDrivenScreenClosedPacket}.java
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

// ============================================================================
// ResourcePacksReadyForValidationPacket (ID 340, serverbound)
// ============================================================================

/// Packet ID: 340 (since v944)
///
/// Used to inform the server that the client has finished loading all resource
/// packs. Carries no fields.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePacksReadyForValidationPacket.java
#[derive(Debug, Clone, Default)]
pub struct ResourcePacksReadyForValidationPacket;

impl ResourcePacksReadyForValidationPacket {
    pub const PACKET_ID: u32 = 340;
}

impl BedrockPacket for ResourcePacksReadyForValidationPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePacksReadyForValidation
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ResourcePacksReadyForValidationPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, _buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        Ok(())
    }

    fn deserialize(_buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        Ok(Self)
    }
}

// ============================================================================
// PartyChangedPacket (ID 342, serverbound)
// ============================================================================

/// Party metadata attached to `PartyChangedPacket`.
///
/// `is_party_leader` is added by `PartyChangedSerializer_v975` and is not
/// present on the v944 wire.
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PartyChangedPacket.java (PartyInfo)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartyInfo {
    pub party_id: String,
    pub is_party_leader: bool,
}

/// Packet ID: 342 (since v944)
///
/// Sent by the client to provide additional client metadata.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PartyChangedPacket.java
#[derive(Debug, Clone, Default)]
pub struct PartyChangedPacket {
    pub party: Option<PartyInfo>,
}

impl PartyChangedPacket {
    pub const PACKET_ID: u32 = 342;
}

impl BedrockPacket for PartyChangedPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PartyChanged
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for PartyChangedPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        match &self.party {
            Some(party) => {
                buf.put_u8(1);
                buf.write_string(&party.party_id);
                if version >= 975 {
                    buf.put_u8(party.is_party_leader as u8);
                }
            }
            None => buf.put_u8(0),
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        let party = if buf.get_u8() != 0 {
            Some(PartyInfo {
                party_id: buf.read_string()?,
                is_party_leader: if version >= 975 {
                    buf.read_bool()?
                } else {
                    false
                },
            })
        } else {
            None
        };
        Ok(Self { party })
    }
}

// ============================================================================
// ServerboundDataDrivenScreenClosedPacket (ID 343, serverbound)
// ============================================================================

/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDataDrivenScreenClosedPacket.java (CloseReason)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataDrivenScreenCloseReason {
    #[default]
    ProgrammaticClose,
    ProgrammaticCloseAll,
    ClientCanceled,
    UserBusy,
    InvalidForm,
}

impl DataDrivenScreenCloseReason {
    /// Wire strings, in enum-ordinal order. Matches `ServerboundDataDrivenScreenClosedSerializer_v944.CLOSE_REASONS`.
    const WIRE_NAMES: [&'static str; 5] = [
        "programmaticclose",
        "programmaticcloseall",
        "clientcanceled",
        "userbusy",
        "invalidform",
    ];

    fn to_wire_name(self) -> &'static str {
        Self::WIRE_NAMES[self as usize]
    }

    fn from_wire_name(name: &str) -> Result<Self, ProtocolError> {
        match Self::WIRE_NAMES.iter().position(|&n| n == name) {
            Some(0) => Ok(Self::ProgrammaticClose),
            Some(1) => Ok(Self::ProgrammaticCloseAll),
            Some(2) => Ok(Self::ClientCanceled),
            Some(3) => Ok(Self::UserBusy),
            Some(4) => Ok(Self::InvalidForm),
            _ => Err(ProtocolError::DeserializeError(format!(
                "Unknown DataDrivenScreenCloseReason: {name}"
            ))),
        }
    }
}

/// Packet ID: 343 (since v944)
///
/// Sent from the client to the server when a data driven screen is closed.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerboundDataDrivenScreenClosedPacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerboundDataDrivenScreenClosedPacket {
    pub form_id: u32,
    pub close_reason: DataDrivenScreenCloseReason,
}

impl ServerboundDataDrivenScreenClosedPacket {
    pub const PACKET_ID: u32 = 343;
}

impl BedrockPacket for ServerboundDataDrivenScreenClosedPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ServerboundDataDrivenScreenClosed
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ServerboundDataDrivenScreenClosedPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        buf.put_u32_le(self.form_id);
        buf.write_string(self.close_reason.to_wire_name());
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let form_id = buf.get_u32_le();
        let close_reason = DataDrivenScreenCloseReason::from_wire_name(&buf.read_string()?)?;
        Ok(Self {
            form_id,
            close_reason,
        })
    }
}

// ============================================================================
// LocatorBarPacket (ID 341, clientbound)
// ============================================================================

/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LocatorBarPacket.java (Action)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocatorBarAction {
    #[default]
    None,
    Add,
    Remove,
    Update,
}

impl LocatorBarAction {
    fn from_ordinal(ordinal: u8) -> Result<Self, ProtocolError> {
        match ordinal {
            0 => Ok(Self::None),
            1 => Ok(Self::Add),
            2 => Ok(Self::Remove),
            3 => Ok(Self::Update),
            other => Err(ProtocolError::DeserializeError(format!(
                "Unknown LocatorBarAction ordinal: {other}"
            ))),
        }
    }
}

/// World-space anchor for a locator bar waypoint.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/LocatorBarWaypoint.java (WorldPosition)
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LocatorBarWorldPosition {
    pub position: (f32, f32, f32),
    pub dimension: i32,
}

/// Ported from: org/cloudburstmc/protocol/bedrock/data/LocatorBarWaypoint.java
///
/// v975 replaces the v944 `texture_id` field with `texture_path` and
/// `icon_size`.
#[derive(Debug, Clone, Default)]
pub struct LocatorBarWaypoint {
    pub update_flag: i32,
    pub visible: Option<bool>,
    pub world_position: Option<LocatorBarWorldPosition>,
    /// Deprecated upstream since v975, but this is the v944 wire format.
    pub texture_id: Option<i32>,
    pub texture_path: Option<String>,
    pub icon_size: Option<(f32, f32)>,
    /// Packed ARGB, matching `java.awt.Color.getRGB()`.
    pub color: Option<u32>,
    pub client_position_authority: Option<bool>,
    pub entity_unique_id: Option<i64>,
}

/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LocatorBarPacket.java (Payload)
#[derive(Debug, Clone, Default)]
pub struct LocatorBarPayload {
    pub group_handle: Uuid,
    pub waypoint: LocatorBarWaypoint,
    pub action_flag: LocatorBarAction,
}

/// Packet ID: 341 (since v944)
///
/// Syncs LocatorBar changes on the server with the client.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LocatorBarPacket.java
#[derive(Debug, Clone, Default)]
pub struct LocatorBarPacket {
    pub waypoints: Vec<LocatorBarPayload>,
}

impl LocatorBarPacket {
    pub const PACKET_ID: u32 = 341;
    /// Matches `LocatorBarSerializer_v944.deserialize`'s max-count guard.
    const MAX_WAYPOINTS: usize = 40000;
}

impl BedrockPacket for LocatorBarPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::LocatorBar
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn write_waypoint(buf: &mut BytesMut, waypoint: &LocatorBarWaypoint, version: i32) {
    buf.put_i32_le(waypoint.update_flag);

    match waypoint.visible {
        Some(v) => {
            buf.put_u8(1);
            buf.put_u8(if v { 1 } else { 0 });
        }
        None => buf.put_u8(0),
    }

    match &waypoint.world_position {
        Some(pos) => {
            buf.put_u8(1);
            buf.put_f32_le(pos.position.0);
            buf.put_f32_le(pos.position.1);
            buf.put_f32_le(pos.position.2);
            buf.write_var_int(pos.dimension);
        }
        None => buf.put_u8(0),
    }

    if version >= 975 {
        match &waypoint.texture_path {
            Some(path) => {
                buf.put_u8(1);
                buf.write_string(path);
            }
            None => buf.put_u8(0),
        }
        match waypoint.icon_size {
            Some((x, y)) => {
                buf.put_u8(1);
                buf.put_f32_le(x);
                buf.put_f32_le(y);
            }
            None => buf.put_u8(0),
        }
    } else {
    match waypoint.texture_id {
        Some(id) => {
            buf.put_u8(1);
            buf.put_i32_le(id);
        }
        None => buf.put_u8(0),
    }
    }

    match waypoint.color {
        Some(c) => {
            buf.put_u8(1);
            buf.put_u32_le(c);
        }
        None => buf.put_u8(0),
    }

    match waypoint.client_position_authority {
        Some(v) => {
            buf.put_u8(1);
            buf.put_u8(if v { 1 } else { 0 });
        }
        None => buf.put_u8(0),
    }

    match waypoint.entity_unique_id {
        Some(id) => {
            buf.put_u8(1);
            buf.write_var_long(id);
        }
        None => buf.put_u8(0),
    }
}

fn read_waypoint(buf: &mut Bytes, version: i32) -> Result<LocatorBarWaypoint, ProtocolError> {
    if buf.remaining() < 5 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let update_flag = buf.get_i32_le();

    let visible = if buf.get_u8() != 0 {
        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        Some(buf.get_u8() != 0)
    } else {
        None
    };

    let world_position = if buf.has_remaining() && buf.get_u8() != 0 {
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let x = buf.get_f32_le();
        let y = buf.get_f32_le();
        let z = buf.get_f32_le();
        let dimension = buf.read_var_int()?;
        Some(LocatorBarWorldPosition {
            position: (x, y, z),
            dimension,
        })
    } else {
        None
    };

    let (texture_id, texture_path, icon_size) = if version >= 975 {
        let texture_path = if buf.read_bool()? {
            Some(buf.read_string()?)
        } else {
            None
        };
        let icon_size = if buf.read_bool()? {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            Some((buf.get_f32_le(), buf.get_f32_le()))
        } else {
            None
        };
        (None, texture_path, icon_size)
    } else {
        let texture_id = if buf.read_bool()? {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Some(buf.get_i32_le())
    } else {
        None
    };
        (texture_id, None, None)
    };

    let color = if buf.has_remaining() && buf.get_u8() != 0 {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Some(buf.get_u32_le())
    } else {
        None
    };

    let client_position_authority = if buf.has_remaining() && buf.get_u8() != 0 {
        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        Some(buf.get_u8() != 0)
    } else {
        None
    };

    let entity_unique_id = if buf.has_remaining() && buf.get_u8() != 0 {
        Some(buf.read_var_long()?)
    } else {
        None
    };

    Ok(LocatorBarWaypoint {
        update_flag,
        visible,
        world_position,
        texture_id,
        texture_path,
        icon_size,
        color,
        client_position_authority,
        entity_unique_id,
    })
}

impl VersionedPacket for LocatorBarPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.waypoints.len() as u32);
        for payload in &self.waypoints {
            buf.write_uuid(&payload.group_handle);
            write_waypoint(buf, &payload.waypoint, version);
            buf.put_u8(payload.action_flag as u8);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let len = buf.read_unsigned_var_int()? as usize;
        if len > Self::MAX_WAYPOINTS {
            return Err(ProtocolError::DeserializeError(format!(
                "LocatorBarPacket waypoint count {len} exceeds max {}",
                Self::MAX_WAYPOINTS
            )));
        }
        let mut waypoints = Vec::with_capacity(len);
        for _ in 0..len {
            let group_handle = buf.read_uuid()?;
            let waypoint = read_waypoint(buf, version)?;
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            let action_flag = LocatorBarAction::from_ordinal(buf.get_u8())?;
            waypoints.push(LocatorBarPayload {
                group_handle,
                waypoint,
                action_flag,
            });
        }
        Ok(Self { waypoints })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_resource_packs_ready_for_validation() {
        let original = ResourcePacksReadyForValidationPacket;
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 944).unwrap();
        assert!(buf.is_empty());

        let mut read_buf = buf.freeze();
        ResourcePacksReadyForValidationPacket::deserialize(&mut read_buf, 944).unwrap();
    }

    #[test]
    fn test_roundtrip_party_changed_present() {
        let original = PartyChangedPacket {
            party: Some(PartyInfo {
                party_id: "party-123".to_string(),
                is_party_leader: false,
            }),
        };
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PartyChangedPacket::deserialize(&mut read_buf, 944).unwrap();
        assert_eq!(decoded.party.unwrap().party_id, "party-123");
    }

    #[test]
    fn test_roundtrip_party_changed_absent() {
        let original = PartyChangedPacket { party: None };
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PartyChangedPacket::deserialize(&mut read_buf, 944).unwrap();
        assert!(decoded.party.is_none());
    }

    #[test]
    fn test_v975_party_leader_is_appended() {
        let packet = PartyChangedPacket {
            party: Some(PartyInfo {
                party_id: "party".to_owned(),
                is_party_leader: true,
            }),
        };
        let mut pre_v975 = BytesMut::new();
        packet.serialize(&mut pre_v975, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_eq!(v975.len(), pre_v975.len() + 1);
        assert!(
            PartyChangedPacket::deserialize(&mut v975.freeze(), 975)
                .unwrap()
                .party
                .unwrap()
                .is_party_leader
        );
    }

    #[test]
    fn test_roundtrip_serverbound_data_driven_screen_closed_all_reasons() {
        for reason in [
            DataDrivenScreenCloseReason::ProgrammaticClose,
            DataDrivenScreenCloseReason::ProgrammaticCloseAll,
            DataDrivenScreenCloseReason::ClientCanceled,
            DataDrivenScreenCloseReason::UserBusy,
            DataDrivenScreenCloseReason::InvalidForm,
        ] {
            let original = ServerboundDataDrivenScreenClosedPacket {
                form_id: 42,
                close_reason: reason,
            };
            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 944).unwrap();

            let mut read_buf = buf.freeze();
            let decoded =
                ServerboundDataDrivenScreenClosedPacket::deserialize(&mut read_buf, 944).unwrap();
            assert_eq!(decoded.form_id, 42);
            assert_eq!(decoded.close_reason, reason);
        }
    }

    #[test]
    fn test_roundtrip_locator_bar_empty() {
        let original = LocatorBarPacket { waypoints: vec![] };
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LocatorBarPacket::deserialize(&mut read_buf, 944).unwrap();
        assert!(decoded.waypoints.is_empty());
    }

    #[test]
    fn test_roundtrip_locator_bar_full_waypoint() {
        let original = LocatorBarPacket {
            waypoints: vec![LocatorBarPayload {
                group_handle: Uuid::from_u128(0x1234_5678_9abc_def0_1234_5678_9abc_def0),
                waypoint: LocatorBarWaypoint {
                    update_flag: -7,
                    visible: Some(true),
                    world_position: Some(LocatorBarWorldPosition {
                        position: (1.5, -2.25, 100.0),
                        dimension: 1,
                    }),
                    texture_id: Some(5),
                    texture_path: None,
                    icon_size: None,
                    color: Some(0xFF00FF00),
                    client_position_authority: Some(false),
                    entity_unique_id: Some(-999),
                },
                action_flag: LocatorBarAction::Update,
            }],
        };
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LocatorBarPacket::deserialize(&mut read_buf, 944).unwrap();
        assert_eq!(decoded.waypoints.len(), 1);
        let w = &decoded.waypoints[0];
        assert_eq!(w.group_handle, original.waypoints[0].group_handle);
        assert_eq!(w.waypoint.update_flag, -7);
        assert_eq!(w.waypoint.visible, Some(true));
        assert_eq!(
            w.waypoint.world_position,
            Some(LocatorBarWorldPosition {
                position: (1.5, -2.25, 100.0),
                dimension: 1,
            })
        );
        assert_eq!(w.waypoint.texture_id, Some(5));
        assert_eq!(w.waypoint.color, Some(0xFF00FF00));
        assert_eq!(w.waypoint.client_position_authority, Some(false));
        assert_eq!(w.waypoint.entity_unique_id, Some(-999));
        assert_eq!(w.action_flag, LocatorBarAction::Update);
    }

    #[test]
    fn test_roundtrip_locator_bar_all_none_optionals() {
        let original = LocatorBarPacket {
            waypoints: vec![LocatorBarPayload {
                group_handle: Uuid::nil(),
                waypoint: LocatorBarWaypoint {
                    update_flag: 0,
                    visible: None,
                    world_position: None,
                    texture_id: None,
                    texture_path: None,
                    icon_size: None,
                    color: None,
                    client_position_authority: None,
                    entity_unique_id: None,
                },
                action_flag: LocatorBarAction::None,
            }],
        };
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 944).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LocatorBarPacket::deserialize(&mut read_buf, 944).unwrap();
        let w = &decoded.waypoints[0];
        assert!(w.waypoint.visible.is_none());
        assert!(w.waypoint.world_position.is_none());
        assert!(w.waypoint.texture_id.is_none());
        assert!(w.waypoint.color.is_none());
        assert!(w.waypoint.client_position_authority.is_none());
        assert!(w.waypoint.entity_unique_id.is_none());
        assert_eq!(w.action_flag, LocatorBarAction::None);
    }

    #[test]
    fn test_v975_locator_bar_texture_path_and_icon_size() {
        let original = LocatorBarPacket {
            waypoints: vec![LocatorBarPayload {
                group_handle: Uuid::nil(),
                waypoint: LocatorBarWaypoint {
                    texture_path: Some("textures/ui/waypoint".to_owned()),
                    icon_size: Some((16.0, 24.0)),
                    ..Default::default()
                },
                action_flag: LocatorBarAction::Add,
            }],
        };
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 975).unwrap();
        let decoded = LocatorBarPacket::deserialize(&mut buf.freeze(), 975).unwrap();
        assert_eq!(
            decoded.waypoints[0].waypoint.texture_path.as_deref(),
            Some("textures/ui/waypoint")
        );
        assert_eq!(decoded.waypoints[0].waypoint.icon_size, Some((16.0, 24.0)));
    }
}
