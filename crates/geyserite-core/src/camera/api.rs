//! Camera API types
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera
//!
//! Defines the camera control API for Bedrock clients.

use std::collections::HashSet;

/// Camera perspective types
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraPerspective {
    /// First person view
    FirstPerson,
    /// Free camera (not locked to player)
    Free,
    /// Third person view (behind player)
    ThirdPerson,
    /// Third person front view (facing player)
    ThirdPersonFront,
}

impl CameraPerspective {
    /// Get the Bedrock identifier for this perspective
    pub fn id(&self) -> &'static str {
        match self {
            Self::FirstPerson => "minecraft:first_person",
            Self::Free => "minecraft:free",
            Self::ThirdPerson => "minecraft:third_person",
            Self::ThirdPersonFront => "minecraft:third_person_front",
        }
    }

    /// Parse from identifier
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "minecraft:first_person" => Some(Self::FirstPerson),
            "minecraft:free" => Some(Self::Free),
            "minecraft:third_person" => Some(Self::ThirdPerson),
            "minecraft:third_person_front" => Some(Self::ThirdPersonFront),
            _ => None,
        }
    }
}

impl Default for CameraPerspective {
    fn default() -> Self {
        Self::FirstPerson
    }
}

/// Camera shake types
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraShake.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraShake.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CameraShake {
    /// Positional shake (camera moves)
    #[default]
    Positional,
    /// Rotational shake (camera rotates)
    Rotational,
}

/// RGB color for camera effects
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraColor {
    /// Red component (0-255)
    pub r: u8,
    /// Green component (0-255)
    pub g: u8,
    /// Blue component (0-255)
    pub b: u8,
}

impl CameraColor {
    /// Create a new color
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Black color
    pub fn black() -> Self {
        Self::new(0, 0, 0)
    }

    /// White color
    pub fn white() -> Self {
        Self::new(255, 255, 255)
    }

    /// Red color
    pub fn red() -> Self {
        Self::new(255, 0, 0)
    }
}

impl Default for CameraColor {
    fn default() -> Self {
        Self::black()
    }
}

/// Camera fade effect
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraFade.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraFade.java
#[derive(Debug, Clone)]
pub struct CameraFade {
    /// Fade color
    pub color: CameraColor,
    /// Seconds to fade in (0-10)
    pub fade_in_seconds: f32,
    /// Seconds to hold the fade (0-10)
    pub fade_hold_seconds: f32,
    /// Seconds to fade out (0-10)
    pub fade_out_seconds: f32,
}

impl CameraFade {
    /// Minimum total duration (0.5 seconds)
    pub const MIN_DURATION: f32 = 0.5;
    /// Maximum total duration (30 seconds)
    pub const MAX_DURATION: f32 = 30.0;

    /// Create a new camera fade
    pub fn new(color: CameraColor, fade_in: f32, hold: f32, fade_out: f32) -> Self {
        Self {
            color,
            fade_in_seconds: fade_in.clamp(0.0, 10.0),
            fade_hold_seconds: hold.clamp(0.0, 10.0),
            fade_out_seconds: fade_out.clamp(0.0, 10.0),
        }
    }

    /// Get total duration
    pub fn total_duration(&self) -> f32 {
        self.fade_in_seconds + self.fade_hold_seconds + self.fade_out_seconds
    }

    /// Check if duration is valid
    pub fn is_valid(&self) -> bool {
        let total = self.total_duration();
        total >= Self::MIN_DURATION && total <= Self::MAX_DURATION
    }

    /// Builder for CameraFade
    pub fn builder() -> CameraFadeBuilder {
        CameraFadeBuilder::new()
    }
}

impl Default for CameraFade {
    fn default() -> Self {
        Self::new(CameraColor::black(), 0.5, 0.0, 0.5)
    }
}

/// Builder for CameraFade
#[derive(Debug, Clone, Default)]
pub struct CameraFadeBuilder {
    color: CameraColor,
    fade_in_seconds: f32,
    fade_hold_seconds: f32,
    fade_out_seconds: f32,
}

impl CameraFadeBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set color
    pub fn color(mut self, color: CameraColor) -> Self {
        self.color = color;
        self
    }

    /// Set fade in seconds
    pub fn fade_in_seconds(mut self, seconds: f32) -> Self {
        self.fade_in_seconds = seconds;
        self
    }

    /// Set fade hold seconds
    pub fn fade_hold_seconds(mut self, seconds: f32) -> Self {
        self.fade_hold_seconds = seconds;
        self
    }

    /// Set fade out seconds
    pub fn fade_out_seconds(mut self, seconds: f32) -> Self {
        self.fade_out_seconds = seconds;
        self
    }

    /// Build the CameraFade
    pub fn build(self) -> CameraFade {
        CameraFade::new(
            self.color,
            self.fade_in_seconds,
            self.fade_hold_seconds,
            self.fade_out_seconds,
        )
    }
}

/// Camera position instruction
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
#[derive(Debug, Clone)]
pub struct CameraPosition {
    /// Camera position (x, y, z)
    pub position: (f32, f32, f32),
    /// Camera ease type (None = instant)
    pub ease_type: Option<super::ease_type::CameraEaseType>,
    /// Optional camera fade
    pub camera_fade: Option<CameraFade>,
    /// Ease duration in seconds
    pub ease_seconds: f32,
    /// X rotation (pitch, -90 to 90)
    pub rotation_x: i32,
    /// Y rotation (yaw)
    pub rotation_y: i32,
    /// Position to face (overrides rotation)
    pub facing_position: Option<(f32, f32, f32)>,
    /// Whether to render player effects
    pub render_player_effects: bool,
    /// Whether to use player position for audio
    pub player_position_for_audio: bool,
}

