//! Banner pattern and dye color definitions
//!
//! Ported from:
//! - org/geysermc/geyser/inventory/item/BannerPattern.java
//! - org/geysermc/geyser/inventory/item/DyeColor.java
//! - org/geysermc/geyser/item/type/BannerItem.java (helper functions)
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/item
//!
//! Maps banner patterns and dye colors between Java and Bedrock editions.

use std::collections::HashMap;
use once_cell::sync::Lazy;

use crate::translator::level::block::entity::NbtValue;

/// Banner pattern enum
///
/// Maps banner patterns between Java identifiers and Bedrock short codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BannerPattern {
    Base = 0,
    SquareBottomLeft = 1,
    SquareBottomRight = 2,
    SquareTopLeft = 3,
    SquareTopRight = 4,
    StripeBottom = 5,
    StripeTop = 6,
    StripeLeft = 7,
    StripeRight = 8,
    StripeCenter = 9,
    StripeMiddle = 10,
    StripeDownright = 11,
    StripeDownleft = 12,
    SmallStripes = 13,
    Cross = 14,
    StraightCross = 15,
    TriangleBottom = 16,
    TriangleTop = 17,
    TrianglesBottom = 18,
    TrianglesTop = 19,
    DiagonalLeft = 20,
    DiagonalUpRight = 21,
    DiagonalUpLeft = 22,
    DiagonalRight = 23,
    Circle = 24,
    Rhombus = 25,
    HalfVertical = 26,
    HalfHorizontal = 27,
    HalfVerticalRight = 28,
    HalfHorizontalBottom = 29,
    Border = 30,
    CurlyBorder = 31,
    Gradient = 32,
    GradientUp = 33,
    Bricks = 34,
    Globe = 35,
    Creeper = 36,
    Skull = 37,
    Flower = 38,
    Mojang = 39,
    Piglin = 40,
    Flow = 41,
    Guster = 42,
}

