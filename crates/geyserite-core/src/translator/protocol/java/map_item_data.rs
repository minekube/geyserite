//! Java map item data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaMapItemDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaMapItemDataTranslator.java
//!
//! Handles map item data updates (map content, icons, etc.).

use bedrockrs_proto::v786::packets::{
    ClientBoundMapItemDataPacket, MapUpdateType, PixelsEntry,
};
use bedrockrs_proto::v786::types::{
    ActorUniqueID, BlockPos, MapDecoration, MapDecorationType, MapItemTrackedActorType,
    MapItemTrackedActorUniqueID,
};
use bedrockrs_proto::v786::GamePackets;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Map icon types from Java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapIconType {
    /// White arrow (player)
    WhiteArrow = 0,
    /// Green arrow
    GreenArrow = 1,
    /// Red arrow
    RedArrow = 2,
    /// Blue arrow
    BlueArrow = 3,
    /// White cross
    WhiteCross = 4,
    /// Red pointer
    RedPointer = 5,
    /// White circle
    WhiteCircle = 6,
    /// Small white circle
    SmallWhiteCircle = 7,
    /// Mansion
    Mansion = 8,
    /// Monument
    Monument = 9,
    /// Banner white
    BannerWhite = 10,
    /// Other icon type
    Other = 255,
}

impl MapIconType {
    /// Convert from Java icon type ID
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::WhiteArrow,
            1 => Self::GreenArrow,
            2 => Self::RedArrow,
            3 => Self::BlueArrow,
            4 => Self::WhiteCross,
            5 => Self::RedPointer,
            6 => Self::WhiteCircle,
            7 => Self::SmallWhiteCircle,
            8 => Self::Mansion,
            9 => Self::Monument,
            10 => Self::BannerWhite,
            _ => Self::Other,
        }
    }

    /// Convert to Bedrock decoration type
    pub fn to_bedrock(&self) -> MapDecorationType {
        match self {
            Self::WhiteArrow => MapDecorationType::MarkerWhite,
            Self::GreenArrow => MapDecorationType::MarkerGreen,
            Self::RedArrow => MapDecorationType::MarkerRed,
            Self::BlueArrow => MapDecorationType::MarkerBlue,
            Self::WhiteCross => MapDecorationType::XWhite,
            Self::RedPointer => MapDecorationType::TriangleRed,
            Self::WhiteCircle => MapDecorationType::SquareWhite,
            Self::SmallWhiteCircle => MapDecorationType::SmallSquareWhite,
            Self::Mansion => MapDecorationType::Mansion,
            Self::Monument => MapDecorationType::Monument,
            Self::BannerWhite => MapDecorationType::MarkerWhite,
            Self::Other => MapDecorationType::MarkerWhite,
        }
    }

    /// Get ARGB color for this icon type
    pub fn to_argb(&self) -> u32 {
        match self {
            Self::WhiteArrow => 0xFFFFFFFF,  // White
            Self::GreenArrow => 0xFF00FF00,  // Green
            Self::RedArrow => 0xFFFF0000,    // Red
            Self::BlueArrow => 0xFF0000FF,   // Blue
            Self::WhiteCross => 0xFFFFFFFF,  // White
            Self::RedPointer => 0xFFFF0000,  // Red
            Self::WhiteCircle => 0xFFFFFFFF, // White
            Self::SmallWhiteCircle => 0xFFFFFFFF,
            Self::Mansion => 0xFFFF5500,     // Orange-brown
            Self::Monument => 0xFF00FFFF,   // Cyan
            Self::BannerWhite => 0xFFFFFFFF,
            Self::Other => 0xFFFFFFFF,
        }
    }
}

/// A map icon/decoration
#[derive(Debug, Clone)]
pub struct MapIcon {
    /// Icon type
    pub icon_type: MapIconType,
    /// X position on map (-128 to 127)
    pub x: i8,
    /// Z position on map (-128 to 127)
    pub z: i8,
    /// Rotation (0-15)
    pub rotation: i8,
    /// Optional display name
    pub display_name: Option<String>,
}

/// Map pixel data
#[derive(Debug, Clone)]
pub struct MapData {
    /// X offset
    pub x: i32,
    /// Y offset
    pub y: i32,
    /// Width of data
    pub columns: i32,
    /// Height of data
    pub rows: i32,
    /// Color data (palette indices)
    pub data: Vec<u8>,
}

