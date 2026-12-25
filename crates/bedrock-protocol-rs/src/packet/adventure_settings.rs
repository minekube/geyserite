//! Adventure settings packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AdventureSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AdventureSettingsPacket.java
//!
//! Packet ID: 55
//! Added in v291
//!
//! Note: Deprecated since 1.19.30 (v553). Use UpdateAbilitiesPacket and
//! UpdateAdventureSettingsPacket instead. However, still used by older clients.

use std::collections::HashSet;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Adventure setting flags
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/AdventureSetting.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdventureSetting {
    // Flags group 1
    WorldImmutable,
    NoPvm,
    NoMvp,
    ShowNameTags,
    AutoJump,
    MayFly,
    NoClip,
    WorldBuilder,
    Flying,
    Muted,

    // Permission flags (group 2)
    Mine,
    DoorsAndSwitches,
    OpenContainers,
    AttackPlayers,
    AttackMobs,
    Operator,
    Teleport,
    Build,
    DefaultLevelPermissions,
}

impl AdventureSetting {
    /// Get the bit position in flags1 (returns None if not in flags1)
    fn flags1_bit(&self) -> Option<u32> {
        match self {
            Self::WorldImmutable => Some(0),
            Self::NoPvm => Some(1),
            Self::NoMvp => Some(2),
            // Bit 3 is unused
            Self::ShowNameTags => Some(4),
            Self::AutoJump => Some(5),
            Self::MayFly => Some(6),
            Self::NoClip => Some(7),
            Self::WorldBuilder => Some(8),
            Self::Flying => Some(9),
            Self::Muted => Some(10),
            _ => None,
        }
    }

    /// Get the bit position in flags2 (returns None if not in flags2)
    fn flags2_bit(&self) -> Option<u32> {
        match self {
            Self::Mine => Some(0),
            Self::DoorsAndSwitches => Some(1),
            Self::OpenContainers => Some(2),
            Self::AttackPlayers => Some(3),
            Self::AttackMobs => Some(4),
            Self::Operator => Some(5),
            // Bit 6 is unused
            Self::Teleport => Some(7),
            Self::Build => Some(8),
            Self::DefaultLevelPermissions => Some(9),
            _ => None,
        }
    }

    /// All settings that can appear in flags1
    fn all_flags1() -> &'static [AdventureSetting] {
        &[
            Self::WorldImmutable,
            Self::NoPvm,
            Self::NoMvp,
            Self::ShowNameTags,
            Self::AutoJump,
            Self::MayFly,
            Self::NoClip,
            Self::WorldBuilder,
            Self::Flying,
            Self::Muted,
        ]
    }

    /// All settings that can appear in flags2
    fn all_flags2() -> &'static [AdventureSetting] {
        &[
            Self::Mine,
            Self::DoorsAndSwitches,
            Self::OpenContainers,
            Self::AttackPlayers,
            Self::AttackMobs,
            Self::Operator,
            Self::Teleport,
            Self::Build,
            Self::DefaultLevelPermissions,
        ]
    }
}

/// Command permission level
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/command/CommandPermission.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum CommandPermission {
    #[default]
    Any = 0,
    GameDirectors = 1,
    Admin = 2,
    Host = 3,
    Owner = 4,
    Internal = 5,
}

impl CommandPermission {
    pub(crate) fn from_id(id: u32) -> Self {
        match id {
            0 => Self::Any,
            1 => Self::GameDirectors,
            2 => Self::Admin,
            3 => Self::Host,
            4 => Self::Owner,
            5 => Self::Internal,
            _ => Self::Any,
        }
    }
}

/// Player permission level
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/PlayerPermission.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum PlayerPermission {
    #[default]
    Visitor = 0,
    Member = 1,
    Operator = 2,
    Custom = 3,
}

impl PlayerPermission {
    pub(crate) fn from_id(id: u32) -> Self {
        match id {
            0 => Self::Visitor,
            1 => Self::Member,
            2 => Self::Operator,
            3 => Self::Custom,
            _ => Self::Visitor,
        }
    }
}

