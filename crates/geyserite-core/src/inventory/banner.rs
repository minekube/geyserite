//! Banner pattern definitions
//!
//! Ported from: org/geysermc/geyser/inventory/item/BannerPattern.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/item/BannerPattern.java
//!
//! Maps banner patterns between Java and Bedrock editions.

use std::collections::HashMap;
use once_cell::sync::Lazy;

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
}