impl BannerPattern {
    /// Get the Java identifier for this pattern (e.g., "minecraft:base")
    pub fn java_identifier(&self) -> &'static str {
        match self {
            Self::Base => "minecraft:base",
            Self::SquareBottomLeft => "minecraft:square_bottom_left",
            Self::SquareBottomRight => "minecraft:square_bottom_right",
            Self::SquareTopLeft => "minecraft:square_top_left",
            Self::SquareTopRight => "minecraft:square_top_right",
            Self::StripeBottom => "minecraft:stripe_bottom",
            Self::StripeTop => "minecraft:stripe_top",
            Self::StripeLeft => "minecraft:stripe_left",
            Self::StripeRight => "minecraft:stripe_right",
            Self::StripeCenter => "minecraft:stripe_center",
            Self::StripeMiddle => "minecraft:stripe_middle",
            Self::StripeDownright => "minecraft:stripe_downright",
            Self::StripeDownleft => "minecraft:stripe_downleft",
            Self::SmallStripes => "minecraft:small_stripes",
            Self::Cross => "minecraft:cross",
            Self::StraightCross => "minecraft:straight_cross",
            Self::TriangleBottom => "minecraft:triangle_bottom",
            Self::TriangleTop => "minecraft:triangle_top",
            Self::TrianglesBottom => "minecraft:triangles_bottom",
            Self::TrianglesTop => "minecraft:triangles_top",
            Self::DiagonalLeft => "minecraft:diagonal_left",
            Self::DiagonalUpRight => "minecraft:diagonal_up_right",
            Self::DiagonalUpLeft => "minecraft:diagonal_up_left",
            Self::DiagonalRight => "minecraft:diagonal_right",
            Self::Circle => "minecraft:circle",
            Self::Rhombus => "minecraft:rhombus",
            Self::HalfVertical => "minecraft:half_vertical",
            Self::HalfHorizontal => "minecraft:half_horizontal",
            Self::HalfVerticalRight => "minecraft:half_vertical_right",
            Self::HalfHorizontalBottom => "minecraft:half_horizontal_bottom",
            Self::Border => "minecraft:border",
            Self::CurlyBorder => "minecraft:curly_border",
            Self::Gradient => "minecraft:gradient",
            Self::GradientUp => "minecraft:gradient_up",
            Self::Bricks => "minecraft:bricks",
            Self::Globe => "minecraft:globe",
            Self::Creeper => "minecraft:creeper",
            Self::Skull => "minecraft:skull",
            Self::Flower => "minecraft:flower",
            Self::Mojang => "minecraft:mojang",
            Self::Piglin => "minecraft:piglin",
            Self::Flow => "minecraft:flow",
            Self::Guster => "minecraft:guster",
        }
    }

    /// Get the Bedrock identifier for this pattern (short code)
    pub fn bedrock_identifier(&self) -> &'static str {
        match self {
            Self::Base => "b",
            Self::SquareBottomLeft => "bl",
            Self::SquareBottomRight => "br",
            Self::SquareTopLeft => "tl",
            Self::SquareTopRight => "tr",
            Self::StripeBottom => "bs",
            Self::StripeTop => "ts",
            Self::StripeLeft => "ls",
            Self::StripeRight => "rs",
            Self::StripeCenter => "cs",
            Self::StripeMiddle => "ms",
            Self::StripeDownright => "drs",
            Self::StripeDownleft => "dls",
            Self::SmallStripes => "ss",
            Self::Cross => "cr",
            Self::StraightCross => "sc",
            Self::TriangleBottom => "bt",
            Self::TriangleTop => "tt",
            Self::TrianglesBottom => "bts",
            Self::TrianglesTop => "tts",
            Self::DiagonalLeft => "ld",
            Self::DiagonalUpRight => "rd",
            Self::DiagonalUpLeft => "lud",
            Self::DiagonalRight => "rud",
            Self::Circle => "mc",
            Self::Rhombus => "mr",
            Self::HalfVertical => "vh",
            Self::HalfHorizontal => "hh",
            Self::HalfVerticalRight => "vhr",
            Self::HalfHorizontalBottom => "hhb",
            Self::Border => "bo",
            Self::CurlyBorder => "cbo",
            Self::Gradient => "gra",
            Self::GradientUp => "gru",
            Self::Bricks => "bri",
            Self::Globe => "glb",
            Self::Creeper => "cre",
            Self::Skull => "sku",
            Self::Flower => "flo",
            Self::Mojang => "moj",
            Self::Piglin => "pig",
            Self::Flow => "flw",
            Self::Guster => "gus",
        }
    }

    /// Get the enum ordinal value
    pub fn ordinal(&self) -> u8 {
        *self as u8
    }

    /// Look up a pattern by its Java identifier
    pub fn from_java_identifier(identifier: &str) -> Option<Self> {
        JAVA_TO_PATTERN.get(identifier).copied()
    }

    /// Look up a pattern by its Bedrock identifier
    pub fn from_bedrock_identifier(identifier: &str) -> Option<Self> {
        BEDROCK_TO_PATTERN.get(identifier).copied()
    }

    /// Get all patterns
    pub fn values() -> &'static [BannerPattern] {
        &ALL_PATTERNS
    }
}

/// All banner patterns in order
static ALL_PATTERNS: [BannerPattern; 43] = [
    BannerPattern::Base,
    BannerPattern::SquareBottomLeft,
    BannerPattern::SquareBottomRight,
    BannerPattern::SquareTopLeft,
    BannerPattern::SquareTopRight,
    BannerPattern::StripeBottom,
    BannerPattern::StripeTop,
    BannerPattern::StripeLeft,
    BannerPattern::StripeRight,
    BannerPattern::StripeCenter,
    BannerPattern::StripeMiddle,
    BannerPattern::StripeDownright,
    BannerPattern::StripeDownleft,
    BannerPattern::SmallStripes,
    BannerPattern::Cross,
    BannerPattern::StraightCross,
    BannerPattern::TriangleBottom,
    BannerPattern::TriangleTop,
    BannerPattern::TrianglesBottom,
    BannerPattern::TrianglesTop,
    BannerPattern::DiagonalLeft,
    BannerPattern::DiagonalUpRight,
    BannerPattern::DiagonalUpLeft,
    BannerPattern::DiagonalRight,
    BannerPattern::Circle,
    BannerPattern::Rhombus,
    BannerPattern::HalfVertical,
    BannerPattern::HalfHorizontal,
    BannerPattern::HalfVerticalRight,
    BannerPattern::HalfHorizontalBottom,
    BannerPattern::Border,
    BannerPattern::CurlyBorder,
    BannerPattern::Gradient,
    BannerPattern::GradientUp,
    BannerPattern::Bricks,
    BannerPattern::Globe,
    BannerPattern::Creeper,
    BannerPattern::Skull,
    BannerPattern::Flower,
    BannerPattern::Mojang,
    BannerPattern::Piglin,
    BannerPattern::Flow,
    BannerPattern::Guster,
];

