//! Custom render offsets for items
//!
//! Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java

/// This is used to store the render offsets of custom items
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/item/custom/CustomRenderOffsets.java
#[derive(Debug, Clone, PartialEq)]
pub struct CustomRenderOffsets {
    pub main_hand: Option<Hand>,
    pub offhand: Option<Hand>,
}

impl CustomRenderOffsets {
    /// Create new custom render offsets
    pub fn new(main_hand: Option<Hand>, offhand: Option<Hand>) -> Self {
        Self { main_hand, offhand }
    }
}

/// The hand that is used for the offset
#[derive(Debug, Clone, PartialEq)]
pub struct Hand {
    pub first_person: Option<Offset>,
    pub third_person: Option<Offset>,
}

impl Hand {
    /// Create new hand offset
    pub fn new(first_person: Option<Offset>, third_person: Option<Offset>) -> Self {
        Self {
            first_person,
            third_person,
        }
    }
}

/// The offset of the item
#[derive(Debug, Clone, PartialEq)]
pub struct Offset {
    pub position: Option<OffsetXYZ>,
    pub rotation: Option<OffsetXYZ>,
    pub scale: Option<OffsetXYZ>,
}

impl Offset {
    /// Create new offset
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

/// X, Y and Z positions for the offset
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetXYZ {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl OffsetXYZ {
    /// Create new XYZ offset
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}
