//! Disconnect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DisconnectPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/compat/BedrockCompat.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DisconnectPacket.java
//!
//! The only packet that much older clients get, to learn that they have to update. So it also has
//! the formats of versions that nobody can join with.

use crate::wire::prelude::*;

use bytes::{Bytes, BytesMut};

use crate::packet::VersionedPacket;
use crate::types::{ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{Codec, VarInt};

wire_enum! {
    pub enum DisconnectFailReason {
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
        HostSignedOut = 125,
        ScriptWatchdogException = 126,
        ScriptMemoryLimitExceeded = 127,
        StorageLowDuringGameplay = 128,
        StorageFullDuringGameplay = 129,
        LevelStorageCorruption = 130,
        EditionMismatchVanillaToEdu = 131,
        EditionMismatchEduToVanilla = 132,
        EditorMismatchEditorToVanilla = 133,
        EditorMismatchVanillaToEditor = 134,
        DenyListed = 135,
        NonceMissing = 136,
        NonceNotFound = 137,
        NonceExpired = 138,
        NonceNotValid = 139,
        HostDisconnected = 140,
        EditorJoinIntentPolicyFailure = 141,
        NetherNetIdentityNotAllowed = 142,
        InvalidName = 143,
        ExpiredToken = 144,
        HostAcceptsNoTypeOfAuth = 145,
        NotAuthenticatedFastFail = 146,
        EditorNotAllowed = 147,
        MissingStructureData = 148,
        UnsupportedTransport = 149,
        SubClientLoginNotBound = 150,
        SessionRuntimeError = 151,
        SessionInvalidResponse = 152,
        SessionNetworkError = 153,
        SessionServiceError = 154,
        SessionServiceUnavailable = 155,
        SessionThrottled = 156,
        SessionRequestRejected = 157,
        SessionUnknownError = 158,
        BrokenData = 159,
    }
}

/// First version with a reason
const WITH_REASON: i32 = 622;
/// First version with a message for players with a chat filter
const WITH_FILTERED_MESSAGE: i32 = 712;

/// Ends the connection
#[derive(Debug, Clone, Default)]
pub struct DisconnectPacket {
    pub reason: DisconnectFailReason,
    /// Leave the screen with the messages out
    pub message_skipped: bool,
    pub kick_message: String,
    /// The message for players with a chat filter
    pub filtered_message: String,
}

impl DisconnectPacket {
    pub fn with_message(message: impl Into<String>) -> Self {
        Self { kick_message: message.into(), ..Self::default() }
    }
}

impl VersionedPacket for DisconnectPacket {
    fn packet_id() -> u32 {
        5
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= WITH_REASON {
            VarInt::write(&self.reason, buf, version)?;
        }
        buf.write_bool(self.message_skipped);
        if !self.message_skipped {
            buf.write_string(&self.kick_message);
            if version >= WITH_FILTERED_MESSAGE {
                buf.write_string(&self.filtered_message);
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut packet = Self::default();
        if version >= WITH_REASON {
            packet.reason = VarInt::read(buf, version)?;
        }
        packet.message_skipped = buf.read_bool()?;
        if !packet.message_skipped {
            packet.kick_message = buf.read_string()?;
            if version >= WITH_FILTERED_MESSAGE {
                packet.filtered_message = buf.read_string()?;
            }
        }
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The formats of `BedrockCompat.disconnectCompat`
    #[test]
    fn clients_that_are_too_old_can_read_why_they_have_to_leave() {
        let packet =
            DisconnectPacket { reason: DisconnectFailReason::OutdatedClient, ..DisconnectPacket::with_message("old") };
        for (version, expected) in [
            (291, &b"\0\x03old"[..]),
            (621, b"\0\x03old"),
            (622, b"\x46\0\x03old"),
            (711, b"\x46\0\x03old"),
            (712, b"\x46\0\x03old\0"),
            (1001, b"\x46\0\x03old\0"),
            (2260, b"\x46\0\x03old\0"),
        ] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            assert_eq!(&buf[..], expected, "{version}");
            let mut buf = buf.freeze();
            assert_eq!(DisconnectPacket::deserialize(&mut buf, version).unwrap().kick_message, "old");
            assert!(buf.is_empty(), "{version}");
        }
    }
}
