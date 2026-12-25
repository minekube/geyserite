//! How the server runs
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerStatsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerStatsPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SimulationTypePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SimulationTypePacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TickingAreasLoadStatusPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TickingAreasLoadStatusPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 192, internal = true)]
pub struct ServerStatsPacket {
    pub server_time: f32,
    pub network_time: f32,
}

wire_enum! {
    pub enum SimulationType {
        Game = 0,
        Editor = 1,
        Test = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 168, internal = true)]
pub struct SimulationTypePacket {
    #[wire(U8)]
    pub simulation_type: SimulationType,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 179, internal = true)]
pub struct TickingAreasLoadStatusPacket {
    pub waiting_for_preload: bool,
}
