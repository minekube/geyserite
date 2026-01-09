//! Camera position instruction
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraPosition.java

use super::ease_type::CameraEaseType;
use super::fade::CameraFadeInstruction;

/// 3D vector for camera positions
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3f {
    /// Create a new vector
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Zero vector
    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }
}

/// Camera position instruction
///
/// Pins the client camera to a specific position and rotation.
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
#[derive(Debug, Clone)]
pub struct CameraPositionInstruction {
    /// Camera position
    pub position: Vec3f,
    /// Ease type for smooth transition
    pub ease_type: Option<CameraEaseType>,
    /// Camera fade to apply during transition
    pub camera_fade: Option<CameraFadeInstruction>,
    /// Easing duration in seconds
    pub ease_seconds: f32,
    /// X-axis rotation (-90 to 90)
    pub rotation_x: i32,
    /// Y-axis rotation
    pub rotation_y: i32,
    /// Position to face (overrides rotation if set)
    pub facing_position: Option<Vec3f>,
    /// Whether to render player effects on camera
    pub render_player_effects: bool,
    /// Whether to use player position for directional audio
    pub player_position_for_audio: bool,
}

impl CameraPositionInstruction {
    /// Create a builder
    pub fn builder() -> CameraPositionBuilder {
        CameraPositionBuilder::new()
    }

    /// Get the camera position
    pub fn position(&self) -> &Vec3f {
        &self.position
    }

    /// Get the ease type
    pub fn ease_type(&self) -> Option<&CameraEaseType> {
        self.ease_type.as_ref()
    }

    /// Get the camera fade
    pub fn camera_fade(&self) -> Option<&CameraFadeInstruction> {
        self.camera_fade.as_ref()
    }

    /// Get easing duration
    pub fn ease_seconds(&self) -> f32 {
        self.ease_seconds
    }

    /// Get X-axis rotation (clamped -90 to 90)
    pub fn rotation_x(&self) -> i32 {
        self.rotation_x.clamp(-90, 90)
    }

    /// Get Y-axis rotation
    pub fn rotation_y(&self) -> i32 {
        self.rotation_y
    }

    /// Get facing position (if set, overrides rotation)
    pub fn facing_position(&self) -> Option<&Vec3f> {
        self.facing_position.as_ref()
    }

    /// Whether player effects should be rendered
    pub fn render_player_effects(&self) -> bool {
        self.render_player_effects
    }

    /// Whether player position should be used for audio
    pub fn player_position_for_audio(&self) -> bool {
        self.player_position_for_audio
    }
}

impl Default for CameraPositionInstruction {
    fn default() -> Self {
        Self {
            position: Vec3f::zero(),
            ease_type: None,
            camera_fade: None,
            ease_seconds: 0.0,
            rotation_x: 0,
            rotation_y: 0,
            facing_position: None,
            render_player_effects: false,
            player_position_for_audio: true,
        }
    }
}

/// Builder for CameraPositionInstruction
#[derive(Debug, Clone, Default)]
pub struct CameraPositionBuilder {
    position: Vec3f,
    ease_type: Option<CameraEaseType>,
    camera_fade: Option<CameraFadeInstruction>,
    ease_seconds: f32,
    rotation_x: i32,
    rotation_y: i32,
    facing_position: Option<Vec3f>,
    render_player_effects: bool,
    player_position_for_audio: bool,
}

impl CameraPositionBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the camera position
    pub fn position(mut self, position: Vec3f) -> Self {
        self.position = position;
        self
    }

    /// Set the ease type
    pub fn ease_type(mut self, ease_type: CameraEaseType) -> Self {
        self.ease_type = Some(ease_type);
        self
    }

    /// Set the camera fade
    pub fn camera_fade(mut self, camera_fade: CameraFadeInstruction) -> Self {
        self.camera_fade = Some(camera_fade);
        self
    }

    /// Set the easing duration
    pub fn ease_seconds(mut self, seconds: f32) -> Self {
        self.ease_seconds = seconds;
        self
    }

    /// Set X-axis rotation (-90 to 90)
    pub fn rotation_x(mut self, rotation: i32) -> Self {
        self.rotation_x = rotation.clamp(-90, 90);
        self
    }

    /// Set Y-axis rotation
    pub fn rotation_y(mut self, rotation: i32) -> Self {
        self.rotation_y = rotation;
        self
    }

    /// Set facing position (overrides rotation)
    pub fn facing_position(mut self, position: Vec3f) -> Self {
        self.facing_position = Some(position);
        self
    }

    /// Set whether to render player effects
    pub fn render_player_effects(mut self, render: bool) -> Self {
        self.render_player_effects = render;
        self
    }

    /// Set whether to use player position for audio
    pub fn player_position_for_audio(mut self, use_player: bool) -> Self {
        self.player_position_for_audio = use_player;
        self
    }

    /// Build the camera position instruction
    pub fn build(self) -> CameraPositionInstruction {
        CameraPositionInstruction {
            position: self.position,
            ease_type: self.ease_type,
            camera_fade: self.camera_fade,
            ease_seconds: self.ease_seconds,
            rotation_x: self.rotation_x,
            rotation_y: self.rotation_y,
            facing_position: self.facing_position,
            render_player_effects: self.render_player_effects,
            player_position_for_audio: self.player_position_for_audio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vec3f() {
        let v = Vec3f::new(1.0, 2.0, 3.0);
        assert_eq!(v.x, 1.0);
        assert_eq!(v.y, 2.0);
        assert_eq!(v.z, 3.0);
    }

    #[test]
    fn test_camera_position() {
        let pos = CameraPositionInstruction::builder()
            .position(Vec3f::new(100.0, 64.0, 200.0))
            .rotation_x(45)
            .rotation_y(90)
            .ease_seconds(2.0)
            .render_player_effects(true)
            .build();

        assert_eq!(pos.position().x, 100.0);
        assert_eq!(pos.rotation_x(), 45);
        assert_eq!(pos.rotation_y(), 90);
        assert!(pos.render_player_effects());
    }

    #[test]
    fn test_rotation_clamping() {
        let pos = CameraPositionInstruction::builder()
            .rotation_x(100) // Should be clamped to 90
            .build();

        assert_eq!(pos.rotation_x(), 90);

        let pos = CameraPositionInstruction::builder()
            .rotation_x(-100) // Should be clamped to -90
            .build();

        assert_eq!(pos.rotation_x(), -90);
    }
}