impl CameraPosition {
    /// Create a new camera position
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self {
            position: (x, y, z),
            ease_type: None,
            camera_fade: None,
            ease_seconds: 0.0,
            rotation_x: 0,
            rotation_y: 0,
            facing_position: None,
            render_player_effects: false,
            player_position_for_audio: false,
        }
    }

    /// Builder for CameraPosition
    pub fn builder() -> CameraPositionBuilder {
        CameraPositionBuilder::new()
    }
}

/// Builder for CameraPosition
#[derive(Debug, Clone, Default)]
pub struct CameraPositionBuilder {
    position: (f32, f32, f32),
    ease_type: Option<super::ease_type::CameraEaseType>,
    camera_fade: Option<CameraFade>,
    ease_seconds: f32,
    rotation_x: i32,
    rotation_y: i32,
    facing_position: Option<(f32, f32, f32)>,
    render_player_effects: bool,
    player_position_for_audio: bool,
}

impl CameraPositionBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set position
    pub fn position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.position = (x, y, z);
        self
    }

    /// Set ease type
    pub fn ease_type(mut self, ease_type: super::ease_type::CameraEaseType) -> Self {
        self.ease_type = Some(ease_type);
        self
    }

    /// Set camera fade
    pub fn camera_fade(mut self, fade: CameraFade) -> Self {
        self.camera_fade = Some(fade);
        self
    }

    /// Set ease seconds
    pub fn ease_seconds(mut self, seconds: f32) -> Self {
        self.ease_seconds = seconds;
        self
    }

    /// Set X rotation (clamped to -90..90)
    pub fn rotation_x(mut self, rotation: i32) -> Self {
        self.rotation_x = rotation.clamp(-90, 90);
        self
    }

    /// Set Y rotation
    pub fn rotation_y(mut self, rotation: i32) -> Self {
        self.rotation_y = rotation;
        self
    }

    /// Set facing position
    pub fn facing_position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.facing_position = Some((x, y, z));
        self
    }

    /// Set render player effects
    pub fn render_player_effects(mut self, render: bool) -> Self {
        self.render_player_effects = render;
        self
    }

    /// Set player position for audio
    pub fn player_position_for_audio(mut self, use_player: bool) -> Self {
        self.player_position_for_audio = use_player;
        self
    }

    /// Build the CameraPosition
    pub fn build(self) -> CameraPosition {
        CameraPosition {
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

/// GUI elements that can be hidden
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuiElement {
    Hotbar,
    Crosshair,
    Health,
    Hunger,
    Armor,
    Experience,
    StatusEffects,
    ItemText,
    Chat,
    AirBubbles,
    HorseJumpBar,
    HorseHealth,
    PaperDoll,
    Scoreboard,
}

/// Camera data trait for managing client camera
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraData.java
pub trait CameraDataTrait {
    /// Send a camera fade instruction
    fn send_camera_fade(&mut self, fade: CameraFade);

    /// Send a camera position instruction
    fn send_camera_position(&mut self, position: CameraPosition);

    /// Clear all camera instructions
    fn clear_camera_instructions(&mut self);

    /// Force a camera perspective
    fn force_camera_perspective(&mut self, perspective: CameraPerspective);

    /// Get the forced camera perspective
    fn forced_camera_perspective(&self) -> Option<CameraPerspective>;

    /// Shake the camera
    fn shake_camera(&mut self, intensity: f32, duration: f32, shake_type: CameraShake);

    /// Stop camera shake
    fn stop_camera_shake(&mut self);

    /// Send fog effects
    fn send_fog(&mut self, fog_namespaces: &[&str]);

    /// Remove fog effects
    fn remove_fog(&mut self, fog_namespaces: &[&str]);

    /// Get current fog effects
    fn fog_effects(&self) -> HashSet<String>;

    /// Lock/unlock camera
    fn lock_camera(&mut self, lock: bool, owner: uuid::Uuid) -> bool;

    /// Check if camera is locked
    fn is_camera_locked(&self) -> bool;

    /// Hide GUI elements
    fn hide_element(&mut self, elements: &[GuiElement]);

    /// Reset GUI elements
    fn reset_element(&mut self, elements: Option<&[GuiElement]>);

    /// Check if element is hidden
    fn is_hud_element_hidden(&self, element: GuiElement) -> bool;

    /// Get hidden elements
    fn hidden_elements(&self) -> HashSet<GuiElement>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_perspective() {
        assert_eq!(CameraPerspective::FirstPerson.id(), "minecraft:first_person");
        assert_eq!(CameraPerspective::from_id("minecraft:free"), Some(CameraPerspective::Free));
    }

    #[test]
    fn test_camera_fade() {
        let fade = CameraFade::builder()
            .color(CameraColor::black())
            .fade_in_seconds(1.0)
            .fade_hold_seconds(2.0)
            .fade_out_seconds(1.0)
            .build();
        
        assert_eq!(fade.total_duration(), 4.0);
        assert!(fade.is_valid());
    }

    #[test]
    fn test_camera_position() {
        let pos = CameraPosition::builder()
            .position(10.0, 64.0, -20.0)
            .rotation_x(45)
            .rotation_y(90)
            .build();
        
        assert_eq!(pos.position, (10.0, 64.0, -20.0));
        assert_eq!(pos.rotation_x, 45);
    }

    #[test]
    fn test_rotation_clamping() {
        let pos = CameraPosition::builder()
            .rotation_x(180) // Should clamp to 90
            .build();
        
        assert_eq!(pos.rotation_x, 90);
    }

    #[test]
    fn test_camera_color() {
        let color = CameraColor::new(128, 64, 32);
        assert_eq!(color.r, 128);
        assert_eq!(color.g, 64);
        assert_eq!(color.b, 32);
    }
}
