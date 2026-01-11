//! Custom block components
//!
//! Ported from:
//! - org/geysermc/geyser/api/block/custom/component/BoxComponent.java
//!
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/BoxComponent.java
//!
//! Components for defining custom block behavior in Bedrock.
//!
//! Note: Other component types (CustomBlockComponents, GeometryComponent, MaterialInstance,
//! PlacementConditions, TransformationComponent) are in data.rs and geometry_component.rs

/// Box component for selection and collision boxes
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/BoxComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/BoxComponent.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxComponent {
    /// Origin X coordinate (in 1/16 block units, -8 to 8)
    pub origin_x: f32,
    /// Origin Y coordinate (in 1/16 block units, 0 to 16)
    pub origin_y: f32,
    /// Origin Z coordinate (in 1/16 block units, -8 to 8)
    pub origin_z: f32,
    /// Size X (in 1/16 block units)
    pub size_x: f32,
    /// Size Y (in 1/16 block units)
    pub size_y: f32,
    /// Size Z (in 1/16 block units)
    pub size_z: f32,
}

impl BoxComponent {
    /// Full block box (-8, 0, -8) with size (16, 16, 16)
    pub const FULL_BOX: BoxComponent = BoxComponent {
        origin_x: -8.0,
        origin_y: 0.0,
        origin_z: -8.0,
        size_x: 16.0,
        size_y: 16.0,
        size_z: 16.0,
    };

    /// Empty box (all zeros)
    pub const EMPTY_BOX: BoxComponent = BoxComponent {
        origin_x: 0.0,
        origin_y: 0.0,
        origin_z: 0.0,
        size_x: 0.0,
        size_y: 0.0,
        size_z: 0.0,
    };

    /// Create a new box component
    pub fn new(origin_x: f32, origin_y: f32, origin_z: f32, size_x: f32, size_y: f32, size_z: f32) -> Self {
        Self {
            origin_x,
            origin_y,
            origin_z,
            size_x,
            size_y,
            size_z,
        }
    }

    /// Get a full block box
    pub fn full_box() -> Self {
        Self::FULL_BOX
    }

    /// Get an empty box
    pub fn empty_box() -> Self {
        Self::EMPTY_BOX
    }

    /// Check if this box is empty (zero size)
    pub fn is_empty(&self) -> bool {
        self.size_x == 0.0 && self.size_y == 0.0 && self.size_z == 0.0
    }

    /// Get the minimum corner in world coordinates (0-1 scale)
    pub fn min(&self) -> (f32, f32, f32) {
        (
            (self.origin_x + 8.0) / 16.0,
            self.origin_y / 16.0,
            (self.origin_z + 8.0) / 16.0,
        )
    }

    /// Get the maximum corner in world coordinates (0-1 scale)
    pub fn max(&self) -> (f32, f32, f32) {
        let min = self.min();
        (
            min.0 + self.size_x / 16.0,
            min.1 + self.size_y / 16.0,
            min.2 + self.size_z / 16.0,
        )
    }

    /// Calculate volume
    pub fn volume(&self) -> f32 {
        self.size_x * self.size_y * self.size_z
    }
}

impl Default for BoxComponent {
    fn default() -> Self {
        Self::FULL_BOX
    }
}

/// Collision box type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CollisionType {
    /// No collision
    None,
    /// Full block collision
    Full,
    /// Custom collision shape
    Custom,
}

/// Selection box for custom blocks
#[derive(Debug, Clone)]
pub struct SelectionBox {
    /// Whether selection is enabled
    pub enabled: bool,
    /// The selection box
    pub box_component: BoxComponent,
}

impl SelectionBox {
    /// Create a new selection box
    pub fn new(box_component: BoxComponent) -> Self {
        Self {
            enabled: true,
            box_component,
        }
    }

    /// Create a disabled selection box
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            box_component: BoxComponent::EMPTY_BOX,
        }
    }

    /// Create a full block selection
    pub fn full_block() -> Self {
        Self::new(BoxComponent::FULL_BOX)
    }
}

impl Default for SelectionBox {
    fn default() -> Self {
        Self::full_block()
    }
}

/// Collision box for custom blocks
#[derive(Debug, Clone)]
pub struct CollisionBox {
    /// Whether collision is enabled
    pub enabled: bool,
    /// The collision box
    pub box_component: BoxComponent,
}

impl CollisionBox {
    /// Create a new collision box
    pub fn new(box_component: BoxComponent) -> Self {
        Self {
            enabled: true,
            box_component,
        }
    }

    /// Create a disabled collision box (no collision)
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            box_component: BoxComponent::EMPTY_BOX,
        }
    }

    /// Create a full block collision
    pub fn full_block() -> Self {
        Self::new(BoxComponent::FULL_BOX)
    }
}

impl Default for CollisionBox {
    fn default() -> Self {
        Self::full_block()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_box() {
        let box_comp = BoxComponent::full_box();
        assert_eq!(box_comp.origin_x, -8.0);
        assert_eq!(box_comp.size_x, 16.0);
        assert!(!box_comp.is_empty());
    }

    #[test]
    fn test_empty_box() {
        let box_comp = BoxComponent::empty_box();
        assert!(box_comp.is_empty());
        assert_eq!(box_comp.volume(), 0.0);
    }

    #[test]
    fn test_box_coordinates() {
        let full = BoxComponent::full_box();
        let min = full.min();
        let max = full.max();
        
        // Full box should be 0-1 in all dimensions
        assert!((min.0 - 0.0).abs() < 0.001);
        assert!((min.1 - 0.0).abs() < 0.001);
        assert!((max.0 - 1.0).abs() < 0.001);
        assert!((max.1 - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_selection_box() {
        let selection = SelectionBox::full_block();
        assert!(selection.enabled);
        assert!(!selection.box_component.is_empty());
        
        let disabled = SelectionBox::disabled();
        assert!(!disabled.enabled);
    }
}