/// Packet ID: 55
///
/// Player adventure settings and permissions.
/// Deprecated since v553 - use UpdateAbilitiesPacket and UpdateAdventureSettingsPacket.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AdventureSettingsPacket.java
#[derive(Debug, Clone, Default)]
pub struct AdventureSettingsPacket {
    /// Set of adventure settings (serialized as two bitfields)
    pub settings: HashSet<AdventureSetting>,
    /// Command permission level
    pub command_permission: CommandPermission,
    /// Player permission level
    pub player_permission: PlayerPermission,
    /// Unique entity ID this applies to
    pub unique_entity_id: i64,
}

impl AdventureSettingsPacket {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if a setting is enabled
    pub fn has_setting(&self, setting: AdventureSetting) -> bool {
        self.settings.contains(&setting)
    }

    /// Enable a setting
    pub fn set_setting(&mut self, setting: AdventureSetting) {
        self.settings.insert(setting);
    }

    /// Disable a setting
    pub fn clear_setting(&mut self, setting: AdventureSetting) {
        self.settings.remove(&setting);
    }
}

impl VersionedPacket for AdventureSettingsPacket {
    fn packet_id() -> u32 {
        55
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Build flags1 bitfield
        let mut flags1: u32 = 0;
        for setting in &self.settings {
            if let Some(bit) = setting.flags1_bit() {
                flags1 |= 1 << bit;
            }
        }

        // Build flags2 bitfield
        let mut flags2: u32 = 0;
        for setting in &self.settings {
            if let Some(bit) = setting.flags2_bit() {
                flags2 |= 1 << bit;
            }
        }

        buf.write_unsigned_var_int(flags1);
        buf.write_unsigned_var_int(self.command_permission as u32);
        buf.write_unsigned_var_int(flags2);
        buf.write_unsigned_var_int(self.player_permission as u32);
        buf.write_unsigned_var_int(0); // Useless field
        buf.put_i64_le(self.unique_entity_id);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let flags1 = buf.read_unsigned_var_int()?;
        let command_permission = CommandPermission::from_id(buf.read_unsigned_var_int()?);
        let flags2 = buf.read_unsigned_var_int()?;
        let player_permission = PlayerPermission::from_id(buf.read_unsigned_var_int()?);
        let _useless = buf.read_unsigned_var_int()?;

        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let unique_entity_id = buf.get_i64_le();

        // Decode flags1 into settings
        let mut settings = HashSet::new();
        for setting in AdventureSetting::all_flags1() {
            if let Some(bit) = setting.flags1_bit() {
                if (flags1 & (1 << bit)) != 0 {
                    settings.insert(*setting);
                }
            }
        }

        // Decode flags2 into settings
        for setting in AdventureSetting::all_flags2() {
            if let Some(bit) = setting.flags2_bit() {
                if (flags2 & (1 << bit)) != 0 {
                    settings.insert(*setting);
                }
            }
        }

        Ok(Self {
            settings,
            command_permission,
            player_permission,
            unique_entity_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adventure_settings_roundtrip() {
        let mut original = AdventureSettingsPacket::new();
        original.set_setting(AdventureSetting::MayFly);
        original.set_setting(AdventureSetting::Flying);
        original.set_setting(AdventureSetting::Build);
        original.command_permission = CommandPermission::Admin;
        original.player_permission = PlayerPermission::Operator;
        original.unique_entity_id = 12345;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AdventureSettingsPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.has_setting(AdventureSetting::MayFly));
        assert!(decoded.has_setting(AdventureSetting::Flying));
        assert!(decoded.has_setting(AdventureSetting::Build));
        assert!(!decoded.has_setting(AdventureSetting::NoClip));
        assert_eq!(decoded.command_permission, CommandPermission::Admin);
        assert_eq!(decoded.player_permission, PlayerPermission::Operator);
        assert_eq!(decoded.unique_entity_id, 12345);
    }

    #[test]
    fn test_empty_settings() {
        let original = AdventureSettingsPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AdventureSettingsPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.settings.is_empty());
        assert_eq!(decoded.command_permission, CommandPermission::Any);
        assert_eq!(decoded.player_permission, PlayerPermission::Visitor);
    }

    #[test]
    fn test_all_flags1_settings() {
        let mut original = AdventureSettingsPacket::new();
        for setting in AdventureSetting::all_flags1() {
            original.set_setting(*setting);
        }

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AdventureSettingsPacket::deserialize(&mut read_buf, 291).unwrap();

        for setting in AdventureSetting::all_flags1() {
            assert!(decoded.has_setting(*setting), "Missing setting {setting:?}");
        }
    }
}
