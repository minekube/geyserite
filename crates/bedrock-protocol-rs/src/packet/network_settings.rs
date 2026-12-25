//! Network settings packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/NetworkSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/NetworkSettingsPacket.java
//!
//!
//! Sent by the server in response to RequestNetworkSettingsPacket.
//! Configures compression settings for the connection.

use crate::wire::prelude::*;

wire_enum! {
    pub enum PacketCompressionAlgorithm {
        ZLib = 0,
        Snappy = 1,
        None = 2,
    }
}

wire_enum! {
    pub enum SctpRecoveryProfile {
        Default = 0,
        Fast = 1,
        Balanced = 2,
    }
}

/// How the packets after this one are compressed
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 143, internal = true)]
pub struct NetworkSettingsPacket {
    pub compression_threshold: u16,
    #[wire(U16Le)]
    pub compression_algorithm: PacketCompressionAlgorithm,
    pub client_throttle_enabled: bool,
    pub client_throttle_threshold: u8,
    pub client_throttle_scalar: f32,
    #[since(2259)]
    #[wire(U8)]
    pub sctp_recovery_profile: SctpRecoveryProfile,
}
