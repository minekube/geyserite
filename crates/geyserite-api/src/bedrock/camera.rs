//! What a player sees: the camera, the fog and the parts of the HUD
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraData.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraEaseType.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraFade.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPosition.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraShake.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/GuiElement.java
//! Ported from: org/geysermc/geyser/impl/camera/CameraValidation.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraFade.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraPosition.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera

use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use thiserror::Error;
use uuid::Uuid;

use crate::{GeyserEntity, Identifier, Vector2f, Vector3f};

pub mod animation;
pub mod preset;
pub mod set;

pub use animation::*;
pub use preset::*;
pub use set::*;

#[derive(Debug, Clone, PartialEq, Error)]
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
    #[error("{0} must be finite")]
    NotFinite(&'static str),
    #[error("{name} must be between {min} and {max}, got {value}")]
    OutOfRange { name: &'static str, min: f32, max: f32, value: f32 },
    #[error("{0} must be zero or positive, got {1}")]
    Negative(&'static str, f32),
    #[error("The lowest angle is above the highest")]
    LimitOrder,
    #[error("The camera preset {0} uses the minecraft namespace, which is kept for built-in presets")]
    ReservedNamespace(Identifier),
    #[error("An animation has to take more than zero seconds, got {0}")]
    Duration(f32),
    #[error("The key frame at {time} seconds comes after the one at {previous}")]
    KeyFrameOrder { time: f32, previous: f32 },
    #[error("The path of the animation needs at least {needed} points, got {points}")]
    TooFewPoints { needed: usize, points: usize },
    #[error("An animation needs at least one rotation key frame")]
    NoRotation,
    #[error("Unknown camera preset {0}. Presets are registered in the SessionDefineCameraPresetsEvent and can be used once it has finished")]
    UnknownPreset(Identifier),
    #[error("A different camera preset is registered as {0} for this connection")]
    DifferentPreset(Identifier),
    #[error("Unknown camera animation {0}. Animations are registered in the SessionDefineCameraPresetsEvent and can be played once it has finished")]
    UnknownAnimation(Identifier),
    #[error("The entity belongs to another connection")]
    OtherConnection,
    #[error("The entity is not spawned for this connection")]
    NotSpawned,
    #[error("Item frames are blocks on Bedrock, the camera cannot follow or look at one")]
    ItemFrame,
    #[error("Only a free camera set with set_camera can look at an entity")]
    NotFree,
    #[error("Only a follow camera set with set_camera can follow an entity")]
    NotFollowing,
}

/// No check lets a value through that isn't finite. Those freeze or crash the client (1.26.70).
fn finite(value: f32, name: &'static str) -> Result<f32, CameraError> {
    value.is_finite().then_some(value).ok_or(CameraError::NotFinite(name))
}

fn finite2(vector: Vector2f, name: &'static str) -> Result<Vector2f, CameraError> {
    Ok(Vector2f::new(finite(vector.x, name)?, finite(vector.y, name)?))
}

fn finite3(vector: Vector3f, name: &'static str) -> Result<Vector3f, CameraError> {
    Ok(Vector3f::new(finite(vector.x, name)?, finite(vector.y, name)?, finite(vector.z, name)?))
}

fn in_range(value: f32, min: f32, max: f32, name: &'static str) -> Result<f32, CameraError> {
    // Not a number is in no range
    (min..=max).contains(&value).then_some(value).ok_or(CameraError::OutOfRange { name, min, max, value })
}

fn not_negative(value: f32, name: &'static str) -> Result<f32, CameraError> {
    (value.is_finite() && value >= 0.0).then_some(value).ok_or(CameraError::Negative(name, value))
}

/// The client clamps the pitch to this range (1.26.70)
fn rotation(pitch: f32, yaw: f32, name: &'static str) -> Result<Vector2f, CameraError> {
    Ok(Vector2f::new(in_range(pitch, -90.0, 90.0, name)?, finite(yaw, name)?))
}

/// Checks a field of view and how it gets there. The client clamps it to this range (1.26.70).
#[doc(hidden)]
pub fn check_fov(fov: f32, ease: Option<(CameraEaseType, f32)>) -> Result<(), CameraError> {
    in_range(fov, 30.0, 110.0, "fov")?;
    if let Some((_, seconds)) = ease {
        not_negative(seconds, "fov ease seconds")?;
    }
    Ok(())
}

/// Whether the animation was played to its end. It is `false` if another one was still playing or
/// the player left.
pub type AnimationFinished = Pin<Box<dyn Future<Output = bool> + Send>>;

/// Controls the camera of a player. It can be used from the
/// [`SessionJoinEvent`](crate::SessionJoinEvent) on.
///
/// While the player spectates an entity, Geyser shows its view. A camera that is switched to
/// replaces it, and [`Self::clear_camera_instructions`] brings it back. An animation pauses it.
///
/// In another dimension a free camera is cleared, since its position belongs to the old world. A
/// respawn keeps the camera, and a switch to another server clears it.
pub trait CameraData {
    /// Fades the screen to a color and back. A fade that is still going on gets longer. Nothing
    /// ends it early (1.26.70).
    fn send_camera_fade(&self, fade: &CameraFade);

    /// Moves the camera. [`Self::set_camera`] with [`FreePreset::free`] replaces this.
    fn send_camera_position(&self, position: &CameraPosition) -> Result<(), CameraError>;

    /// Gives the player their normal camera, field of view and control scheme back. Shakes, input
    /// locks and fog stay, and fades and animations run to their end.
    fn clear_camera_instructions(&self);

    /// Keeps the player from changing their perspective. The free camera can't be forced.
    /// [`Self::set_camera`] with a [`PerspectivePreset`] replaces this.
    fn force_camera_perspective(&self, perspective: CameraPerspective) -> Result<(), CameraError>;

    /// [`Self::current_preset`] replaces this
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

    /// Switches to a camera, or to a preset as it is defined. Everything in the set is sent
    /// together. Its preset has to be built-in or registered, and its entity spawned.
    fn set_camera(&self, camera: CameraSet) -> Result<(), CameraError>;

    /// Makes the current free camera look at the center of an entity, or at none
    fn look_at(&self, entity: Option<Arc<dyn GeyserEntity>>) -> Result<(), CameraError>;

    /// Makes the current free camera look at a point next to the center of an entity
    fn look_at_offset(&self, entity: Arc<dyn GeyserEntity>, offset: Vector3f) -> Result<(), CameraError>;

    /// Makes the current orbit or boom camera follow an entity, or the player again
    fn attach_to(&self, entity: Option<Arc<dyn GeyserEntity>>) -> Result<(), CameraError>;

    /// Sets the field of view from 30 to 110, or gives the player their own back. It stays when the
    /// camera is switched.
    fn set_fov(&self, fov: Option<f32>) -> Result<(), CameraError>;

    /// Changes the field of view within some seconds
    fn ease_fov(&self, fov: f32, ease_type: CameraEaseType, seconds: f32) -> Result<(), CameraError>;

    /// Sets how movement input is read, or goes back to what the preset uses. It stays when the
    /// camera is switched.
    fn set_control_scheme(&self, scheme: Option<CameraControlScheme>);

    /// Plays an animation. It isn't played while another one is still playing, as the client would
    /// mix them.
    ///
    /// The camera stops looking at an entity. It stays at the end of the path the progress finishes
    /// nearer to, with the last rotation.
    fn play_animation(&self, animation: &CameraAnimation) -> Result<AnimationFinished, CameraError>;

    /// Plays an animation from the
    /// [`SessionDefineCameraPresetsEvent`](crate::SessionDefineCameraPresetsEvent)
    fn play_registered_animation(&self, animation: &Identifier) -> Result<AnimationFinished, CameraError>;

    /// Whether an animation may still play on the client
    fn is_animation_playing(&self) -> bool;

    /// Whether a fade may still show on the client
    fn is_fading(&self) -> bool;

    /// The preset last switched to. It comes back after the player spectated an entity.
    fn current_preset(&self) -> Option<CameraPreset>;

    /// The camera last switched to, as it was asked for. `None` if the camera was changed in
    /// another way since, such as with an animation.
    fn current_set(&self) -> Option<CameraSet>;

    /// The entity the camera follows instead of the player
    fn attached_entity(&self) -> Option<Arc<dyn GeyserEntity>>;

    /// The entity the camera looks at
    fn looking_at(&self) -> Option<Arc<dyn GeyserEntity>>;

    /// `None` if the player's own field of view is used
    fn fov(&self) -> Option<f32>;

    /// `None` if the one of the preset is used
    fn control_scheme(&self) -> Option<CameraControlScheme>;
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CameraEaseType {
    #[default]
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
