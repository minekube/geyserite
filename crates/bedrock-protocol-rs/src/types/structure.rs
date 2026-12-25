//! Structure-editor protocol types.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/structure/
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/structure

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite, Vector3f, Vector3i};

macro_rules! ordinal_enum {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        #[repr(u8)]
        pub enum $name { #[default] $($variant,)+ }
        impl $name {
            pub fn from_ordinal(value: i32) -> ProtocolResult<Self> {
                match value { $(x if x == Self::$variant as i32 => Ok(Self::$variant),)+ _ => Err(ProtocolError::InvalidEnumValue(value)) }
            }
        }
    };
}

ordinal_enum!(StructureBlockType { Data, Save, Load, Corner, Invalid, Export });
ordinal_enum!(StructureMirror { None, X, Z, Xz });
ordinal_enum!(StructureRotation { None, Rotate90, Rotate180, Rotate270 });
ordinal_enum!(StructureAnimationMode { None, Layer, Blocks });
ordinal_enum!(StructureRedstoneSaveMode { SavesToMemory, SavesToDisk });
ordinal_enum!(StructureTemplateRequestOperation { None, ExportFromSavedMode, ExportFromLoadMode, QuerySavedStructure, Import });

/// Cloudburst `StructureSettings`, with every field used by versioned helpers.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureSettings {
    pub palette_name: String,
    pub ignoring_entities: bool,
    pub ignoring_blocks: bool,
    pub non_ticking_players_and_ticking_areas_enabled: bool,
    pub size: Vector3i,
    pub offset: Vector3i,
    pub last_edited_by_entity_id: i64,
    pub rotation: StructureRotation,
    pub mirror: StructureMirror,
    pub animation_mode: StructureAnimationMode,
    pub animation_seconds: f32,
    pub integrity_value: f32,
    pub integrity_seed: i32,
    pub pivot: Vector3f,
}

impl Default for StructureSettings {
    fn default() -> Self {
        Self { palette_name: String::new(), ignoring_entities: false, ignoring_blocks: false,
            non_ticking_players_and_ticking_areas_enabled: true, size: Vector3i::zero(), offset: Vector3i::zero(),
            last_edited_by_entity_id: -1, rotation: StructureRotation::None, mirror: StructureMirror::None,
            animation_mode: StructureAnimationMode::None, animation_seconds: 0.0, integrity_value: 1.0,
            integrity_seed: 0, pivot: Vector3f::ZERO }
    }
}

pub fn read_structure_settings(buf: &mut Bytes, version: i32) -> ProtocolResult<StructureSettings> {
    let palette_name = buf.read_string_max(256)?;
    let ignoring_entities = buf.read_bool()?;
    let ignoring_blocks = buf.read_bool()?;
    let non_ticking_players_and_ticking_areas_enabled = if version >= 503 { buf.read_bool()? } else { true };
    let size = Vector3i::deserialize_block_position(buf, version)?;
    let offset = Vector3i::deserialize_block_position(buf, version)?;
    let last_edited_by_entity_id = buf.read_var_long()?;
    let rotation = StructureRotation::from_ordinal(buf.read_u8()? as i32)?;
    let mirror = StructureMirror::from_ordinal(buf.read_u8()? as i32)?;
    let (animation_mode, animation_seconds) = if version >= 440 {
        (StructureAnimationMode::from_ordinal(buf.read_u8()? as i32)?, buf.read_float_le()?)
    } else { (StructureAnimationMode::None, 0.0) };
    let integrity_value = buf.read_float_le()?;
    if buf.remaining() < 4 { return Err(ProtocolError::BufferUnderflow); }
    let integrity_seed = buf.get_i32_le();
    let pivot = if version >= 388 {
        if buf.remaining() < 12 { return Err(ProtocolError::BufferUnderflow); }
        Vector3f::new(buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le())
    } else { Vector3f::ZERO };
    Ok(StructureSettings { palette_name, ignoring_entities, ignoring_blocks, non_ticking_players_and_ticking_areas_enabled, size, offset, last_edited_by_entity_id, rotation, mirror, animation_mode, animation_seconds, integrity_value, integrity_seed, pivot })
}

pub fn write_structure_settings(buf: &mut BytesMut, settings: &StructureSettings, version: i32) {
    buf.write_string(&settings.palette_name);
    buf.write_bool(settings.ignoring_entities);
    buf.write_bool(settings.ignoring_blocks);
    if version >= 503 { buf.write_bool(settings.non_ticking_players_and_ticking_areas_enabled); }
    settings.size.serialize_block_position(buf, version);
    settings.offset.serialize_block_position(buf, version);
    buf.write_var_long(settings.last_edited_by_entity_id);
    buf.write_u8(settings.rotation as u8);
    buf.write_u8(settings.mirror as u8);
    if version >= 440 { buf.write_u8(settings.animation_mode as u8); buf.write_float_le(settings.animation_seconds); }
    buf.write_float_le(settings.integrity_value);
    buf.put_i32_le(settings.integrity_seed);
    if version >= 388 { buf.put_f32_le(settings.pivot.x); buf.put_f32_le(settings.pivot.y); buf.put_f32_le(settings.pivot.z); }
}
