//! Play status packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayStatusPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayStatusPacket.java
//!
//! This packet is sent by the server to indicate connection status.
//! Packet ID: 2

use bedrock_protocol_macros::BedrockPacket;

/// Play status values
///
/// Ported from: PlayStatusPacket.Status enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum PlayStatus {
    /// Sent to confirm login success and move onto resource pack sequence
    #[default]
    LoginSuccess = 0,
    /// Displays outdated client disconnection screen
    LoginFailedClientOld = 1,
    /// Displays outdated server disconnection screen
    LoginFailedServerOld = 2,
    /// Spawns player into the world
    PlayerSpawn = 3,
    /// Invalid tenant
    LoginFailedInvalidTenant = 4,
    /// Sent when an Education Edition client joins a Bedrock server
    LoginFailedEditionMismatchEduToVanilla = 5,
    /// Sent when a Bedrock client joins an Education server
    LoginFailedEditionMismatchVanillaToEdu = 6,
    /// Sent to a split screen player when the server is full
    FailedServerFullSubClient = 7,
    /// Editor to vanilla mismatch
    EditorToVanillaMismatch = 8,
    /// Vanilla to editor mismatch
    VanillaToEditorMismatch = 9,
}

impl TryFrom<i32> for PlayStatus {
    type Error = crate::types::ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PlayStatus::LoginSuccess),
            1 => Ok(PlayStatus::LoginFailedClientOld),
            2 => Ok(PlayStatus::LoginFailedServerOld),
            3 => Ok(PlayStatus::PlayerSpawn),
            4 => Ok(PlayStatus::LoginFailedInvalidTenant),
            5 => Ok(PlayStatus::LoginFailedEditionMismatchEduToVanilla),
            6 => Ok(PlayStatus::LoginFailedEditionMismatchVanillaToEdu),
            7 => Ok(PlayStatus::FailedServerFullSubClient),
            8 => Ok(PlayStatus::EditorToVanillaMismatch),
            9 => Ok(PlayStatus::VanillaToEditorMismatch),
            _ => Err(crate::types::ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Packet ID: 2
///
/// Sent by server to indicate connection/login status.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayStatusPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 2, internal = true)]
pub struct PlayStatusPacket {
    /// The status uses big-endian i32 (not VarInt)
    #[wire(I32Be)]
    pub status: PlayStatus,
}

impl PlayStatusPacket {
    /// Create a login success status
    pub fn login_success() -> Self {
        Self {
            status: PlayStatus::LoginSuccess,
        }
    }

    /// Create a player spawn status
    pub fn player_spawn() -> Self {
        Self {
            status: PlayStatus::PlayerSpawn,
        }
    }

    /// Create a login failed (client outdated) status
    pub fn login_failed_client_old() -> Self {
        Self {
            status: PlayStatus::LoginFailedClientOld,
        }
    }

    /// Create a login failed (server outdated) status
    pub fn login_failed_server_old() -> Self {
        Self {
            status: PlayStatus::LoginFailedServerOld,
        }
    }
}

crate::wire::wire_id!(PlayStatus: i32);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_play_status_roundtrip() {
        let original = PlayStatusPacket::login_success();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        // Should be exactly 4 bytes (big-endian i32)
        assert_eq!(buf.len(), 4);

        let mut read_buf = buf.freeze();
        let decoded = PlayStatusPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.status, PlayStatus::LoginSuccess);
    }

    #[test]
    fn test_play_status_player_spawn() {
        let original = PlayStatusPacket::player_spawn();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayStatusPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.status, PlayStatus::PlayerSpawn);
    }
}
