//! Helps the player to aim
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistInstructionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistInstructionPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistActorPriorityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraAimAssistActorPriorityPacket.java

use crate::wire::prelude::*;

wire_enum! {
    pub enum AimAssistTargetMode {
        Angle = 0,
        Distance = 1,
    }
}

wire_enum! {
    pub enum AimAssistAction {
        Set = 0,
        Clear = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 316, internal = true)]
pub struct CameraAimAssistPacket {
    pub preset_id: String,
    pub view_angle: Vector2f,
    pub distance: f32,
    #[wire(U8)]
    pub target_mode: AimAssistTargetMode,
    #[wire(U8)]
    pub action: AimAssistAction,
    pub show_debug_render: bool,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 321, internal = true)]
pub struct CameraAimAssistInstructionPacket {
    pub preset_id: String,
    #[wire(U8)]
    pub action: AimAssistAction,
    pub allow_aim_assist: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct AimAssistActorPriority {
    #[wire(I32Le)]
    pub preset_index: i32,
    #[wire(I32Le)]
    pub category_index: i32,
    #[wire(I32Le)]
    pub actor_index: i32,
    #[wire(I32Le)]
    pub priority: i32,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 339, internal = true)]
pub struct CameraAimAssistActorPriorityPacket {
    pub priorities: Vec<AimAssistActorPriority>,
}
