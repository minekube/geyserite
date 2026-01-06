//! Bedrock structure block update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureBlockUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockStructureBlockUpdateTranslator.java
//!
//! Handles structure block updates from Bedrock clients.

use geyserite_protocol_java::packets::serverbound::{
    JavaStructureMirror, JavaStructureRotation, UpdateStructureBlockAction, UpdateStructureBlockMode,
};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Structure block mode (Bedrock)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureMode {
    /// Data mode (NBT storage)
    Data,
    /// Save mode
    Save,
    /// Load mode
    Load,
    /// Corner mode
    Corner,
    /// Invalid/none
    Invalid,
    /// Export mode
    Export,
}

impl StructureMode {
    /// Convert from i32 value
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => StructureMode::Data,
            1 => StructureMode::Save,
            2 => StructureMode::Load,
            3 => StructureMode::Corner,
            4 => StructureMode::Invalid,
            5 => StructureMode::Export,
            _ => StructureMode::Invalid,
        }
    }
}

/// Structure rotation (Bedrock)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureRotation {
    /// No rotation
    None,
    /// 90 degrees
    Rotate90,
    /// 180 degrees
    Rotate180,
    /// 270 degrees
    Rotate270,
}

impl StructureRotation {
    /// Convert from i32 value
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => StructureRotation::None,
            1 => StructureRotation::Rotate90,
            2 => StructureRotation::Rotate180,
            3 => StructureRotation::Rotate270,
            _ => StructureRotation::None,
        }
    }

    /// Convert to Java rotation
    pub fn to_java(&self) -> JavaStructureRotation {
        match self {
            StructureRotation::None => JavaStructureRotation::None,
            StructureRotation::Rotate90 => JavaStructureRotation::Clockwise90,
            StructureRotation::Rotate180 => JavaStructureRotation::Clockwise180,
            StructureRotation::Rotate270 => JavaStructureRotation::Counterclockwise90,
        }
    }
}

/// Structure mirror (Bedrock)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureMirror {
    /// No mirror
    None,
    /// Mirror X axis
    X,
    /// Mirror Z axis
    Z,
    /// Mirror both axes
    Xz,
}

impl StructureMirror {
    /// Convert from i32 value
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => StructureMirror::None,
            1 => StructureMirror::X,
            2 => StructureMirror::Z,
            3 => StructureMirror::Xz,
            _ => StructureMirror::None,
        }
    }

    /// Convert to Java mirror
    pub fn to_java(&self) -> JavaStructureMirror {
        match self {
            StructureMirror::None => JavaStructureMirror::None,
            // In Bedrock X means FRONT_BACK (mirror along X axis)
            StructureMirror::X => JavaStructureMirror::FrontBack,
            // In Bedrock Z means LEFT_RIGHT (mirror along Z axis)
            StructureMirror::Z => JavaStructureMirror::LeftRight,
            // XZ mirrors both - Java doesn't have this, use LEFT_RIGHT as fallback
            StructureMirror::Xz => JavaStructureMirror::LeftRight,
        }
    }
}

/// Structure animation mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureAnimationMode {
    /// No animation
    None,
    /// Layer by layer
    Layer,
    /// Block by block
    Block,
}

/// Structure settings
#[derive(Debug, Clone)]
pub struct StructureSettings {
    /// Palette name
    pub palette_name: String,
    /// Ignore entities
    pub ignore_entities: bool,
    /// Ignore blocks
    pub ignore_blocks: bool,
    /// Allow non-ticking chunks
    pub non_ticking_players_and_ticking_areas: bool,
    /// Size X
    pub size_x: i32,
    /// Size Y
    pub size_y: i32,
    /// Size Z
    pub size_z: i32,
    /// Offset X
    pub offset_x: i32,
    /// Offset Y
    pub offset_y: i32,
    /// Offset Z
    pub offset_z: i32,
    /// Last editing player entity ID
    pub last_editing_player_entity_id: u64,
    /// Rotation
    pub rotation: StructureRotation,
    /// Mirror
    pub mirror: StructureMirror,
    /// Animation mode
    pub animation_mode: StructureAnimationMode,
    /// Animation seconds
    pub animation_seconds: f32,
    /// Integrity value (0-1)
    pub integrity: f32,
    /// Integrity seed
    pub integrity_seed: u32,
    /// Pivot X
    pub pivot_x: f32,
    /// Pivot Y
    pub pivot_y: f32,
    /// Pivot Z
    pub pivot_z: f32,
}

impl Default for StructureSettings {
    fn default() -> Self {
        Self {
            palette_name: String::new(),
            ignore_entities: false,
            ignore_blocks: false,
            non_ticking_players_and_ticking_areas: false,
            size_x: 0,
            size_y: 0,
            size_z: 0,
            offset_x: 0,
            offset_y: 0,
            offset_z: 0,
            last_editing_player_entity_id: 0,
            rotation: StructureRotation::None,
            mirror: StructureMirror::None,
            animation_mode: StructureAnimationMode::None,
            animation_seconds: 0.0,
            integrity: 1.0,
            integrity_seed: 0,
            pivot_x: 0.0,
            pivot_y: 0.0,
            pivot_z: 0.0,
        }
    }
}

/// Bedrock structure block update packet
#[derive(Debug, Clone)]
pub struct ServerboundStructureBlockUpdatePacket {
    /// Block position X
    pub block_x: i32,
    /// Block position Y
    pub block_y: i32,
    /// Block position Z
    pub block_z: i32,
    /// Structure name
    pub structure_name: String,
    /// Data field
    pub data_field: String,
    /// Include players
    pub include_players: bool,
    /// Show bounding box
    pub show_bounding_box: bool,
    /// Structure block type/mode
    pub structure_mode: StructureMode,
    /// Settings
    pub settings: StructureSettings,
    /// Redstone save mode
    pub redstone_save_mode: i32,
    /// Should trigger (is powered)
    pub should_trigger: bool,
    /// Waterlogged
    pub waterlogged: bool,
}

