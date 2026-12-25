//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ContainerRegistryCleanupPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ContainerRegistryCleanupPacket.java

use crate::wire::prelude::*;
use crate::types::FullContainerName;

/// Bundles whose content the client may forget
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 317, internal = true)]
pub struct ContainerRegistryCleanupPacket {
    pub containers: Vec<FullContainerName>,
}

impl ContainerRegistryCleanupPacket {
    pub fn with_containers(containers: Vec<FullContainerName>) -> Self {
        Self { containers }
    }
}
