//! The answer to a command
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CommandOutputPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CommandOutputPacket.java

use super::CommandOriginData;
use crate::wire::prelude::*;
use crate::wire::Named;

wire_enum! {
    pub enum CommandOutputType {
        None = 0,
        LastOutput = 1,
        Silent = 2,
        AllOutput = 3,
        DataSet = 4,
    }
}

impl Named for CommandOutputType {
    const NAMES: &'static [&'static str] = &["none", "lastoutput", "silent", "alloutput", "dataset"];
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Wire)]
pub struct CommandOutputMessage {
    pub message_id: String,
    pub internal: bool,
    pub parameters: Vec<String>,
    #[since(2259)]
    pub raw_message: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 79, internal = true)]
pub struct CommandOutputPacket {
    pub command_origin_data: CommandOriginData,
    #[wire(Name)]
    pub output_type: CommandOutputType,
    #[wire(I32Le)]
    pub success_count: i32,
    pub messages: Vec<CommandOutputMessage>,
    pub data: Option<String>,
}
