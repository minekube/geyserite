//! Settings and actions of the Education Edition
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EducationSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EducationSettingsPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EduUriResourcePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EduUriResourcePacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LessonProgressPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LessonProgressPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AgentActionEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AgentActionEventPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 137, internal = true)]
pub struct EducationSettingsPacket {
    pub code_builder_uri: String,
    pub code_builder_title: String,
    pub can_resize_code_builder: bool,
    pub disable_legacy_title: bool,
    pub post_process_filter: String,
    pub screenshot_border_path: String,
    pub entity_capabilities: Option<bool>,
    pub override_uri: Option<String>,
    pub quiz_attached: bool,
    pub external_link_settings: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 170, internal = true)]
pub struct EduUriResourcePacket {
    pub button_name: String,
    pub link_uri: String,
}

wire_enum! {
    pub enum LessonAction {
        Start = 0,
        Complete = 1,
        Restart = 2,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 183, internal = true)]
pub struct LessonProgressPacket {
    #[wire(VarInt)]
    pub action: LessonAction,
    pub score: i32,
    pub activity_id: String,
}

wire_enum! {
    pub enum AgentActionType {
        None = 0,
        Attack = 1,
        Collect = 2,
        Destroy = 3,
        DetectRedstone = 4,
        DetectObstacle = 5,
        Drop = 6,
        DropAll = 7,
        Inspect = 8,
        InspectData = 9,
        InspectItemCount = 10,
        InspectItemDetail = 11,
        InspectItemSpace = 12,
        Interact = 13,
        Move = 14,
        PlaceBlock = 15,
        Till = 16,
        TransferItemTo = 17,
        Turn = 18,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 181, internal = true)]
pub struct AgentActionEventPacket {
    pub request_id: String,
    #[wire(I32Le)]
    pub action_type: AgentActionType,
    pub response_json: String,
}
