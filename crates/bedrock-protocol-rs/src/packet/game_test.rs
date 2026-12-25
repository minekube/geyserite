//! Runs a game test, and how it went
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GameTestRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GameTestRequestPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/GameTestResultsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/GameTestResultsPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 194, internal = true)]
pub struct GameTestRequestPacket {
    pub max_tests_per_batch: i32,
    pub repeat_count: i32,
    pub rotation: i8,
    pub stopping_on_failure: bool,
    pub test_pos: Vector3i,
    pub tests_per_row: i32,
    pub test_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 195, internal = true)]
pub struct GameTestResultsPacket {
    pub successful: bool,
    pub error: String,
    pub test_name: String,
}
