//! Ported from: org/geysermc/geyser/translator/level/block/entity/StructureBlockBlockEntityTranslator.java

//! Ported from: org/geysermc/geyser/util/StructureBlockUtils.java

use nbtx::Value;

use super::spawner::replace_block;
use super::{constant_tag, BlockEntityTranslator, BlockEntityType, Position};
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::translator::protocol::bedrock::{StructureMirror, StructureRotation};
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct StructureBlockBlockEntityTranslator;

impl BlockEntityTranslator for StructureBlockBlockEntityTranslator {
    fn block_entity_tag(
        &self,
        session: &GeyserSession,
        _: BlockEntityType,
        position: Position,
        java: Option<&Compound>,
        state: BlockState,
    ) -> Compound {
        let mut tag = constant_tag("StructureBlock", position);
        let Some(java) = java else { return tag };
        // Sending a structure with size 0 doesn't clear the outline. Hence, we have to force it by
        // replacing the block :/
        if ["sizeX", "sizeY", "sizeZ"].iter().all(|size| java.int(size) == 0) {
            let mode = java.string("mode").to_lowercase();
            replace_block(session, position, state.with_value("mode", &mode).unwrap_or(state));
        }
        self.translate_tag(session, &mut tag, Some(java), state);
        tag
    }

    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        // Otherwise the values aren't there
        let Some(java) = java.filter(|java| java.len() >= 5) else { return };
        let mut put = |key: &str, value| bedrock.insert(key.into(), value);
        put("structureName", Value::String(java.string("name").into()));
        let mode = match java.string("mode") {
            "LOAD" => 2,
            "CORNER" => 3,
            "DATA" => 4,
            _ => 1, // SAVE
        };
        put("data", Value::Int(mode));
        put("dataField", Value::String(String::new())); // Possibly related to Java's "metadata"

        // Mirror behaves different in Java and Bedrock - it requires modifying the position in
        // space as well
        let mirror = bedrock_mirror(java.string("mirror"));
        let rotation = bedrock_rotation(java.string("rotation"));
        put("mirror", Value::Byte(mirror as i8));
        put("rotation", Value::Byte(rotation as i8));
        put("ignoreEntities", Value::Byte(java.byte("ignoreEntities")));
        put("isPowered", Value::Byte(java.byte("powered")));
        put("seed", Value::Long(java.long("seed")));
        put("showBoundingBox", Value::Byte(java.byte("showboundingbox")));

        let (size_x, size_z) = (java.int("sizeX"), java.int("sizeZ"));
        // The "positions" are also offsets on Java
        let (x, y, z) = calculate_offset(rotation, mirror, size_x, size_z);
        put("xStructureOffset", Value::Int(java.int("posX") + x));
        put("yStructureOffset", Value::Int(java.int("posY") + y));
        put("zStructureOffset", Value::Int(java.int("posZ") + z));
        put("xStructureSize", Value::Int(size_x));
        put("yStructureSize", Value::Int(java.int("sizeY")));
        put("zStructureSize", Value::Int(size_z));
        // Is 1.0 by default on Java but 100.0 on Bedrock
        let integrity = java.number("integrity").unwrap_or_default();
        put("integrity", Value::Float(integrity as f32));
    }
}

pub(crate) fn bedrock_mirror(java: &str) -> StructureMirror {
    match java {
        "FRONT_BACK" => StructureMirror::X,
        "LEFT_RIGHT" => StructureMirror::Z,
        _ => StructureMirror::None,
    }
}

pub(crate) fn bedrock_rotation(java: &str) -> StructureRotation {
    match java {
        "CLOCKWISE_90" => StructureRotation::Rotate90,
        "CLOCKWISE_180" => StructureRotation::Rotate180,
        "COUNTERCLOCKWISE_90" => StructureRotation::Rotate270,
        _ => StructureRotation::None,
    }
}

/// Ported from: `StructureBlockUtils.calculateOffset`
pub(crate) fn calculate_offset(
    rotation: StructureRotation,
    mirror: StructureMirror,
    size_x: i32,
    size_z: i32,
) -> Position {
    use StructureMirror as Mirror;
    use StructureRotation as Rotation;

    let (x, z) = (1 - size_x, 1 - size_z);
    match (rotation, mirror) {
        (Rotation::None, Mirror::Z) => (0, 0, z),
        (Rotation::None, Mirror::X) => (x, 0, 0),
        (Rotation::Rotate90, Mirror::None) => (z, 0, 0),
        (Rotation::Rotate90, Mirror::X) => (z, 0, x),
        (Rotation::Rotate180, Mirror::None) => (x, 0, z),
        (Rotation::Rotate180, Mirror::Z) => (x, 0, 0),
        (Rotation::Rotate180, Mirror::X) => (0, 0, z),
        (Rotation::Rotate270, Mirror::None) => (0, 0, x),
        (Rotation::Rotate270, Mirror::Z) => (z, 0, x),
        _ => (0, 0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn the_offset_depends_on_mirror_and_rotation() {
        let java = map([
            ("name", string("a:b")),
            ("mode", string("LOAD")),
            ("rotation", string("COUNTERCLOCKWISE_90")),
            ("mirror", string("LEFT_RIGHT")),
            ("sizeX", Value::Int(3)),
            ("sizeZ", Value::Int(5)),
            ("posY", Value::Int(1)),
            ("integrity", Value::Float(1.0)),
        ]);
        let tag = translate("structure_block", &[("mode", "load")], Some(java)).await;
        assert_eq!(tag["data"], Value::Int(2));
        assert_eq!(tag["mirror"], Value::Byte(2));
        assert_eq!(tag["rotation"], Value::Byte(3));
        assert_eq!(tag["xStructureOffset"], Value::Int(-4));
        assert_eq!(tag["yStructureOffset"], Value::Int(1));
        assert_eq!(tag["zStructureOffset"], Value::Int(-2));
        assert_eq!(tag["integrity"], Value::Float(1.0));
    }
}