/// Java map item data packet
#[derive(Debug, Clone)]
pub struct ClientboundMapItemDataPacket {
    /// Map ID
    pub map_id: i32,
    /// Map scale (0-4)
    pub scale: i8,
    /// Whether the map is locked
    pub locked: bool,
    /// Map icons
    pub icons: Vec<MapIcon>,
    /// Optional map data (pixel colors)
    pub data: Option<MapData>,
}

/// Translator for Java map item data packets
pub struct JavaMapItemDataTranslator;

impl PacketTranslator<ClientboundMapItemDataPacket> for JavaMapItemDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMapItemDataPacket) {
        tracing::debug!(
            "Map {} update: scale={}, locked={}, icons={}, has_data={}",
            packet.map_id,
            packet.scale,
            packet.locked,
            packet.icons.len(),
            packet.data.is_some()
        );

        // Determine packet type based on what data we have
        let type_flags = if let Some(ref data) = packet.data {
            // Texture update with pixel data
            let pixels: Vec<PixelsEntry> = data
                .data
                .iter()
                .map(|&color_id| {
                    let argb = map_color_to_argb(color_id);
                    PixelsEntry { pixel: argb }
                })
                .collect();

            MapUpdateType::TextureUpdate {
                texture_width: data.columns,
                texture_height: data.rows,
                x_tex_coordinate: data.x,
                y_tex_coordinate: data.y,
                pixels,
            }
        } else if !packet.icons.is_empty() {
            // Decoration update with icons
            let actor_ids: Vec<MapItemTrackedActorUniqueID> = (0..packet.icons.len() as i64)
                .map(|id| MapItemTrackedActorUniqueID {
                    unique_id_type: MapItemTrackedActorType::Entity(ActorUniqueID(id as u64)),
                })
                .collect();

            let decorations: Vec<MapDecoration> = packet
                .icons
                .iter()
                .map(|icon| MapDecoration {
                    map_decoration_type: icon.icon_type.to_bedrock(),
                    rotation: icon.rotation,
                    x: icon.x,
                    y: icon.z, // Java Z maps to Bedrock Y on the map
                    label: icon.display_name.clone().unwrap_or_default(),
                    color_argb: icon.icon_type.to_argb(),
                })
                .collect();

            MapUpdateType::DecorationUpdate {
                actor_ids,
                decoration_list: decorations,
            }
        } else {
            // Invalid - nothing to update
            MapUpdateType::Invalid
        };

        let bedrock_packet = ClientBoundMapItemDataPacket {
            map_id: ActorUniqueID(packet.map_id as u64),
            type_flags,
            dimension: 0, // TODO: Get from session dimension
            is_locked: packet.locked,
            map_origin: BlockPos { x: 0, y: 0, z: 0 },
        };

        // Queue packet based on whether spawn packet has been sent
        if session.sent_spawn_packet() {
            session.queue_upstream_packet(GamePackets::ClientboundMapItemData(bedrock_packet));
        } else {
            session.queue_post_start_game_packet(GamePackets::ClientboundMapItemData(bedrock_packet));
        }
    }
}

