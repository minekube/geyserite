//! The cameras an extension can define: what each kind of camera can do is its own type
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraAudioListener.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraControlScheme.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/BoomPreset.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/CameraPreset.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/CameraPresets.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/FollowPreset.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/FreePreset.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/OrbitPreset.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/PerspectivePreset.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraPreset.java
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraPresetBuilder.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/preset

use std::sync::Arc;

use super::{finite2, finite3, in_range, not_negative, rotation, CameraError};
use crate::{Identifier, Vector2f, Vector3f};

/// Where sounds are heard from while a camera is active
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraAudioListener {
    Camera,
    Player,
}

/// How movement input is read while a camera is active. The client may get more of them later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CameraControlScheme {
    /// Forward moves where the player faces, left and right strafe, and the mouse turns the player
    #[default]
    LockedPlayerRelativeStrafe,
    /// Forward moves where the camera faces, and the player turns towards the direction of movement
    CameraRelative,
    /// Forward moves where the camera faces, left and right strafe without turning, and the player
    /// looks towards the mouse or touch point
    CameraRelativeStrafe,
    /// Forward moves where the player faces, and left and right turn the player
    PlayerRelative,
    /// Forward moves where the player faces, left and right strafe without turning, and the player
    /// looks towards the mouse or touch point
    PlayerRelativeStrafe,
}

/// The values of a preset. The ones that are not set come from its parent.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CameraPresetData {
    pub identifier: Identifier,
    pub audio_listener: Option<CameraAudioListener>,
    /// Whether effects such as night vision are shown
    pub player_effects: Option<bool>,
    pub control_scheme: Option<CameraControlScheme>,
    /// Free presets only, like all until [`Self::continue_looking_at`]
    pub position: Option<Vector3f>,
    /// Pitch and yaw as on Java
    pub rotation: Option<Vector2f>,
    pub look_at_rotation_speed: Option<f32>,
    pub snap_to_look_at_target: Option<bool>,
    pub horizontal_look_at_limit: Option<Vector2f>,
    pub vertical_look_at_limit: Option<Vector2f>,
    pub continue_looking_at: Option<bool>,
    /// Orbit and boom presets only, like [`Self::entity_offset`]
    pub view_offset: Option<Vector2f>,
    pub entity_offset: Option<Vector3f>,
    /// Orbit presets only, like [`Self::starting_rotation`]
    pub radius: Option<f32>,
    /// Never comes from the parent
    pub starting_rotation: Option<Vector2f>,
}

impl CameraPresetData {
    fn empty(identifier: Identifier) -> Self {
        Self {
            identifier,
            audio_listener: None,
            player_effects: None,
            control_scheme: None,
            position: None,
            rotation: None,
            look_at_rotation_speed: None,
            snap_to_look_at_target: None,
            horizontal_look_at_limit: None,
            vertical_look_at_limit: None,
            continue_looking_at: None,
            view_offset: None,
            entity_offset: None,
            radius: None,
            starting_rotation: None,
        }
    }

    fn built_in(path: &str) -> Self {
        Self::empty(Identifier::minecraft(path).expect("a valid path"))
    }

    fn custom(identifier: Identifier) -> Result<Self, CameraError> {
        if identifier.is_vanilla() {
            return Err(CameraError::ReservedNamespace(identifier));
        }
        Ok(Self::empty(identifier))
    }
}

macro_rules! preset {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            data: CameraPresetData,
            parent: Option<Arc<$name>>,
        }

        impl $name {
            fn built_in(path: &str) -> Self {
                Self { data: CameraPresetData::built_in(path), parent: None }
            }

            pub fn identifier(&self) -> &Identifier {
                &self.data.identifier
            }

            pub fn data(&self) -> &CameraPresetData {
                &self.data
            }

            /// `None` for a built-in preset
            pub fn parent(&self) -> Option<&Self> {
                self.parent.as_deref()
            }

            /// Where sounds are heard from
            pub fn with_audio_listener(mut self, listener: CameraAudioListener) -> Self {
                self.data.audio_listener = Some(listener);
                self
            }

            /// Whether effects of the player such as night vision or blindness are shown
            pub fn with_player_effects(mut self, shown: bool) -> Self {
                self.data.player_effects = Some(shown);
                self
            }

            /// Used while the preset is active, unless one was set for the whole camera
            pub fn with_control_scheme(mut self, scheme: CameraControlScheme) -> Self {
                self.data.control_scheme = Some(scheme);
                self
            }
        }
    };
}

