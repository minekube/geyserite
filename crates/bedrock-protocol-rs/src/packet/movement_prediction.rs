//! Corrects what the client predicts
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MotionPredictionHintsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MotionPredictionHintsPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CorrectPlayerMovePredictionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CorrectPlayerMovePredictionPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 157, internal = true)]
pub struct MotionPredictionHintsPacket {
    #[wire(VarUlong)]
    pub runtime_entity_id: u64,
    pub motion: Vector3f,
    pub on_ground: bool,
}

wire_enum! {
    pub enum PredictionType {
        Player = 0,
        Vehicle = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 161, internal = true)]
pub struct CorrectPlayerMovePredictionPacket {
    #[wire(U8)]
    pub prediction_type: PredictionType,
    pub position: Vector3f,
    pub delta: Vector3f,
    pub vehicle_rotation: Vector2f,
    pub vehicle_angular_velocity: Option<f32>,
    pub on_ground: bool,
    #[wire(VarUlong)]
    pub tick: u64,
}
