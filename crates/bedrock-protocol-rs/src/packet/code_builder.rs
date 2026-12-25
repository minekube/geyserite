//! The code editor of the Education Edition
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CodeBuilderPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CodeBuilderPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CodeBuilderSourcePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CodeBuilderSourcePacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 150, internal = true)]
pub struct CodeBuilderPacket {
    pub url: String,
    pub opening: bool,
}

wire_enum! {
    pub enum CodeBuilderOperation {
        None = 0,
        Get = 1,
        Set = 2,
        Reset = 3,
    }
}

wire_enum! {
    pub enum CodeBuilderCategory {
        None = 0,
        CodeStatus = 1,
        Instantiation = 2,
    }
}

wire_enum! {
    pub enum CodeBuilderCodeStatus {
        None = 0,
        NotStarted = 1,
        InProgress = 2,
        Paused = 3,
        Error = 4,
        Succeeded = 5,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 178, internal = true)]
pub struct CodeBuilderSourcePacket {
    #[wire(U8)]
    pub operation: CodeBuilderOperation,
    #[wire(U8)]
    pub category: CodeBuilderCategory,
    #[wire(U8)]
    pub code_status: CodeBuilderCodeStatus,
}