/// Offsets, which both kinds of follow preset have
macro_rules! follow_preset {
    ($name:ident) => {
        impl $name {
            /// Moves the camera sideways and up from its normal spot
            pub fn with_view_offset(mut self, offset: Vector2f) -> Result<Self, CameraError> {
                self.data.view_offset = Some(finite2(offset, "view offset")?);
                Ok(self)
            }

            /// The point the camera pivots around, from the center of the player or attached
            /// entity. Y is up. On an orbit camera x is to the right of that entity and z the way
            /// it faces, on a boom camera both go by the camera (1.26.70).
            pub fn with_entity_offset(mut self, offset: Vector3f) -> Result<Self, CameraError> {
                self.data.entity_offset = Some(finite3(offset, "entity offset")?);
                Ok(self)
            }
        }
    };
}

preset! {
    /// The player's own first or third person view
    PerspectivePreset
}

impl PerspectivePreset {
    pub fn new(identifier: Identifier, parent: PerspectivePreset) -> Result<Self, CameraError> {
        Ok(Self { data: CameraPresetData::custom(identifier)?, parent: Some(Arc::new(parent)) })
    }

    pub fn first_person() -> Self {
        Self::built_in("first_person")
    }

    /// Behind the player
    pub fn third_person() -> Self {
        Self::built_in("third_person")
    }

    /// In front of the player
    pub fn third_person_front() -> Self {
        Self::built_in("third_person_front")
    }
}

preset! {
    /// A camera at a position of its own, which can look at an entity and play animations
    FreePreset
}

impl FreePreset {
    /// Inherits from [`FreePreset::free`]
    pub fn new(identifier: Identifier) -> Result<Self, CameraError> {
        Ok(Self { data: CameraPresetData::custom(identifier)?, parent: Some(Arc::new(Self::free())) })
    }

    /// The preset of the client that all others of this kind come from
    pub fn free() -> Self {
        Self::built_in("free")
    }

    /// Geyser's own `geyser:free_*` presets. An extension can neither register them nor inherit
    /// from them.
    #[doc(hidden)]
    pub fn geyser_free(identifier: Identifier) -> Self {
        Self { data: CameraPresetData::empty(identifier), parent: None }
    }

    pub fn with_parent(mut self, parent: FreePreset) -> Self {
        self.parent = Some(Arc::new(parent));
        self
    }

    pub fn with_position(mut self, position: Vector3f) -> Result<Self, CameraError> {
        self.data.position = Some(finite3(position, "position")?);
        Ok(self)
    }

    /// As on Java, with a pitch between -90 and 90
    pub fn with_rotation(mut self, pitch: f32, yaw: f32) -> Result<Self, CameraError> {
        self.data.rotation = Some(rotation(pitch, yaw, "rotation")?);
        Ok(self)
    }

    /// How fast the camera turns towards the entity it looks at, in degrees per second. Zero keeps
    /// up with the entity at any speed.
    pub fn with_look_at_rotation_speed(mut self, speed: f32) -> Result<Self, CameraError> {
        self.data.look_at_rotation_speed = Some(not_negative(speed, "rotation speed")?);
        Ok(self)
    }

    /// Whether the camera looks at the entity from the first frame on, and only then turns with the
    /// rotation speed
    pub fn with_snap_to_look_at_target(mut self, snap: bool) -> Self {
        self.data.snap_to_look_at_target = Some(snap);
        self
    }

    /// How far the camera turns left (x) and right (y) while it looks at an entity, in degrees from
    /// where it faced first
    pub fn with_horizontal_look_at_limit(mut self, limit: Vector2f) -> Result<Self, CameraError> {
        not_negative(limit.x, "horizontal look at limit")?;
        not_negative(limit.y, "horizontal look at limit")?;
        self.data.horizontal_look_at_limit = Some(limit);
        Ok(self)
    }

