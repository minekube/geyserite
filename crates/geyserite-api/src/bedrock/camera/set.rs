//! A camera to switch to: a preset plus everything that changes with it
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraSet.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/FollowCameraSet.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/FreeCameraSet.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/PerspectiveCameraSet.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraSet.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraSet.java

use std::fmt;
use std::sync::Arc;

use super::preset::{BoomPreset, CameraPreset, FollowPreset, FreePreset, OrbitPreset, PerspectivePreset};
use super::{check_fov, finite2, finite3, not_negative, rotation, CameraEaseType, CameraError, CameraFade};
use crate::{GeyserEntity, Vector2f, Vector3f};

/// The same entity of the same connection
impl PartialEq for dyn GeyserEntity {
    fn eq(&self, other: &Self) -> bool {
        self.geyser_id() == other.geyser_id() && self.uuid() == other.uuid()
    }
}

impl fmt::Debug for dyn GeyserEntity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeyserEntity").field("java_id", &self.java_id()).field("geyser_id", &self.geyser_id()).finish()
    }
}

/// A camera of any kind. It is made from one of the three kinds of sets, or from a preset alone.
///
/// It describes the camera completely, so an entity that it doesn't name is dropped. Only the field
/// of view stays as it was if it isn't set. A set with an entity only works for the connection of
/// that entity.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraSet {
    preset: CameraPreset,
    position: Option<Vector3f>,
    rotation: Option<Vector2f>,
    facing: Option<Vector3f>,
    look_at: Option<Arc<dyn GeyserEntity>>,
    look_at_offset: Option<Vector3f>,
    view_offset: Option<Vector2f>,
    entity_offset: Option<Vector3f>,
    attached_to: Option<Arc<dyn GeyserEntity>>,
    ease: Option<(CameraEaseType, f32)>,
    fade: Option<CameraFade>,
    fov: Option<f32>,
    fov_ease: Option<(CameraEaseType, f32)>,
}

impl CameraSet {
    pub fn new(preset: impl Into<CameraPreset>) -> Self {
        Self {
            preset: preset.into(),
            position: None,
            rotation: None,
            facing: None,
            look_at: None,
            look_at_offset: None,
            view_offset: None,
            entity_offset: None,
            attached_to: None,
            ease: None,
            fade: None,
            fov: None,
            fov_ease: None,
        }
    }

    pub fn preset(&self) -> &CameraPreset {
        &self.preset
    }

    pub fn position(&self) -> Option<Vector3f> {
        self.position
    }

    /// Pitch and yaw as on Java
    pub fn rotation(&self) -> Option<Vector2f> {
        self.rotation
    }

    pub fn facing(&self) -> Option<Vector3f> {
        self.facing
    }

    pub fn look_at(&self) -> Option<&Arc<dyn GeyserEntity>> {
        self.look_at.as_ref()
    }

    pub fn look_at_offset(&self) -> Option<Vector3f> {
        self.look_at_offset
    }

    pub fn view_offset(&self) -> Option<Vector2f> {
        self.view_offset
    }

    pub fn entity_offset(&self) -> Option<Vector3f> {
        self.entity_offset
    }

    pub fn attached_to(&self) -> Option<&Arc<dyn GeyserEntity>> {
        self.attached_to.as_ref()
    }

    /// How the camera gets there, and in how many seconds
    pub fn ease(&self) -> Option<(CameraEaseType, f32)> {
        self.ease
    }

    pub fn fade(&self) -> Option<&CameraFade> {
        self.fade.as_ref()
    }

    pub fn fov(&self) -> Option<f32> {
        self.fov
    }

    pub fn fov_ease(&self) -> Option<(CameraEaseType, f32)> {
        self.fov_ease
    }

    /// The set without its entity and its fade, which happens once. Two sets that are equal then
    /// only differ in the entity.
    #[doc(hidden)]
    pub fn without_bindings(&self) -> Self {
        Self { look_at: None, look_at_offset: None, attached_to: None, fade: None, ..self.clone() }
    }

    /// A free camera with another entity to look at. The way into the set is left out, as the
    /// camera is already there.
    #[doc(hidden)]
    pub fn looking_at(
        &self,
        entity: Option<Arc<dyn GeyserEntity>>,
        offset: Option<Vector3f>,
    ) -> Result<Self, CameraError> {
        let look_at_offset = offset.map(|offset| finite3(offset, "look at offset")).transpose()?;
        match self.preset {
            CameraPreset::Free(_) => {
                Ok(Self { look_at: entity, look_at_offset, ease: None, fov_ease: None, ..self.without_bindings() })
            }
            _ => Err(CameraError::NotFree),
        }
    }

    /// The same for an orbit or boom camera with another entity to follow
    #[doc(hidden)]
    pub fn following(&self, entity: Option<Arc<dyn GeyserEntity>>) -> Result<Self, CameraError> {
        match self.preset {
            CameraPreset::Orbit(_) | CameraPreset::Boom(_) => {
                Ok(Self { attached_to: entity, ease: None, fov_ease: None, ..self.without_bindings() })
            }
            _ => Err(CameraError::NotFollowing),
        }
    }
}

