//! Transfer packet
//!
//! Sends a player to another server.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TransferPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TransferPacket.java

use crate::types::GatheringsConfigurationJoinInfo;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 85, internal = true)]
pub struct TransferPacket {
    pub address: String,
    pub port: u16,
    pub reload_world: bool,
    #[since(2168)]
    pub gatherings_configuration: Option<GatheringsConfigurationJoinInfo>,
    #[since(2259)]
    pub ui_options: Option<TransferPlayerUIOptions>,
}

/// The screen that a player sees on the way
#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct TransferPlayerUIOptions {
    pub title_text: Option<String>,
    pub body_text: Option<String>,
    pub title_visible: Option<bool>,
    pub body_visible: Option<bool>,
    pub cancel_button_text: Option<String>,
    pub cancel_button_visible: Option<bool>,
    pub cancel_button_delay_seconds: Option<f32>,
}

impl TransferPacket {
    pub fn new(address: impl Into<String>, port: u16) -> Self {
        Self { address: address.into(), port, ..Self::default() }
    }
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::*;
    use crate::packet::VersionedPacket;

    #[test]
    fn newer_versions_add_to_the_end() {
        let mut packet = TransferPacket::new("a", 0xff01);
        packet.ui_options = Some(TransferPlayerUIOptions {
            title_text: Some("t".into()),
            body_visible: Some(true),
            ..Default::default()
        });
        for (version, bytes) in [
            (1001, &b"\x01a\x01\xff\0"[..]),
            (2168, b"\x01a\x01\xff\0\0"),
            (2259, b"\x01a\x01\xff\0\0\x01\x01\x01t\0\0\x01\x01\0\0\0"),
        ] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            assert_eq!(buf, bytes, "{version}");
        }
    }
}