    /// The lowest (x) and highest (y) angle the camera turns to while it looks at an entity. 0 is
    /// straight down, 90 the horizon and 180 straight up.
    pub fn with_vertical_look_at_limit(mut self, limit: Vector2f) -> Result<Self, CameraError> {
        in_range(limit.x, 0.0, 180.0, "vertical look at limit")?;
        in_range(limit.y, 0.0, 180.0, "vertical look at limit")?;
        if limit.x > limit.y {
            return Err(CameraError::LimitOrder);
        }
        self.data.vertical_look_at_limit = Some(limit);
        Ok(self)
    }

    /// Whether the camera keeps trying to look at an entity that left the limits, instead of turning
    /// back to where it faced first
    pub fn with_continue_looking_at(mut self, continue_looking_at: bool) -> Self {
        self.data.continue_looking_at = Some(continue_looking_at);
        self
    }
}

preset! {
    /// A camera around the player or attached entity. The player can turn it.
    OrbitPreset
}
follow_preset!(OrbitPreset);

impl OrbitPreset {
    /// Inherits from [`OrbitPreset::follow_orbit`]
    pub fn new(identifier: Identifier) -> Result<Self, CameraError> {
        Ok(Self { data: CameraPresetData::custom(identifier)?, parent: Some(Arc::new(Self::follow_orbit())) })
    }

    /// The preset of the client that all others of this kind come from. Unlike those, the client
    /// turns the player the first time it is used (1.26.70).
    pub fn follow_orbit() -> Self {
        Self::built_in("follow_orbit")
    }

    pub fn with_parent(mut self, parent: OrbitPreset) -> Self {
        self.parent = Some(Arc::new(parent));
        self
    }

    /// The distance to the player or attached entity
    pub fn with_radius(mut self, radius: f32) -> Result<Self, CameraError> {
        self.data.radius = Some(not_negative(radius, "radius")?);
        Ok(self)
    }

    /// Turns the player when the preset is used for the first time, with a pitch between -90 and
    /// 90. Clients before 1.26.50 ignore it.
    pub fn with_starting_rotation(mut self, pitch: f32, yaw: f32) -> Result<Self, CameraError> {
        self.data.starting_rotation = Some(rotation(pitch, yaw, "starting rotation")?);
        Ok(self)
    }
}

preset! {
    /// A camera that follows the player or attached entity from a fixed angle, like from above
    BoomPreset
}
follow_preset!(BoomPreset);

impl BoomPreset {
    /// Inherits from [`BoomPreset::fixed_boom`]
    pub fn new(identifier: Identifier) -> Result<Self, CameraError> {
        Ok(Self { data: CameraPresetData::custom(identifier)?, parent: Some(Arc::new(Self::fixed_boom())) })
    }

    /// The preset of the client that all others of this kind come from
    pub fn fixed_boom() -> Self {
        Self::built_in("fixed_boom")
    }

    pub fn with_parent(mut self, parent: BoomPreset) -> Self {
        self.parent = Some(Arc::new(parent));
        self
    }
}

/// A camera that follows the player or another entity. Only these can be attached or have offsets.
#[derive(Debug, Clone, PartialEq)]
pub enum FollowPreset {
    Orbit(OrbitPreset),
    Boom(BoomPreset),
}

/// A camera preset of any kind. An extension registers its own ones in the
/// [`SessionDefineCameraPresetsEvent`](crate::SessionDefineCameraPresetsEvent).
#[derive(Debug, Clone, PartialEq)]
pub enum CameraPreset {
    Perspective(PerspectivePreset),
    Free(FreePreset),
    Orbit(OrbitPreset),
    Boom(BoomPreset),
}

impl CameraPreset {
    pub fn identifier(&self) -> &Identifier {
        &self.data().identifier
    }

    pub fn data(&self) -> &CameraPresetData {
        match self {
            Self::Perspective(preset) => &preset.data,
            Self::Free(preset) => &preset.data,
            Self::Orbit(preset) => &preset.data,
            Self::Boom(preset) => &preset.data,
        }
    }

    /// `None` for a built-in preset
    pub fn parent(&self) -> Option<CameraPreset> {
        match self {
            Self::Perspective(preset) => preset.parent().cloned().map(Self::Perspective),
            Self::Free(preset) => preset.parent().cloned().map(Self::Free),
            Self::Orbit(preset) => preset.parent().cloned().map(Self::Orbit),
            Self::Boom(preset) => preset.parent().cloned().map(Self::Boom),
        }
    }

