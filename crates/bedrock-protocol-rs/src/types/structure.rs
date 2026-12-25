//! What structure blocks know about their structure
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/structure/
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/structure

use crate::wire::prelude::*;

wire_enum! {
    pub enum StructureBlockType { Data = 0, Save = 1, Load = 2, Corner = 3, Invalid = 4, Export = 5, }
}
wire_enum! {
    pub enum StructureMirror { None = 0, X = 1, Z = 2, Xz = 3, }
}
wire_enum! {
    pub enum StructureRotation { None = 0, Rotate90 = 1, Rotate180 = 2, Rotate270 = 3, }
}
wire_enum! {
    pub enum StructureAnimationMode { None = 0, Layer = 1, Blocks = 2, }
}
wire_enum! {
    pub enum StructureRedstoneSaveMode { SavesToMemory = 0, SavesToDisk = 1, }
}
wire_enum! {
    pub enum StructureTemplateRequestOperation {
        None = 0,
        ExportFromSavedMode = 1,
        ExportFromLoadMode = 2,
        QuerySavedStructure = 3,
        Import = 4,
    }
}

#[derive(Debug, Clone, PartialEq, Wire)]
pub struct StructureSettings {
    #[wire(MaxString<256>)]
    pub palette_name: String,
    pub ignoring_entities: bool,
    pub ignoring_blocks: bool,
    pub non_ticking_players_and_ticking_areas_enabled: bool,
    #[wire(BlockPos)]
    pub size: Vector3i,
    #[wire(BlockPos)]
    pub offset: Vector3i,
    #[wire(VarLong)]
    pub last_edited_by_entity_id: i64,
    #[wire(U8)]
    pub rotation: StructureRotation,
    #[wire(U8)]
    pub mirror: StructureMirror,
    #[wire(U8)]
    pub animation_mode: StructureAnimationMode,
    pub animation_seconds: f32,
    pub integrity_value: f32,
    #[wire(I32Le)]
    pub integrity_seed: i32,
    pub pivot: Vector3f,
}

impl Default for StructureSettings {
    fn default() -> Self {
        Self {
            palette_name: String::new(),
            ignoring_entities: false,
            ignoring_blocks: false,
            non_ticking_players_and_ticking_areas_enabled: true,
            size: Vector3i::zero(),
            offset: Vector3i::zero(),
            last_edited_by_entity_id: -1,
            rotation: StructureRotation::None,
            mirror: StructureMirror::None,
            animation_mode: StructureAnimationMode::None,
            animation_seconds: 0.0,
            integrity_value: 1.0,
            integrity_seed: 0,
            pivot: Vector3f::ZERO,
        }
    }
}
