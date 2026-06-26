//! Disconnect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DisconnectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DisconnectPacket.java
//!
//! Packet ID: 5
//!
//! Tier 2 packet: Uses conditional serialization based on messageSkipped.
//! - v291: messageSkipped, then kickMessage if not skipped
//! - v622+: reason (VarInt), then v291 logic
//! - v712+: adds filteredMessage when not skipped

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Disconnect failure reasons
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/DisconnectFailReason.java
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum DisconnectFailReason {
    #[default]
    Unknown = 0,
    CantConnectNoInternet = 1,
    NoPermissions = 2,
    UnrecoverableError = 3,
    ThirdPartyBlocked = 4,
    ThirdPartyNoInternet = 5,
    ThirdPartyBadIp = 6,
    ThirdPartyNoServerOrServerLocked = 7,
    VersionMismatch = 8,
    SkinIssue = 9,
    InviteSessionNotFound = 10,
    EduLevelSettingsMissing = 11,
    LocalServerNotFound = 12,
    LegacyDisconnect = 13,
    UserLeaveGameAttempted = 14,
    PlatformLockedSkinsError = 15,
    RealmsWorldUnassigned = 16,
    RealmsServerCantConnect = 17,
    RealmsServerHidden = 18,
    RealmsServerDisabledBeta = 19,
    RealmsServerDisabled = 20,
    CrossPlatformDisabled = 21,
    CantConnect = 22,
    SessionNotFound = 23,
    ClientSettingsIncompatibleWithServer = 24,
    ServerFull = 25,
    InvalidPlatformSkin = 26,
    EditionVersionMismatch = 27,
    EditionMismatch = 28,
    LevelNewerThanExeVersion = 29,
    NoFailOccurred = 30,
    BannedSkin = 31,
    Timeout = 32,
    ServerNotFound = 33,
    OutdatedServer = 34,
    OutdatedClient = 35,
    NoPremiumPlatform = 36,
    MultiplayerDisabled = 37,
    NoWifi = 38,
    WorldCorruption = 39,
    NoReason = 40,
    Disconnected = 41,
    InvalidPlayer = 42,
    LoggedInOtherLocation = 43,
    ServerIdConflict = 44,
    NotAllowed = 45,
    NotAuthenticated = 46,
    InvalidTenant = 47,
    UnknownPacket = 48,
    UnexpectedPacket = 49,
    InvalidCommandRequestPacket = 50,
    HostSuspended = 51,
    LoginPacketNoRequest = 52,
    LoginPacketNoCert = 53,
    MissingClient = 54,
    Kicked = 55,
    KickedForExploit = 56,
    KickedForIdle = 57,
    ResourcePackProblem = 58,
    IncompatiblePack = 59,
    OutOfStorage = 60,
    InvalidLevel = 61,
    DisconnectPacketDeprecated = 62,
    BlockMismatch = 63,
    InvalidHeights = 64,
    InvalidWidths = 65,
    ConnectionLost = 66,
    ZombieConnection = 67,
    Shutdown = 68,
    ReasonNotSet = 69,
    LoadingStateTimeout = 70,
    ResourcePackLoadingFailed = 71,
    SearchingForSessionLoadingScreenFailed = 72,
    ConnProtocolVersion = 73,
    SubsystemStatusError = 74,
    EmptyAuthFromDiscovery = 75,
    EmptyUrlFromDiscovery = 76,
    ExpiredAuthFromDiscovery = 77,
    UnknownSignalServiceSignInFailure = 78,
    XblJoinLobbyFailure = 79,
    UnspecifiedClientInstanceDisconnection = 80,
    ConnSessionNotFound = 81,
    ConnCreatePeerConnection = 82,
    ConnIce = 83,
    ConnConnectRequest = 84,
    ConnConnectResponse = 85,
    ConnNegotiationTimeout = 86,
    ConnInactivityTimeout = 87,
    StaleConnectionBeingReplaced = 88,
    RealmsSessionNotFoundDeprecated = 89,
    BadPacket = 90,
    ConnFailedToCreateOffer = 91,
    ConnFailedToCreateAnswer = 92,
    ConnFailedToSetLocalDescription = 93,
    ConnFailedToSetRemoteDescription = 94,
    ConnNegotiationTimeoutWaitingForResponse = 95,
    ConnNegotiationTimeoutWaitingForAccept = 96,
    ConnIncomingConnectionIgnored = 97,
    ConnSignalingParsingFailure = 98,
    ConnSignalingUnknownError = 99,
    ConnSignalingUnicastDeliveryFailed = 100,
    ConnSignalingBroadcastDeliveryFailed = 101,
    ConnSignalingGenericDeliveryFailed = 102,
    EditorMismatchEditorWorld = 103,
    EditorMismatchVanillaWorld = 104,
    WorldTransferNotPrimaryClient = 105,
    ServerShutdown = 106,
    GameSetupCancelled = 107,
    GameSetupFailed = 108,
    NoVenue = 109,
    ConnSignalingSignInFailed = 110,
    SessionAccessDenied = 111,
    ServiceSignInIssue = 112,
    ConnNoSignalingChannel = 113,
    ConnNotLoggedIn = 114,
    ConnClientSignalingError = 115,
    SubClientLoginDisabled = 116,
    DeepLinkTryingToOpenDemoWorldWhileSignedIn = 117,
    AsyncJoinTaskDenied = 118,
    RealmsTimelineRequired = 119,
    GuestWithoutHost = 120,
    FailedToJoinExperience = 121,
    NetherNetDataChannelClosed = 122,
    DiscoveryEnvironmentMismatch = 123,
    HostWithoutKeys = 124,
    /// @since v924
    HostSignedOut = 125,
    /// @since v924
    ScriptWatchdogException = 126,
    /// @since v924
    ScriptMemoryLimitExceeded = 127,
    /// @since v924
    StorageLowDuringGameplay = 128,
    /// @since v924
    StorageFullDuringGameplay = 129,
    /// @since v924
    LevelStorageCorruption = 130,
    /// @since v924
    EditionMismatchVanillaToEdu = 131,
    /// @since v924
    EditionMismatchEduToVanilla = 132,
    /// @since v924
    EditorMismatchEditorToVanilla = 133,
    /// @since v924
    EditorMismatchVanillaToEditor = 134,
    /// @since v924
    DenyListed = 135,
}

