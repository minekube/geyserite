//! What a player sees: the camera, the fog and the parts of the HUD
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraData.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraEaseType.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraFade.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraShake.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/GuiElement.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera

use std::collections::HashSet;

use thiserror::Error;
use uuid::Uuid;

use crate::Vector3f;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CameraError {
    #[error("Fade {0} seconds must be between 0 and 10 seconds")]
    FadeSeconds(&'static str),
    #[error("Total fade time (in, hold, out) must be at least 0.5 seconds")]
    FadeTooShort,
    #[error("Camera ease duration cannot be negative!")]
    NegativeEase,
    #[error("Camera ease type is needed if ease duration is greater than 0")]
    MissingEaseType,
    #[error("x-axis rotation needs to be between -90 and 90 degrees.")]
    RotationX,
    #[error("Cannot force a stationary camera (CameraPerspective::Free) on the player! Send a CameraPosition with an exact position instead")]
    StationaryCamera,
}

/// Controls the camera of a player
pub trait CameraData {
    /// Fades the screen to a color and back. A fade that is still going on gets longer.
    fn send_camera_fade(&self, fade: &CameraFade);

    /// Moves the camera. This replaces a movement that is still going on.
    fn send_camera_position(&self, position: &CameraPosition);

    /// Stops all fades, movements and forced perspectives, but no shakes, input locks or fog
    fn clear_camera_instructions(&self);

    /// Keeps the player from changing their perspective. The free camera can't be forced.
    fn force_camera_perspective(&self, perspective: CameraPerspective) -> Result<(), CameraError>;

    fn forced_camera_perspective(&self) -> Option<CameraPerspective>;

    /// Shakes the camera for some seconds. All shakes together have an intensity of at most 4.
    fn shake_camera(&self, intensity: f32, duration: f32, shake: CameraShake);

    fn stop_camera_shake(&self);

    /// Adds fog. Its ids are listed at <https://wiki.bedrock.dev/documentation/fog-ids.html>
    fn send_fog(&self, ids: &[&str]);

    /// Removes fog, or all of it without any id
    fn remove_fog(&self, ids: &[&str]);

    fn fog_effects(&self) -> HashSet<String>;

    /// Locks the camera until every owner of a lock released it. Returns whether it is locked.
    fn lock_camera(&self, lock: bool, owner: Uuid) -> bool;

    fn is_camera_locked(&self) -> bool;

    fn hide_elements(&self, elements: &[GuiElement]);

    /// Lets the client decide again whether to show the elements, or all of them without any
    fn reset_elements(&self, elements: &[GuiElement]);

    fn is_hud_element_hidden(&self, element: GuiElement) -> bool;

    fn hidden_elements(&self) -> HashSet<GuiElement>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraPerspective {
    FirstPerson,
    Free,
    ThirdPerson,
    ThirdPersonFront,
}

impl CameraPerspective {
    pub fn id(self) -> &'static str {
        match self {
            Self::FirstPerson => "minecraft:first_person",
            Self::Free => "minecraft:free",
            Self::ThirdPerson => "minecraft:third_person",
            Self::ThirdPersonFront => "minecraft:third_person_front",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraShake {
    Positional,
    Rotational,
}

/// How a movement of the camera speeds up and slows down, see <https://easings.net>
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraEaseType {
    Linear,
    Spring,
    EaseInSine,
    EaseOutSine,
    EaseInOutSine,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInQuart,
    EaseOutQuart,
    EaseInOutQuart,
    EaseInQuint,
    EaseOutQuint,
    EaseInOutQuint,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInCirc,
    EaseOutCirc,
    EaseInOutCirc,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInElastic,
    EaseOutElastic,
    EaseInOutElastic,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
}

/// Fades the screen to a color and back
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraFade {
    color: [u8; 3],
    fade_in_seconds: f32,
    fade_hold_seconds: f32,
    fade_out_seconds: f32,
}

impl CameraFade {
    /// Every part takes at most 10 seconds, and all together at least half a second.
    pub fn new(color: [u8; 3], fade_in: f32, hold: f32, fade_out: f32) -> Result<Self, CameraError> {
        for (name, seconds) in [("in", fade_in), ("hold", hold), ("out", fade_out)] {
            if !(0.0..=10.0).contains(&seconds) {
                return Err(CameraError::FadeSeconds(name));
            }
        }
        if fade_in + hold + fade_out < 0.5 {
            return Err(CameraError::FadeTooShort);
        }
        Ok(Self { color, fade_in_seconds: fade_in, fade_hold_seconds: hold, fade_out_seconds: fade_out })
    }

    /// Red, green and blue
    pub fn color(&self) -> [u8; 3] {
        self.color
    }

    pub fn fade_in_seconds(&self) -> f32 {
        self.fade_in_seconds
    }

    pub fn fade_hold_seconds(&self) -> f32 {
        self.fade_hold_seconds
    }

    pub fn fade_out_seconds(&self) -> f32 {
        self.fade_out_seconds
    }
}

/// Where the camera moves to
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraPosition {
    position: Vector3f,
    rotation: (i32, i32),
    ease: Option<(CameraEaseType, f32)>,
    facing_position: Option<Vector3f>,
    camera_fade: Option<CameraFade>,
    render_player_effects: bool,
    player_position_for_audio: bool,
}

impl CameraPosition {
    pub fn new(position: Vector3f) -> Self {
        Self { position, ..Self::default() }
    }

    /// Up and down between -90 and 90 degrees, and around
    pub fn with_rotation(mut self, x: i32, y: i32) -> Result<Self, CameraError> {
        if !(-90..=90).contains(&x) {
            return Err(CameraError::RotationX);
        }
        self.rotation = (x, y);
        Ok(self)
    }

    /// Lets the camera move for some seconds, instead of being there at once
    pub fn with_ease(mut self, ease_type: Option<CameraEaseType>, seconds: f32) -> Result<Self, CameraError> {
        if seconds < 0.0 {
            return Err(CameraError::NegativeEase);
        }
        if seconds > 0.0 && ease_type.is_none() {
            return Err(CameraError::MissingEaseType);
        }
        self.ease = ease_type.map(|ease_type| (ease_type, seconds));
        Ok(self)
    }

    /// Looks at a position, no matter which rotation is set
    pub fn with_facing_position(mut self, position: Vector3f) -> Self {
        self.facing_position = Some(position);
        self
    }

    pub fn with_camera_fade(mut self, fade: CameraFade) -> Self {
        self.camera_fade = Some(fade);
        self
    }

    /// Shows effects of the player such as night vision
    pub fn with_player_effects(mut self) -> Self {
        self.render_player_effects = true;
        self
    }

    /// The player hears what is around them instead of what is around the camera
    pub fn with_player_position_for_audio(mut self) -> Self {
        self.player_position_for_audio = true;
        self
    }

    pub fn position(&self) -> Vector3f {
        self.position
    }

    pub fn rotation_x(&self) -> i32 {
        self.rotation.0
    }

    pub fn rotation_y(&self) -> i32 {
        self.rotation.1
    }

    pub fn ease_type(&self) -> Option<CameraEaseType> {
        self.ease.map(|(ease_type, _)| ease_type)
    }

    pub fn ease_seconds(&self) -> f32 {
        self.ease.map_or(0.0, |(_, seconds)| seconds)
    }

    pub fn facing_position(&self) -> Option<Vector3f> {
        self.facing_position
    }

    pub fn camera_fade(&self) -> Option<CameraFade> {
        self.camera_fade
    }

    pub fn render_player_effects(&self) -> bool {
        self.render_player_effects
    }

    pub fn player_position_for_audio(&self) -> bool {
        self.player_position_for_audio
    }
}

/// Represents GUI elements on the player's HUD display.
///
/// These can be hidden using camera data functions and reset to their default visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GuiElement {
    id: i32,
}

impl GuiElement {
    /// Paper doll (player character model)
    pub const PAPER_DOLL: Self = Self { id: 0 };

    /// Armor display
    pub const ARMOR: Self = Self { id: 1 };

    /// Tool tips display
    pub const TOOL_TIPS: Self = Self { id: 2 };

    /// Touch controls
    pub const TOUCH_CONTROLS: Self = Self { id: 3 };

    /// Crosshair
    pub const CROSSHAIR: Self = Self { id: 4 };

    /// Hotbar
    pub const HOTBAR: Self = Self { id: 5 };

    /// Health bar
    pub const HEALTH: Self = Self { id: 6 };

    /// Progress bar (e.g., experience bar)
    pub const PROGRESS_BAR: Self = Self { id: 7 };

    /// Food bar (hunger)
    pub const FOOD_BAR: Self = Self { id: 8 };

    /// Air bubbles bar (underwater)
    pub const AIR_BUBBLES_BAR: Self = Self { id: 9 };

    /// Vehicle health bar
    pub const VEHICLE_HEALTH: Self = Self { id: 10 };

    /// Status effects bar
    pub const EFFECTS_BAR: Self = Self { id: 11 };

    /// Item text popup (item name display)
    pub const ITEM_TEXT_POPUP: Self = Self { id: 12 };

    /// Get the internal ID of this GUI element.
    ///
    /// **Internal use only** - don't depend on these values being consistent.
    pub fn id(&self) -> i32 {
        self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gui_element_ids() {
        assert_eq!(GuiElement::PAPER_DOLL.id(), 0);
        assert_eq!(GuiElement::ARMOR.id(), 1);
        assert_eq!(GuiElement::TOOL_TIPS.id(), 2);
        assert_eq!(GuiElement::TOUCH_CONTROLS.id(), 3);
        assert_eq!(GuiElement::CROSSHAIR.id(), 4);
        assert_eq!(GuiElement::HOTBAR.id(), 5);
        assert_eq!(GuiElement::HEALTH.id(), 6);
        assert_eq!(GuiElement::PROGRESS_BAR.id(), 7);
        assert_eq!(GuiElement::FOOD_BAR.id(), 8);
        assert_eq!(GuiElement::AIR_BUBBLES_BAR.id(), 9);
        assert_eq!(GuiElement::VEHICLE_HEALTH.id(), 10);
        assert_eq!(GuiElement::EFFECTS_BAR.id(), 11);
        assert_eq!(GuiElement::ITEM_TEXT_POPUP.id(), 12);
    }

    #[test]
    fn test_gui_element_equality() {
        assert_eq!(GuiElement::CROSSHAIR, GuiElement::CROSSHAIR);
        assert_ne!(GuiElement::CROSSHAIR, GuiElement::HOTBAR);
    }
}
