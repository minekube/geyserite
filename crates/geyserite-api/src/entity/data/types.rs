//! Entity metadata value types.
//!
//! Ported from: org/geysermc/geyser/api/entity/data/types/Hitbox.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/data/types/Hitbox.java

/// A three-dimensional floating-point vector used by the public entity API.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3f {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// A two-dimensional vector. A rotation has its pitch in `x` and its yaw in `y`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector2f {
    pub x: f32,
    pub y: f32,
}

impl Vector2f {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// An absolute custom entity hitbox.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hitbox {
    min: Vector3f,
    max: Vector3f,
    pivot: Vector3f,
}

impl Hitbox {
    pub const fn new(min: Vector3f, max: Vector3f, pivot: Vector3f) -> Self {
        Self { min, max, pivot }
    }

    pub const fn min(&self) -> Vector3f {
        self.min
    }
    pub const fn max(&self) -> Vector3f {
        self.max
    }
    pub const fn pivot(&self) -> Vector3f {
        self.pivot
    }
    pub fn builder() -> HitboxBuilder {
        HitboxBuilder::default()
    }
}

/// Builder matching `Hitbox.Builder`; omitted vectors default to zero.
#[derive(Debug, Default)]
pub struct HitboxBuilder {
    min: Option<Vector3f>,
    max: Option<Vector3f>,
    pivot: Option<Vector3f>,
}

impl HitboxBuilder {
    pub fn min(mut self, min: Vector3f) -> Self {
        self.min = Some(min);
        self
    }
    pub fn max(mut self, max: Vector3f) -> Self {
        self.max = Some(max);
        self
    }
    pub fn pivot(mut self, pivot: Vector3f) -> Self {
        self.pivot = Some(pivot);
        self
    }
    pub fn build(self) -> Hitbox {
        Hitbox::new(
            self.min.unwrap_or(Vector3f::ZERO),
            self.max.unwrap_or(Vector3f::ZERO),
            self.pivot.unwrap_or(Vector3f::ZERO),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitbox_builder_defaults_missing_vectors_to_zero() {
        let hitbox = Hitbox::builder().min(Vector3f::new(1.0, 2.0, 3.0)).build();
        assert_eq!(hitbox.min(), Vector3f::new(1.0, 2.0, 3.0));
        assert_eq!(hitbox.max(), Vector3f::ZERO);
        assert_eq!(hitbox.pivot(), Vector3f::ZERO);
    }
}