impl From<i32> for DisconnectFailReason {
    fn from(value: i32) -> Self {
        // For safety, map unknown values to Unknown
        if (0..=135).contains(&value) {
            // Safe transmute since we've verified the range
            unsafe { std::mem::transmute(value) }
        } else {
            DisconnectFailReason::Unknown
        }
    }
}

impl From<DisconnectFailReason> for i32 {
    fn from(value: DisconnectFailReason) -> Self {
        value as i32
    }
}

/// Packet ID: 5
///
/// Sent to disconnect a client from the server.
/// Contains an optional kick message and reason.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/DisconnectPacket.java
#[derive(Debug, Clone, Default)]
pub struct DisconnectPacket {
    /// The reason for disconnection (v622+)
    pub reason: DisconnectFailReason,

    /// Whether the message is skipped (no kick message displayed)
    pub message_skipped: bool,

    /// The kick message to display to the player
    pub kick_message: String,

    /// The filtered version of the kick message (v712+)
    pub filtered_message: String,
}

impl DisconnectPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 5;

    /// Create a disconnect packet with a message
    pub fn with_message(message: impl Into<String>) -> Self {
        Self {
            reason: DisconnectFailReason::Unknown,
            message_skipped: false,
            kick_message: message.into(),
            filtered_message: String::new(),
        }
    }

    /// Create a disconnect packet with reason and message
    pub fn with_reason_and_message(
        reason: DisconnectFailReason,
        message: impl Into<String>,
    ) -> Self {
        Self {
            reason,
            message_skipped: false,
            kick_message: message.into(),
            filtered_message: String::new(),
        }
    }

    /// Create a disconnect packet without a message
    pub fn without_message(reason: DisconnectFailReason) -> Self {
        Self {
            reason,
            message_skipped: true,
            kick_message: String::new(),
            filtered_message: String::new(),
        }
    }

    /// Create a simple disconnect packet (common case)
    pub fn kick(message: impl Into<String>) -> Self {
        Self {
            reason: DisconnectFailReason::Kicked,
            message_skipped: false,
            kick_message: message.into(),
            filtered_message: String::new(),
        }
    }
}

impl BedrockPacket for DisconnectPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Disconnect
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for DisconnectPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v622+: Write reason first
        if version >= 622 {
            buf.write_var_int(self.reason as i32);
        }

        // Write message skipped flag
        buf.write_bool(self.message_skipped);

        // Write messages if not skipped
        if !self.message_skipped {
            buf.write_string(&self.kick_message);

            // v712+: Write filtered message
            if version >= 712 {
                buf.write_string(&self.filtered_message);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // v622+: Read reason first
        let reason = if version >= 622 {
            DisconnectFailReason::from(buf.read_var_int()?)
        } else {
            DisconnectFailReason::Unknown
        };

        // Read message skipped flag
        let message_skipped = buf.read_bool()?;

        // Read messages if not skipped
        let (kick_message, filtered_message) = if !message_skipped {
            let kick_message = buf.read_string()?;

            // v712+: Read filtered message
            let filtered_message = if version >= 712 {
                buf.read_string()?
            } else {
                String::new()
            };

            (kick_message, filtered_message)
        } else {
            (String::new(), String::new())
        };

        Ok(Self {
            reason,
            message_skipped,
            kick_message,
            filtered_message,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = DisconnectPacket::with_message("Connection lost");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DisconnectPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(!decoded.message_skipped);
        assert_eq!(decoded.kick_message, "Connection lost");
        // Reason not written in v291
        assert_eq!(decoded.reason, DisconnectFailReason::Unknown);
    }

    #[test]
    fn test_roundtrip_v622() {
        let original = DisconnectPacket::with_reason_and_message(
            DisconnectFailReason::Kicked,
            "You have been kicked",
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 622).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DisconnectPacket::deserialize(&mut read_buf, 622).unwrap();

        assert_eq!(decoded.reason, DisconnectFailReason::Kicked);
        assert!(!decoded.message_skipped);
        assert_eq!(decoded.kick_message, "You have been kicked");
    }

    #[test]
    fn test_roundtrip_v712_with_filtered() {
        let mut original = DisconnectPacket::kick("Bad word here");
        original.filtered_message = "*** word here".to_string();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DisconnectPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.kick_message, "Bad word here");
        assert_eq!(decoded.filtered_message, "*** word here");
    }

    #[test]
    fn test_message_skipped() {
        let original = DisconnectPacket::without_message(DisconnectFailReason::Timeout);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 622).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DisconnectPacket::deserialize(&mut read_buf, 622).unwrap();

        assert!(decoded.message_skipped);
        assert_eq!(decoded.reason, DisconnectFailReason::Timeout);
        assert!(decoded.kick_message.is_empty());
    }
}
