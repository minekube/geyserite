//! Camera position implementation
//!
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraPosition.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/GeyserCameraPosition.java

use bedrockrs_proto_core::types::Vec3;
use geyserite_api::bedrock::camera::{CameraEaseType, CameraFade, CameraPosition};

/// Camera position with transition settings
#[derive(Debug, Clone)]
pub struct GeyserCameraPosition {
    camera_fade: Option<CameraFade>,
    render_player_effects: bool,
    player_position_for_audio: bool,
    ease_type: Option<CameraEaseType>,
    ease_seconds: f32,
    position: Vec3<f32>,
    rotation_x: i32, // -90 to 90
    rotation_y: i32,
    facing_position: Option<Vec3<f32>>,
}

impl GeyserCameraPosition {
    /// Creates a new camera position
    pub fn new(
        camera_fade: Option<CameraFade>,
        render_player_effects: bool,
        player_position_for_audio: bool,
        ease_type: Option<CameraEaseType>,
        ease_seconds: f32,
        position: Vec3<f32>,
        rotation_x: i32,
        rotation_y: i32,
        facing_position: Option<Vec3<f32>>,
    ) -> Self {
        Self {
            camera_fade,
            render_player_effects,
            player_position_for_audio,
            ease_type,
            ease_seconds,
            position,
            rotation_x,
            rotation_y,
            facing_position,
        }
    }

    /// Creates a builder
    pub fn builder() -> Builder {
        Builder::default()
    }
}

impl CameraPosition for GeyserCameraPosition {
    fn camera_fade(&self) -> Option<&CameraFade> {
        self.camera_fade.as_ref()
    }

    fn render_player_effects(&self) -> bool {
        self.render_player_effects
    }

    fn player_position_for_audio(&self) -> bool {
        self.player_position_for_audio
    }

    fn ease_type(&self) -> Option<CameraEaseType> {
        self.ease_type
    }

    fn ease_seconds(&self) -> f32 {
        self.ease_seconds
    }

    fn position(&self) -> Vec3<f32> {
        self.position
    }

    fn rotation_x(&self) -> i32 {
        self.rotation_x
    }

    fn rotation_y(&self) -> i32 {
        self.rotation_y
    }

    fn facing_position(&self) -> Option<Vec3<f32>> {
        self.facing_position
    }
}

/// Builder for camera position
#[derive(Default)]
pub struct Builder {
    camera_fade: Option<CameraFade>,
    render_player_effects: bool,
    player_position_for_audio: bool,
    ease_type: Option<CameraEaseType>,
    ease_seconds: f32,
    position: Option<Vec3<f32>>,
    rotation_x: i32,
    rotation_y: i32,
    facing_position: Option<Vec3<f32>>,
}

impl Builder {
    /// Sets the camera fade
    pub fn camera_fade(mut self, camera_fade: Option<CameraFade>) -> Self {
        self.camera_fade = camera_fade;
        self
    }

    /// Sets whether to render player effects
    pub fn render_player_effects(mut self, render_player_effects: bool) -> Self {
        self.render_player_effects = render_player_effects;
        self
    }

    /// Sets whether to use player position for audio
    pub fn player_position_for_audio(mut self, player_position_for_audio: bool) -> Self {
        self.player_position_for_audio = player_position_for_audio;
        self
    }

    /// Sets the ease type
    pub fn ease_type(mut self, ease_type: Option<CameraEaseType>) -> Self {
        self.ease_type = ease_type;
        self
    }

    /// Sets the ease duration in seconds
    pub fn ease_seconds(mut self, ease_seconds: f32) -> Result<Self, String> {
        if ease_seconds < 0.0 {
            return Err("Camera ease duration cannot be negative!".to_string());
        }
        self.ease_seconds = ease_seconds;
        Ok(self)
    }

    /// Sets the camera position
    pub fn position(mut self, position: Vec3<f32>) -> Self {
        self.position = Some(position);
        self
    }

    /// Sets the X-axis rotation (-90 to 90)
    pub fn rotation_x(mut self, rotation_x: i32) -> Result<Self, String> {
        if rotation_x < -90 || rotation_x > 90 {
            return Err("x-axis rotation needs to be between -90 and 90 degrees.".to_string());
        }
        self.rotation_x = rotation_x;
        Ok(self)
    }

    /// Sets the Y-axis rotation
    pub fn rotation_y(mut self, rotation_y: i32) -> Self {
        self.rotation_y = rotation_y;
        self
    }

    /// Sets the facing position
    pub fn facing_position(mut self, facing_position: Option<Vec3<f32>>) -> Self {
        self.facing_position = facing_position;
        self
    }

    /// Builds the camera position
    pub fn build(self) -> Result<GeyserCameraPosition, String> {
        if self.ease_seconds > 0.0 && self.ease_type.is_none() {
            return Err(
                "Camera ease type cannot be null if ease duration is greater than 0".to_string()
            );
        }

        let position = self
            .position
            .ok_or_else(|| "camera position must be non null!".to_string())?;

        Ok(GeyserCameraPosition::new(
            self.camera_fade,
            self.render_player_effects,
            self.player_position_for_audio,
            self.ease_type,
            self.ease_seconds,
            position,
            self.rotation_x,
            self.rotation_y,
            self.facing_position,
        ))
    }
}