/// Mapping from Java identifier to pattern
static JAVA_TO_PATTERN: Lazy<HashMap<&'static str, BannerPattern>> = Lazy::new(|| {
    let mut map = HashMap::new();
    for pattern in ALL_PATTERNS {
        map.insert(pattern.java_identifier(), pattern);
    }
    map
});

/// Mapping from Bedrock identifier to pattern
static BEDROCK_TO_PATTERN: Lazy<HashMap<&'static str, BannerPattern>> = Lazy::new(|| {
    let mut map = HashMap::new();
    for pattern in ALL_PATTERNS {
        map.insert(pattern.bedrock_identifier(), pattern);
    }
    map
});

/// Patterns that don't require an item in the loom pattern slot
/// These can be selected just by clicking a button in Java
///
/// Based on the `no_item_required` tag in Java's banner_pattern registry
pub static NO_ITEM_REQUIRED_PATTERNS: &[BannerPattern] = &[
    BannerPattern::SquareBottomLeft,
    BannerPattern::SquareBottomRight,
    BannerPattern::SquareTopLeft,
    BannerPattern::SquareTopRight,
    BannerPattern::StripeBottom,
    BannerPattern::StripeTop,
    BannerPattern::StripeLeft,
    BannerPattern::StripeRight,
    BannerPattern::StripeCenter,
    BannerPattern::StripeMiddle,
    BannerPattern::StripeDownright,
    BannerPattern::StripeDownleft,
    BannerPattern::SmallStripes,
    BannerPattern::Cross,
    BannerPattern::StraightCross,
    BannerPattern::TriangleBottom,
    BannerPattern::TriangleTop,
    BannerPattern::TrianglesBottom,
    BannerPattern::TrianglesTop,
    BannerPattern::DiagonalLeft,
    BannerPattern::DiagonalUpRight,
    BannerPattern::DiagonalUpLeft,
    BannerPattern::DiagonalRight,
    BannerPattern::Circle,
    BannerPattern::Rhombus,
    BannerPattern::HalfVertical,
    BannerPattern::HalfHorizontal,
    BannerPattern::HalfVerticalRight,
    BannerPattern::HalfHorizontalBottom,
    BannerPattern::Border,
    BannerPattern::CurlyBorder,
    BannerPattern::Gradient,
    BannerPattern::GradientUp,
    BannerPattern::Bricks,
];

/// Get the loom button index for a pattern that doesn't require an item
///
/// Returns the index that should be sent in ServerboundContainerButtonClickPacket
/// when selecting this pattern in the loom.
pub fn get_loom_button_index(bedrock_pattern_id: &str) -> Option<i32> {
    let pattern = BannerPattern::from_bedrock_identifier(bedrock_pattern_id)?;

    // Find the index in the NO_ITEM_REQUIRED_PATTERNS list
    NO_ITEM_REQUIRED_PATTERNS
        .iter()
        .position(|&p| p == pattern)
        .map(|idx| idx as i32)
}

// =============================================================================
// DyeColor
// =============================================================================

/// Dye colors used in Minecraft
///
/// Ported from: org/geysermc/geyser/inventory/item/DyeColor.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DyeColor {
    White = 0,
    Orange = 1,
    Magenta = 2,
    LightBlue = 3,
    Yellow = 4,
    Lime = 5,
    Pink = 6,
    Gray = 7,
    LightGray = 8,
    Cyan = 9,
    Purple = 10,
    Blue = 11,
    Brown = 12,
    Green = 13,
    Red = 14,
    Black = 15,
}

