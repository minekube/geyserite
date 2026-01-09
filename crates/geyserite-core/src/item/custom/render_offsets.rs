//! Custom item render offsets
//!
//! Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java

/// X, Y and Z positions for an offset
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetXYZ {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl OffsetXYZ {
    /// Create a new XYZ offset
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// The offset of the item (position, rotation, scale)
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
#[derive(Debug, Clone, Default)]
pub struct Offset {
    pub position: Option<OffsetXYZ>,
    pub rotation: Option<OffsetXYZ>,
    pub scale: Option<OffsetXYZ>,
}

impl Offset {
    /// Create a new offset
    pub fn new(
        position: Option<OffsetXYZ>,
        rotation: Option<OffsetXYZ>,
        scale: Option<OffsetXYZ>,
    ) -> Self {
        Self {
            position,
            rotation,
            scale,
        }
    }
}

/// Hand offset data for first and third person views
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
#[derive(Debug, Clone, Default)]
pub struct Hand {
    pub first_person: Option<Offset>,
    pub third_person: Option<Offset>,
}

impl Hand {
    /// Create a new hand offset
    pub fn new(first_person: Option<Offset>, third_person: Option<Offset>) -> Self {
        Self {
            first_person,
            third_person,
        }
    }
}

/// Render offsets for custom items
///
/// This class is used to store the render offsets of custom items.
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
#[derive(Debug, Clone, Default)]
pub struct CustomRenderOffsets {
    pub main_hand: Option<Hand>,
    pub offhand: Option<Hand>,
}

impl CustomRenderOffsets {
    /// Create new render offsets
    pub fn new(main_hand: Option<Hand>, offhand: Option<Hand>) -> Self {
        Self { main_hand, offhand }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_offset_xyz() {
        let offset = OffsetXYZ::new(1.0, 2.0, 3.0);
        assert_eq!(offset.x, 1.0);
        assert_eq!(offset.y, 2.0);
        assert_eq!(offset.z, 3.0);
    }

    #[test]
    fn test_custom_render_offsets() {
        let offsets = CustomRenderOffsets::default();
        assert!(offsets.main_hand.is_none());
        assert!(offsets.offhand.is_none());
    }
}
