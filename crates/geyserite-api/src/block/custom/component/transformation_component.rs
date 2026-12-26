//! Transformation component for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/TransformationComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/TransformationComponent.java

/// Transformation component for a custom block
///
/// Stores rotation, scale, and translation values for block transformations.
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/TransformationComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/TransformationComponent.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformationComponent {
    /// Rotation on the x axis
    pub rx: i32,
    /// Rotation on the y axis
    pub ry: i32,
    /// Rotation on the z axis
    pub rz: i32,
    /// Scale on the x axis
    pub sx: f32,
    /// Scale on the y axis
    pub sy: f32,
    /// Scale on the z axis
    pub sz: f32,
    /// Translation on the x axis
    pub tx: f32,
    /// Translation on the y axis
    pub ty: f32,
    /// Translation on the z axis
    pub tz: f32,
}

impl TransformationComponent {
    /// Create a new transformation component with all values
    ///
    /// # Parameters
    /// - `rx`: Rotation on the x axis
    /// - `ry`: Rotation on the y axis
    /// - `rz`: Rotation on the z axis
    /// - `sx`: Scale on the x axis
    /// - `sy`: Scale on the y axis
    /// - `sz`: Scale on the z axis
    /// - `tx`: Translation on the x axis
    /// - `ty`: Translation on the y axis
    /// - `tz`: Translation on the z axis
    #[expect(clippy::too_many_arguments, reason = "the constructor of Java")]
    pub fn new(
        rx: i32,
        ry: i32,
        rz: i32,
        sx: f32,
        sy: f32,
        sz: f32,
        tx: f32,
        ty: f32,
        tz: f32,
    ) -> Self {
        Self {
            rx,
            ry,
            rz,
            sx,
            sy,
            sz,
            tx,
            ty,
            tz,
        }
    }

    /// Create a transformation with only rotation values
    ///
    /// Uses default scale (1, 1, 1) and translation (0, 0, 0).
    ///
    /// # Parameters
    /// - `rx`: Rotation on the x axis
    /// - `ry`: Rotation on the y axis
    /// - `rz`: Rotation on the z axis
    pub fn with_rotation(rx: i32, ry: i32, rz: i32) -> Self {
        Self::new(rx, ry, rz, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0)
    }

    /// Create a transformation with rotation and scale values
    ///
    /// Uses default translation (0, 0, 0).
    ///
    /// # Parameters
    /// - `rx`: Rotation on the x axis
    /// - `ry`: Rotation on the y axis
    /// - `rz`: Rotation on the z axis
    /// - `sx`: Scale on the x axis
    /// - `sy`: Scale on the y axis
    /// - `sz`: Scale on the z axis
    pub fn with_rotation_and_scale(
        rx: i32,
        ry: i32,
        rz: i32,
        sx: f32,
        sy: f32,
        sz: f32,
    ) -> Self {
        Self::new(rx, ry, rz, sx, sy, sz, 0.0, 0.0, 0.0)
    }
}