impl DyeColor {
    /// Get the Java identifier for this color (e.g., "white", "light_blue")
    pub fn java_identifier(&self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Orange => "orange",
            Self::Magenta => "magenta",
            Self::LightBlue => "light_blue",
            Self::Yellow => "yellow",
            Self::Lime => "lime",
            Self::Pink => "pink",
            Self::Gray => "gray",
            Self::LightGray => "light_gray",
            Self::Cyan => "cyan",
            Self::Purple => "purple",
            Self::Blue => "blue",
            Self::Brown => "brown",
            Self::Green => "green",
            Self::Red => "red",
            Self::Black => "black",
        }
    }

    /// Get the ordinal value (0-15)
    pub fn ordinal(&self) -> u8 {
        *self as u8
    }

    /// Get DyeColor by ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::White),
            1 => Some(Self::Orange),
            2 => Some(Self::Magenta),
            3 => Some(Self::LightBlue),
            4 => Some(Self::Yellow),
            5 => Some(Self::Lime),
            6 => Some(Self::Pink),
            7 => Some(Self::Gray),
            8 => Some(Self::LightGray),
            9 => Some(Self::Cyan),
            10 => Some(Self::Purple),
            11 => Some(Self::Blue),
            12 => Some(Self::Brown),
            13 => Some(Self::Green),
            14 => Some(Self::Red),
            15 => Some(Self::Black),
            _ => None,
        }
    }

    /// Get DyeColor by Java identifier
    pub fn from_java_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            "white" => Some(Self::White),
            "orange" => Some(Self::Orange),
            "magenta" => Some(Self::Magenta),
            "light_blue" => Some(Self::LightBlue),
            "yellow" => Some(Self::Yellow),
            "lime" => Some(Self::Lime),
            "pink" => Some(Self::Pink),
            "gray" => Some(Self::Gray),
            "light_gray" => Some(Self::LightGray),
            "cyan" => Some(Self::Cyan),
            "purple" => Some(Self::Purple),
            "blue" => Some(Self::Blue),
            "brown" => Some(Self::Brown),
            "green" => Some(Self::Green),
            "red" => Some(Self::Red),
            "black" => Some(Self::Black),
            _ => None,
        }
    }

    /// Get a DyeColor by ID, falling back to `default_value` if `id` is `None` or out of range.
    ///
    /// Ported from: `DyeColor.getOrDefault(Integer, DyeColor)`.
    pub fn get_or_default(id: Option<i32>, default_value: DyeColor) -> DyeColor {
        match id {
            None => default_value,
            Some(id) => u8::try_from(id)
                .ok()
                .and_then(Self::from_id)
                .unwrap_or(default_value),
        }
    }

    /// The RGB color this dye tints when mixed (e.g. leather armor), taken from Mojang's own
    /// `DyeColor.TEXTURE_DIFFUSE_COLOR` and forced fully opaque, matching Java exactly.
    ///
    /// Ported from: `DyeColor.getTextureDiffuseColor()` (the `textureDiffuseColor` field, set in
    /// the constructor via `ColorUtils.argbOpaque(textureDiffuseColor)`).
    pub fn texture_diffuse_color(&self) -> i32 {
        let rgb: i32 = match self {
            Self::White => 0xf9fffe,
            Self::Orange => 0xf9801d,
            Self::Magenta => 0xc74ebd,
            Self::LightBlue => 0x3ab3da,
            Self::Yellow => 0xfed83d,
            Self::Lime => 0x80c71f,
            Self::Pink => 0xf38baa,
            Self::Gray => 0x474f52,
            Self::LightGray => 0x9d9d97,
            Self::Cyan => 0x169c9c,
            Self::Purple => 0x8932b8,
            Self::Blue => 0x3c44aa,
            Self::Brown => 0x835432,
            Self::Green => 0x5e7c16,
            Self::Red => 0xb02e26,
            Self::Black => 0x1d1d21,
        };
        crate::util::color_utils::argb_opaque(rgb)
    }
}

// =============================================================================
// Ominous Banner Detection & Pattern Conversion
// =============================================================================

