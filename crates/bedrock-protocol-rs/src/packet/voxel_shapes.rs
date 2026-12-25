//! The shapes of custom blocks
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/VoxelShapesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/VoxelShapesPacket.java

use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct VoxelShape {
    pub size_x: u8,
    pub size_y: u8,
    pub size_z: u8,
    pub cells: Vec<u8>,
    pub x_coordinates: Vec<f32>,
    pub y_coordinates: Vec<f32>,
    pub z_coordinates: Vec<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct VoxelShapeName {
    pub name: String,
    pub shape: u16,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 337, internal = true)]
pub struct VoxelShapesPacket {
    pub shapes: Vec<VoxelShape>,
    #[wire(List<Own, { usize::MAX }>)]
    pub names: Vec<VoxelShapeName>,
    #[since(944)]
    pub custom_shape_count: u16,
}