/// Translator for Bedrock structure block update packets
pub struct BedrockStructureBlockUpdateTranslator;

impl PacketTranslator<ServerboundStructureBlockUpdatePacket>
    for BedrockStructureBlockUpdateTranslator
{
    fn translate(&self, session: &GeyserSession, packet: ServerboundStructureBlockUpdatePacket) {
        // Determine the action based on whether the block is powered and its type
        let action = if packet.should_trigger {
            match packet.structure_mode {
                StructureMode::Load => UpdateStructureBlockAction::LoadStructure,
                StructureMode::Save => UpdateStructureBlockAction::SaveStructure,
                _ => UpdateStructureBlockAction::UpdateData,
            }
        } else {
            UpdateStructureBlockAction::UpdateData
        };

        // Map Bedrock structure mode to Java mode
        let mode = match packet.structure_mode {
            StructureMode::Corner => UpdateStructureBlockMode::Corner,
            StructureMode::Data => UpdateStructureBlockMode::Data,
            StructureMode::Load => UpdateStructureBlockMode::Load,
            _ => UpdateStructureBlockMode::Save,
        };

        // Map rotation and mirror
        let rotation = packet.settings.rotation.to_java();
        let mirror = packet.settings.mirror.to_java();

        // Calculate offset with bedrock offset adjustment
        let (offset_x, offset_y, offset_z) = {
            let cache = session.structure_block_cache().read();
            if let Some(bedrock_offset) = cache.bedrock_offset() {
                (
                    (packet.settings.offset_x - bedrock_offset.0) as i8,
                    (packet.settings.offset_y - bedrock_offset.1) as i8,
                    (packet.settings.offset_z - bedrock_offset.2) as i8,
                )
            } else {
                (
                    packet.settings.offset_x as i8,
                    packet.settings.offset_y as i8,
                    packet.settings.offset_z as i8,
                )
            }
        };

        tracing::trace!(
            "Structure block update at ({}, {}, {}): mode={:?}, action={:?}, name={}",
            packet.block_x,
            packet.block_y,
            packet.block_z,
            mode,
            action,
            packet.structure_name
        );

        // Send the Java structure block packet
        session.send_set_structure_block(
            packet.block_x,
            packet.block_y,
            packet.block_z,
            action,
            mode,
            packet.structure_name,
            offset_x,
            offset_y,
            offset_z,
            packet.settings.size_x as u8,
            packet.settings.size_y as u8,
            packet.settings.size_z as u8,
            mirror,
            rotation,
            packet.settings.integrity,
            packet.settings.integrity_seed as i64,
            packet.settings.ignore_entities,
            packet.show_bounding_box,
        );

        // Clear the structure block cache
        session.structure_block_cache().write().clear();
    }
}

impl BedrockStructureBlockUpdateTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockStructureBlockUpdateTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_structure_mode_from_i32() {
        assert_eq!(StructureMode::from_i32(0), StructureMode::Data);
        assert_eq!(StructureMode::from_i32(1), StructureMode::Save);
        assert_eq!(StructureMode::from_i32(2), StructureMode::Load);
        assert_eq!(StructureMode::from_i32(3), StructureMode::Corner);
        assert_eq!(StructureMode::from_i32(4), StructureMode::Invalid);
        assert_eq!(StructureMode::from_i32(5), StructureMode::Export);
        assert_eq!(StructureMode::from_i32(99), StructureMode::Invalid);
    }

    #[test]
    fn test_structure_rotation_to_java() {
        assert_eq!(
            StructureRotation::None.to_java(),
            JavaStructureRotation::None
        );
        assert_eq!(
            StructureRotation::Rotate90.to_java(),
            JavaStructureRotation::Clockwise90
        );
        assert_eq!(
            StructureRotation::Rotate180.to_java(),
            JavaStructureRotation::Clockwise180
        );
        assert_eq!(
            StructureRotation::Rotate270.to_java(),
            JavaStructureRotation::Counterclockwise90
        );
    }

    #[test]
    fn test_structure_mirror_to_java() {
        assert_eq!(StructureMirror::None.to_java(), JavaStructureMirror::None);
        assert_eq!(
            StructureMirror::X.to_java(),
            JavaStructureMirror::FrontBack
        );
        assert_eq!(
            StructureMirror::Z.to_java(),
            JavaStructureMirror::LeftRight
        );
    }

    #[test]
    fn test_structure_block_packet() {
        let settings = StructureSettings {
            palette_name: String::new(),
            ignore_entities: false,
            ignore_blocks: false,
            non_ticking_players_and_ticking_areas: false,
            size_x: 10,
            size_y: 10,
            size_z: 10,
            offset_x: 0,
            offset_y: 0,
            offset_z: 0,
            last_editing_player_entity_id: 0,
            rotation: StructureRotation::None,
            mirror: StructureMirror::None,
            animation_mode: StructureAnimationMode::None,
            animation_seconds: 0.0,
            integrity: 1.0,
            integrity_seed: 0,
            pivot_x: 0.0,
            pivot_y: 0.0,
            pivot_z: 0.0,
        };

        let packet = ServerboundStructureBlockUpdatePacket {
            block_x: 0,
            block_y: 64,
            block_z: 0,
            structure_name: "test".to_string(),
            data_field: String::new(),
            include_players: false,
            show_bounding_box: true,
            structure_mode: StructureMode::Save,
            settings,
            redstone_save_mode: 0,
            should_trigger: false,
            waterlogged: false,
        };

        assert_eq!(packet.structure_mode, StructureMode::Save);
    }
}
