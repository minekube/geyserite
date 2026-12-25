//! Shows the icon of an effect on the whole screen
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/OnScreenTextureAnimationPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/OnScreenTextureAnimationPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 130, internal = true)]
pub struct OnScreenTextureAnimationPacket {
    pub effect_id: u32,
}
