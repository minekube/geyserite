//! The player edits a structure block
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/StructureBlockUpdatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/StructureBlockUpdatePacket.java

use bytes::{Bytes, BytesMut};

use crate::types::{ProtocolResult, StructureBlockType, StructureRedstoneSaveMode, StructureSettings};
use crate::wire::prelude::*;
use crate::wire::{Codec, VarInt, U8};

struct SaveMode;
impl Codec<StructureRedstoneSaveMode> for SaveMode {
    fn write(mode: &StructureRedstoneSaveMode, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            U8::write(mode, buf, version)
        } else {
            VarInt::write(mode, buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<StructureRedstoneSaveMode> {
        if version >= 2168 {
            U8::read(buf, version)
        } else {
            VarInt::read(buf, version)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 90, internal = true)]
pub struct StructureBlockUpdatePacket {
    #[wire(BlockPos)]
    pub block_position: Vector3i,
    pub name: String,
    pub filtered_name: String,
    pub data_field: String,
    pub including_players: bool,
    pub bounding_box_visible: bool,
    #[wire(VarInt)]
    pub structure_type: StructureBlockType,
    pub settings: StructureSettings,
    #[wire(SaveMode)]
    pub redstone_save_mode: StructureRedstoneSaveMode,
    pub powered: bool,
    pub waterlogged: bool,
    #[since(2259)]
    pub keep_structure_void: bool,
}