/// The pattern for an ominous banner (raid banner)
///
/// Ported from: org/geysermc/geyser/item/type/BannerItem.java
pub static OMINOUS_BANNER_PATTERN: &[(BannerPattern, DyeColor)] = &[
    (BannerPattern::Rhombus, DyeColor::Cyan),
    (BannerPattern::StripeBottom, DyeColor::LightGray),
    (BannerPattern::StripeCenter, DyeColor::Gray),
    (BannerPattern::Border, DyeColor::LightGray),
    (BannerPattern::StripeMiddle, DyeColor::Black),
    (BannerPattern::HalfHorizontal, DyeColor::LightGray),
    (BannerPattern::Circle, DyeColor::LightGray),
    (BannerPattern::Border, DyeColor::Black),
];

/// Check if a list of block entity pattern NBT represents an ominous banner
///
/// Ported from: BannerItem.isOminous(List<NbtMap>)
pub fn is_ominous_banner(patterns: &[(&str, &str)]) -> bool {
    if patterns.len() != OMINOUS_BANNER_PATTERN.len() {
        return false;
    }

    for (i, (pattern_id, color_id)) in patterns.iter().enumerate() {
        let (expected_pattern, expected_color) = OMINOUS_BANNER_PATTERN[i];

        // Check color
        if let Some(color) = DyeColor::from_java_identifier(color_id) {
            if color != expected_color {
                return false;
            }
        } else {
            return false;
        }

        // Check pattern - strip "minecraft:" prefix if present
        let pattern_key = pattern_id.strip_prefix("minecraft:").unwrap_or(pattern_id);
        let full_pattern_id = if pattern_key.contains(':') {
            pattern_id.to_string()
        } else {
            format!("minecraft:{}", pattern_key)
        };

        if let Some(pattern) = BannerPattern::from_java_identifier(&full_pattern_id) {
            if pattern != expected_pattern {
                return false;
            }
        } else {
            return false;
        }
    }

    true
}

/// Convert Java banner pattern NBT to Bedrock format
///
/// Ported from: BannerItem.convertBannerPattern(List<NbtMap>)
///
/// Takes a list of (pattern_id, color_id) tuples from Java NBT and returns
/// Bedrock NBT format.
pub fn convert_banner_pattern(patterns: &[(&str, &str)]) -> Vec<(String, NbtValue)> {
    let mut result = Vec::new();

    for (pattern_id, color_id) in patterns {
        // Get Bedrock pattern identifier
        // Strip "minecraft:" prefix if present for lookup
        let pattern_key = pattern_id.strip_prefix("minecraft:").unwrap_or(pattern_id);
        let full_pattern_id = if pattern_key.contains(':') {
            pattern_id.to_string()
        } else {
            format!("minecraft:{}", pattern_key)
        };

        let bedrock_pattern = if let Some(pattern) = BannerPattern::from_java_identifier(&full_pattern_id) {
            pattern.bedrock_identifier().to_string()
        } else {
            continue; // Skip unknown patterns
        };

        // Get color (Bedrock uses inverted color: 15 - ordinal)
        let bedrock_color = if let Some(color) = DyeColor::from_java_identifier(color_id) {
            15 - color.ordinal() as i32
        } else {
            continue; // Skip unknown colors
        };

        // Build the pattern compound
        let pattern_compound = vec![
            ("Pattern".to_string(), NbtValue::String(bedrock_pattern)),
            ("Color".to_string(), NbtValue::Int(bedrock_color)),
        ];

        result.push(("".to_string(), NbtValue::Compound(pattern_compound)));
    }

    result
}

