//! The player changes a setting with a command
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SettingsCommandPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SettingsCommandPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 140, internal = true)]
pub struct SettingsCommandPacket {
    pub command: String,
    pub suppressing_output: bool,
}
