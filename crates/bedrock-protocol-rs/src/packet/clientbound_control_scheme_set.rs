//! Sets how the client's controls relate to the camera
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundControlSchemeSetPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundControlSchemeSetPacket.java

use super::camera_presets::ControlScheme;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 327, internal = true)]
pub struct ClientboundControlSchemeSetPacket {
    #[wire(U8)]
    pub scheme: ControlScheme,
}