/// Convert Java map color palette index to ARGB color
///
/// Java maps use a color palette where each byte represents a color index.
/// The index encodes both the base color (0-63) and shade multiplier (0-3).
fn map_color_to_argb(color_id: u8) -> u32 {
    // Transparent (first 4 IDs are transparent)
    if color_id < 4 {
        return 0x00000000;
    }

    // Base color index (0-63) and shade (0-3)
    let base_index = (color_id / 4) as usize;
    let shade = color_id % 4;

    // Get base RGB from palette
    let (r, g, b) = get_base_map_color(base_index);

    // Apply shade multiplier
    let multiplier = match shade {
        0 => 180, // Darkest
        1 => 220, // Dark
        2 => 255, // Normal
        3 => 135, // Shadow
        _ => 255,
    };

    let r = ((r as u32 * multiplier as u32) / 255).min(255) as u8;
    let g = ((g as u32 * multiplier as u32) / 255).min(255) as u8;
    let b = ((b as u32 * multiplier as u32) / 255).min(255) as u8;

    // Return as ARGB
    0xFF000000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Get base RGB color for a map color index
///
/// Based on Minecraft's MapColor class base colors.
fn get_base_map_color(index: usize) -> (u8, u8, u8) {
    // Basic map color palette (base colors before shade is applied)
    // These are the standard Minecraft map colors
    const COLORS: [(u8, u8, u8); 64] = [
        (0, 0, 0),       // 0: NONE (transparent)
        (127, 178, 56),  // 1: GRASS
        (247, 233, 163), // 2: SAND
        (199, 199, 199), // 3: WOOL (white/gray)
        (255, 0, 0),     // 4: FIRE
        (160, 160, 255), // 5: ICE
        (167, 167, 167), // 6: METAL
        (0, 124, 0),     // 7: PLANT
        (255, 255, 255), // 8: SNOW
        (164, 168, 184), // 9: CLAY
        (151, 109, 77),  // 10: DIRT
        (112, 112, 112), // 11: STONE
        (64, 64, 255),   // 12: WATER
        (143, 119, 72),  // 13: WOOD
        (255, 252, 245), // 14: QUARTZ
        (216, 127, 51),  // 15: COLOR_ORANGE
        (178, 76, 216),  // 16: COLOR_MAGENTA
        (102, 153, 216), // 17: COLOR_LIGHT_BLUE
        (229, 229, 51),  // 18: COLOR_YELLOW
        (127, 204, 25),  // 19: COLOR_LIGHT_GREEN
        (242, 127, 165), // 20: COLOR_PINK
        (76, 76, 76),    // 21: COLOR_GRAY
        (153, 153, 153), // 22: COLOR_LIGHT_GRAY
        (76, 127, 153),  // 23: COLOR_CYAN
        (127, 63, 178),  // 24: COLOR_PURPLE
        (51, 76, 178),   // 25: COLOR_BLUE
        (102, 76, 51),   // 26: COLOR_BROWN
        (102, 127, 51),  // 27: COLOR_GREEN
        (153, 51, 51),   // 28: COLOR_RED
        (25, 25, 25),    // 29: COLOR_BLACK
        (250, 238, 77),  // 30: GOLD
        (92, 219, 213),  // 31: DIAMOND
        (74, 128, 255),  // 32: LAPIS
        (0, 217, 58),    // 33: EMERALD
        (129, 86, 49),   // 34: PODZOL
        (112, 2, 0),     // 35: NETHER
        (209, 177, 161), // 36: TERRACOTTA_WHITE
        (159, 82, 36),   // 37: TERRACOTTA_ORANGE
        (149, 87, 108),  // 38: TERRACOTTA_MAGENTA
        (112, 108, 138), // 39: TERRACOTTA_LIGHT_BLUE
        (186, 133, 36),  // 40: TERRACOTTA_YELLOW
        (103, 117, 53),  // 41: TERRACOTTA_LIGHT_GREEN
        (160, 77, 78),   // 42: TERRACOTTA_PINK
        (57, 41, 35),    // 43: TERRACOTTA_GRAY
        (135, 107, 98),  // 44: TERRACOTTA_LIGHT_GRAY
        (87, 92, 92),    // 45: TERRACOTTA_CYAN
        (122, 73, 88),   // 46: TERRACOTTA_PURPLE
        (76, 62, 92),    // 47: TERRACOTTA_BLUE
        (76, 50, 35),    // 48: TERRACOTTA_BROWN
        (76, 82, 42),    // 49: TERRACOTTA_GREEN
        (142, 60, 46),   // 50: TERRACOTTA_RED
        (37, 22, 16),    // 51: TERRACOTTA_BLACK
        (189, 48, 49),   // 52: CRIMSON_NYLIUM
        (148, 63, 97),   // 53: CRIMSON_STEM
        (92, 25, 29),    // 54: CRIMSON_HYPHAE
        (22, 126, 134),  // 55: WARPED_NYLIUM
        (58, 142, 140),  // 56: WARPED_STEM
        (86, 44, 62),    // 57: WARPED_HYPHAE
        (20, 180, 133),  // 58: WARPED_WART_BLOCK
        (100, 100, 100), // 59: DEEPSLATE
        (216, 175, 147), // 60: RAW_IRON
        (127, 167, 150), // 61: GLOW_LICHEN
        (0, 0, 0),       // 62: Reserved
        (0, 0, 0),       // 63: Reserved
    ];

    if index < COLORS.len() {
        COLORS[index]
    } else {
        (0, 0, 0) // Default to black for unknown indices
    }
}

impl JavaMapItemDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMapItemDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMapItemDataPacket {
            map_id: 1,
            scale: 0,
            locked: false,
            icons: vec![],
            data: None,
        };
        assert_eq!(packet.map_id, 1);
    }
}