/// What every kind of set has
macro_rules! camera_set {
    ($(#[$doc:meta])* $name:ident($preset:ty)) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name(CameraSet);

        impl $name {
            pub fn new(preset: impl Into<$preset>) -> Self {
                Self(CameraSet::new(preset.into()))
            }

            /// Lets the camera move there for some seconds. The client ignores it for a first
            /// person preset (1.26.70).
            pub fn with_ease(mut self, ease_type: CameraEaseType, seconds: f32) -> Result<Self, CameraError> {
                self.0.ease = Some((ease_type, not_negative(seconds, "ease seconds")?));
                Ok(self)
            }

            /// Fades the screen together with the switch
            pub fn with_fade(mut self, fade: CameraFade) -> Self {
                self.0.fade = Some(fade);
                self
            }

            /// The field of view from 30 to 110
            pub fn with_fov(mut self, fov: f32) -> Result<Self, CameraError> {
                check_fov(fov, None)?;
                self.0.fov = Some(fov);
                self.0.fov_ease = None;
                Ok(self)
            }

            /// The field of view from 30 to 110, and how it gets there
            pub fn with_eased_fov(
                mut self,
                fov: f32,
                ease_type: CameraEaseType,
                seconds: f32,
            ) -> Result<Self, CameraError> {
                check_fov(fov, Some((ease_type, seconds)))?;
                self.0.fov = Some(fov);
                self.0.fov_ease = Some((ease_type, seconds));
                Ok(self)
            }
        }

        impl From<$name> for CameraSet {
            fn from(set: $name) -> Self {
                set.0
            }
        }
    };
}

camera_set! {
    /// A camera at a position of its own. What isn't set comes from the preset, and what that
    /// doesn't have either stays as it was.
    FreeCameraSet(FreePreset)
}

impl FreeCameraSet {
    pub fn with_position(mut self, position: Vector3f) -> Result<Self, CameraError> {
        self.0.position = Some(finite3(position, "position")?);
        Ok(self)
    }

    /// As on Java, with a pitch between -90 and 90. This replaces a position to face.
    pub fn with_rotation(mut self, pitch: f32, yaw: f32) -> Result<Self, CameraError> {
        self.0.rotation = Some(rotation(pitch, yaw, "rotation")?);
        self.0.facing = None;
        Ok(self)
    }

    /// Turns the camera to a position. This replaces the rotation.
    pub fn with_facing(mut self, position: Vector3f) -> Result<Self, CameraError> {
        self.0.facing = Some(finite3(position, "facing")?);
        self.0.rotation = None;
        Ok(self)
    }

    /// Keeps looking at the center of an entity. When it is removed, the camera stays as it is.
    pub fn with_look_at(mut self, entity: Arc<dyn GeyserEntity>) -> Self {
        self.0.look_at = Some(entity);
        self.0.look_at_offset = None;
        self
    }

    /// Keeps looking at a point next to the center of an entity
    pub fn with_look_at_offset(
        mut self,
        entity: Arc<dyn GeyserEntity>,
        offset: Vector3f,
    ) -> Result<Self, CameraError> {
        self.0.look_at_offset = Some(finite3(offset, "look at offset")?);
        self.0.look_at = Some(entity);
        Ok(self)
    }
}

camera_set! {
    /// A camera that follows the player or another entity. Offsets that aren't set come from the
    /// preset.
    FollowCameraSet(FollowPreset)
}

impl FollowCameraSet {
    /// Moves the camera sideways and up from its normal spot
    pub fn with_view_offset(mut self, offset: Vector2f) -> Result<Self, CameraError> {
        self.0.view_offset = Some(finite2(offset, "view offset")?);
        Ok(self)
    }

    /// The point the camera pivots around, see [`OrbitPreset::with_entity_offset`]
    pub fn with_entity_offset(mut self, offset: Vector3f) -> Result<Self, CameraError> {
        self.0.entity_offset = Some(finite3(offset, "entity offset")?);
        Ok(self)
    }

    /// Follows an entity instead of the player, until it is removed
    pub fn with_attached_to(mut self, entity: Arc<dyn GeyserEntity>) -> Self {
        self.0.attached_to = Some(entity);
        self
    }
}

camera_set! {
    /// The player's own view
    PerspectiveCameraSet(PerspectivePreset)
}

impl From<CameraPreset> for CameraSet {
    fn from(preset: CameraPreset) -> Self {
        Self::new(preset)
    }
}

impl From<PerspectivePreset> for CameraSet {
    fn from(preset: PerspectivePreset) -> Self {
        Self::new(preset)
    }
}

impl From<FreePreset> for CameraSet {
    fn from(preset: FreePreset) -> Self {
        Self::new(preset)
    }
}

impl From<OrbitPreset> for CameraSet {
    fn from(preset: OrbitPreset) -> Self {
        Self::new(preset)
    }
}

impl From<BoomPreset> for CameraSet {
    fn from(preset: BoomPreset) -> Self {
        Self::new(preset)
    }
}
