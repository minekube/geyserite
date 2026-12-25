//! The features that the client generates in the world by itself
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/FeatureRegistryPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/FeatureRegistryPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct FeatureDefinition {
    pub name: String,
    pub json: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 191, internal = true)]
pub struct FeatureRegistryPacket {
    pub features: Vec<FeatureDefinition>,
}