/// Convert banner patterns from nbtx::Value format to Bedrock format
///
/// This is a convenience function that extracts pattern data from parsed NBT
pub fn convert_banner_patterns_from_nbt(java_patterns: &[nbtx::Value]) -> Vec<NbtValue> {
    let mut result = Vec::new();

    for pattern_nbt in java_patterns {
        if let nbtx::Value::Compound(compound) = pattern_nbt {
            let pattern_id = compound.get("pattern").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            });
            let color_id = compound.get("color").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            });

            if let (Some(pattern), Some(color)) = (pattern_id, color_id) {
                // Strip "minecraft:" prefix if present for lookup
                let pattern_key = pattern.strip_prefix("minecraft:").unwrap_or(pattern);
                let full_pattern_id = if pattern_key.contains(':') {
                    pattern.to_string()
                } else {
                    format!("minecraft:{}", pattern_key)
                };

                let bedrock_pattern = if let Some(bp) = BannerPattern::from_java_identifier(&full_pattern_id) {
                    bp.bedrock_identifier().to_string()
                } else {
                    continue;
                };

                let bedrock_color = if let Some(dc) = DyeColor::from_java_identifier(color) {
                    15 - dc.ordinal() as i32
                } else {
                    continue;
                };

                let pattern_compound = vec![
                    ("Pattern".to_string(), NbtValue::String(bedrock_pattern)),
                    ("Color".to_string(), NbtValue::Int(bedrock_color)),
                ];

                result.push(NbtValue::Compound(pattern_compound));
            }
        }
    }

    result
}