    /// Whether every client has this preset. Custom ones can't use the `minecraft` namespace.
    pub fn is_built_in(&self) -> bool {
        self.identifier().is_vanilla()
    }
}

impl From<PerspectivePreset> for CameraPreset {
    fn from(preset: PerspectivePreset) -> Self {
        Self::Perspective(preset)
    }
}

impl From<FreePreset> for CameraPreset {
    fn from(preset: FreePreset) -> Self {
        Self::Free(preset)
    }
}

impl From<OrbitPreset> for CameraPreset {
    fn from(preset: OrbitPreset) -> Self {
        Self::Orbit(preset)
    }
}

impl From<BoomPreset> for CameraPreset {
    fn from(preset: BoomPreset) -> Self {
        Self::Boom(preset)
    }
}

impl From<FollowPreset> for CameraPreset {
    fn from(preset: FollowPreset) -> Self {
        match preset {
            FollowPreset::Orbit(preset) => Self::Orbit(preset),
            FollowPreset::Boom(preset) => Self::Boom(preset),
        }
    }
}

impl From<OrbitPreset> for FollowPreset {
    fn from(preset: OrbitPreset) -> Self {
        Self::Orbit(preset)
    }
}

impl From<BoomPreset> for FollowPreset {
    fn from(preset: BoomPreset) -> Self {
        Self::Boom(preset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(path: &str) -> Identifier {
        Identifier::new("test", path).unwrap()
    }

    #[test]
    fn values_the_client_uses_are_accepted() {
        let orbit = OrbitPreset::new(id("orbit")).unwrap();
        orbit.with_radius(0.0).unwrap().with_radius(150.0).unwrap();
        FreePreset::new(id("free"))
            .unwrap()
            .with_horizontal_look_at_limit(Vector2f::new(200.0, 200.0))
            .unwrap()
            .with_vertical_look_at_limit(Vector2f::new(100.0, 170.0))
            .unwrap()
            .with_look_at_rotation_speed(0.0)
            .unwrap();
    }

    #[test]
    fn values_the_client_changes_or_ignores_are_rejected() {
        let orbit = || OrbitPreset::new(id("orbit")).unwrap();
        assert!(orbit().with_radius(-1.0).is_err());
        assert!(orbit().with_starting_rotation(120.0, 0.0).is_err());
        assert!(orbit().with_view_offset(Vector2f::new(f32::NAN, 0.0)).is_err());

        let free = || FreePreset::new(id("free")).unwrap();
        assert!(free().with_rotation(120.0, 0.0).is_err());
        assert!(free().with_horizontal_look_at_limit(Vector2f::new(-30.0, 30.0)).is_err());
        assert!(free().with_vertical_look_at_limit(Vector2f::new(120.0, 45.0)).is_err());
        assert!(free().with_vertical_look_at_limit(Vector2f::new(0.0, 190.0)).is_err());
        assert!(free().with_look_at_rotation_speed(-5.0).is_err());
    }

    #[test]
    fn custom_presets_cannot_take_the_minecraft_namespace() {
        let free = Identifier::minecraft("free").unwrap();
        assert_eq!(FreePreset::new(free.clone()), Err(CameraError::ReservedNamespace(free)));
    }

    #[test]
    fn built_in_presets_have_the_names_of_the_client() {
        let names = [
            PerspectivePreset::first_person().into(),
            PerspectivePreset::third_person().into(),
            PerspectivePreset::third_person_front().into(),
            FreePreset::free().into(),
            OrbitPreset::follow_orbit().into(),
            BoomPreset::fixed_boom().into(),
        ]
        .map(|preset: CameraPreset| {
            assert!(preset.is_built_in() && preset.parent().is_none());
            preset.identifier().to_string()
        });
        assert_eq!(
            names,
            [
                "minecraft:first_person",
                "minecraft:third_person",
                "minecraft:third_person_front",
                "minecraft:free",
                "minecraft:follow_orbit",
                "minecraft:fixed_boom"
            ]
        );
    }
}