/// Check if nbtx::Value patterns represent an ominous banner
pub fn is_ominous_banner_nbt(patterns: &[nbtx::Value]) -> bool {
    if patterns.len() != OMINOUS_BANNER_PATTERN.len() {
        return false;
    }

    for (i, pattern_nbt) in patterns.iter().enumerate() {
        if let nbtx::Value::Compound(compound) = pattern_nbt {
            let pattern_id = compound.get("pattern").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            });
            let color_id = compound.get("color").and_then(|v| {
                if let nbtx::Value::String(s) = v { Some(s.as_str()) } else { None }
            });

            if let (Some(pattern), Some(color)) = (pattern_id, color_id) {
                let (expected_pattern, expected_color) = OMINOUS_BANNER_PATTERN[i];

                // Check color
                if let Some(dc) = DyeColor::from_java_identifier(color) {
                    if dc != expected_color {
                        return false;
                    }
                } else {
                    return false;
                }

                // Check pattern
                let pattern_key = pattern.strip_prefix("minecraft:").unwrap_or(pattern);
                let full_pattern_id = if pattern_key.contains(':') {
                    pattern.to_string()
                } else {
                    format!("minecraft:{}", pattern_key)
                };

                if let Some(bp) = BannerPattern::from_java_identifier(&full_pattern_id) {
                    if bp != expected_pattern {
                        return false;
                    }
                } else {
                    return false;
                }
            } else {
                return false;
            }
        } else {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_java_to_bedrock_mapping() {
        assert_eq!(
            BannerPattern::from_java_identifier("minecraft:base"),
            Some(BannerPattern::Base)
        );
        assert_eq!(
            BannerPattern::Base.bedrock_identifier(),
            "b"
        );
    }

    #[test]
    fn test_bedrock_to_java_mapping() {
        assert_eq!(
            BannerPattern::from_bedrock_identifier("cre"),
            Some(BannerPattern::Creeper)
        );
        assert_eq!(
            BannerPattern::Creeper.java_identifier(),
            "minecraft:creeper"
        );
    }

    #[test]
    fn test_loom_button_index() {
        // First pattern in no_item_required list
        assert_eq!(get_loom_button_index("bl"), Some(0));
        // Second pattern
        assert_eq!(get_loom_button_index("br"), Some(1));
        // Last pattern in list
        assert_eq!(get_loom_button_index("bri"), Some(33));
        // Pattern that requires an item (not in list)
        assert_eq!(get_loom_button_index("glb"), None);
    }

    #[test]
    fn test_all_patterns_have_unique_identifiers() {
        let java_ids: std::collections::HashSet<_> = ALL_PATTERNS
            .iter()
            .map(|p| p.java_identifier())
            .collect();
        let bedrock_ids: std::collections::HashSet<_> = ALL_PATTERNS
            .iter()
            .map(|p| p.bedrock_identifier())
            .collect();

        assert_eq!(java_ids.len(), ALL_PATTERNS.len());
        assert_eq!(bedrock_ids.len(), ALL_PATTERNS.len());
    }

    #[test]
    fn test_dye_color_from_id() {
        assert_eq!(DyeColor::from_id(0), Some(DyeColor::White));
        assert_eq!(DyeColor::from_id(15), Some(DyeColor::Black));
        assert_eq!(DyeColor::from_id(16), None);
    }

    #[test]
    fn test_dye_color_from_java_identifier() {
        assert_eq!(
            DyeColor::from_java_identifier("light_blue"),
            Some(DyeColor::LightBlue)
        );
        assert_eq!(
            DyeColor::from_java_identifier("cyan"),
            Some(DyeColor::Cyan)
        );
        assert_eq!(DyeColor::from_java_identifier("invalid"), None);
    }

    #[test]
    fn test_dye_color_get_or_default() {
        assert_eq!(
            DyeColor::get_or_default(Some(0), DyeColor::Black),
            DyeColor::White
        );
        assert_eq!(
            DyeColor::get_or_default(Some(15), DyeColor::Black),
            DyeColor::Black
        );
        // Out of range falls back to the default, matching Java's getById returning null.
        assert_eq!(
            DyeColor::get_or_default(Some(16), DyeColor::Red),
            DyeColor::Red
        );
        assert_eq!(
            DyeColor::get_or_default(Some(-1), DyeColor::Red),
            DyeColor::Red
        );
        // None (Java's null Integer) falls back to the default.
        assert_eq!(DyeColor::get_or_default(None, DyeColor::Cyan), DyeColor::Cyan);
    }

    #[test]
    fn test_dye_color_texture_diffuse_color_is_opaque() {
        // Matches Java: constructor applies ColorUtils.argbOpaque(textureDiffuseColor).
        let color = DyeColor::White.texture_diffuse_color();
        assert_eq!((color >> 24) & 0xFF, 0xFF);
        assert_eq!(color & 0x00FFFFFF, 0xf9fffe);

        let black = DyeColor::Black.texture_diffuse_color();
        assert_eq!(black & 0x00FFFFFF, 0x1d1d21);
    }

    #[test]
    fn test_ominous_banner_detection() {
        let ominous_patterns = vec![
            ("minecraft:rhombus", "cyan"),
            ("minecraft:stripe_bottom", "light_gray"),
            ("minecraft:stripe_center", "gray"),
            ("minecraft:border", "light_gray"),
            ("minecraft:stripe_middle", "black"),
            ("minecraft:half_horizontal", "light_gray"),
            ("minecraft:circle", "light_gray"),
            ("minecraft:border", "black"),
        ];

        assert!(is_ominous_banner(&ominous_patterns));

        // Wrong color should fail
        let wrong_color = vec![
            ("minecraft:rhombus", "red"), // Wrong color
            ("minecraft:stripe_bottom", "light_gray"),
            ("minecraft:stripe_center", "gray"),
            ("minecraft:border", "light_gray"),
            ("minecraft:stripe_middle", "black"),
            ("minecraft:half_horizontal", "light_gray"),
            ("minecraft:circle", "light_gray"),
            ("minecraft:border", "black"),
        ];
        assert!(!is_ominous_banner(&wrong_color));

        // Wrong length should fail
        let wrong_length: Vec<(&str, &str)> = vec![
            ("minecraft:rhombus", "cyan"),
        ];
        assert!(!is_ominous_banner(&wrong_length));
    }

    #[test]
    fn test_convert_banner_pattern() {
        let patterns = vec![
            ("minecraft:creeper", "black"),
        ];

        let converted = convert_banner_pattern(&patterns);
        assert_eq!(converted.len(), 1);

        // Check the compound structure
        if let NbtValue::Compound(fields) = &converted[0].1 {
            let pattern = fields.iter().find(|(k, _)| k == "Pattern");
            let color = fields.iter().find(|(k, _)| k == "Color");

            if let (Some((_, NbtValue::String(p))), Some((_, NbtValue::Int(c)))) = (pattern, color) {
                assert_eq!(p, "cre"); // Creeper bedrock ID
                assert_eq!(*c, 0); // 15 - 15 (black) = 0
            } else {
                panic!("Expected Pattern and Color fields");
            }
        } else {
            panic!("Expected Compound");
        }
    }
}
