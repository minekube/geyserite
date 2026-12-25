//! Lets extensions define cameras for a player
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionDefineCameraPresetsEvent.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraAnimationRegisterException.java
//! Ported from: org/geysermc/geyser/api/bedrock/camera/preset/CameraPresetRegisterException.java
//! Ported from: org/geysermc/geyser/event/type/SessionDefineCameraPresetsEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionDefineCameraPresetsEvent.java

use indexmap::IndexMap;
use thiserror::Error;

use crate::connection::GeyserConnection;
use crate::{CameraAnimation, CameraPreset, Event, Identifier};

/// Geyser's presets that extensions can neither register nor inherit from
const GEYSER_PRESETS: [&str; 4] =
    ["geyser:free_audio", "geyser:free_effects", "geyser:free_audio_effects", "geysermc:spectator"];

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CameraPresetRegisterError {
    #[error("Camera preset {0} is already registered")]
    AlreadyRegistered(Identifier),
    #[error("Unknown parent camera preset {parent} for {preset}")]
    UnknownParent { preset: Identifier, parent: Identifier },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CameraAnimationRegisterError {
    #[error("Camera animation {0} is already registered")]
    AlreadyRegistered(Identifier),
    #[error("Camera animation {animation} needs a registered preset, not {preset}")]
    UnknownPreset { animation: Identifier, preset: Identifier },
}

/// Fired once for every connection, right before the client gets the camera presets. They can't
/// change later.
///
/// The camera of the connection can't be used yet, only from the
/// [`SessionJoinEvent`](crate::SessionJoinEvent) on.
pub struct SessionDefineCameraPresetsEvent {
    connection: Box<dyn GeyserConnection>,
    presets: IndexMap<Identifier, CameraPreset>,
    animations: IndexMap<Identifier, CameraAnimation>,
}

impl SessionDefineCameraPresetsEvent {
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self { connection, presets: IndexMap::new(), animations: IndexMap::new() }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    /// The presets registered so far
    pub fn presets(&self) -> &IndexMap<Identifier, CameraPreset> {
        &self.presets
    }

    /// The animations registered so far
    pub fn animations(&self) -> &IndexMap<Identifier, CameraAnimation> {
        &self.animations
    }

    /// Registers a preset. Its parent has to be built-in or registered before.
    pub fn register(&mut self, preset: impl Into<CameraPreset>) -> Result<(), CameraPresetRegisterError> {
        let preset = preset.into();
        let identifier = preset.identifier().clone();
        let taken = self.presets.contains_key(&identifier)
            || preset.is_built_in()
            || GEYSER_PRESETS.contains(&identifier.to_string().as_str());
        if taken {
            return Err(CameraPresetRegisterError::AlreadyRegistered(identifier));
        }
        if let Some(parent) = preset.parent().filter(|parent| !self.is_known(parent)) {
            return Err(CameraPresetRegisterError::UnknownParent {
                preset: identifier,
                parent: parent.identifier().clone(),
            });
        }
        self.presets.insert(identifier, preset);
        Ok(())
    }

    /// Registers an animation, so that it can be played by its identifier. Its preset has to be
    /// built-in or registered before.
    pub fn register_animation(
        &mut self,
        identifier: Identifier,
        animation: CameraAnimation,
    ) -> Result<(), CameraAnimationRegisterError> {
        if self.animations.contains_key(&identifier) {
            return Err(CameraAnimationRegisterError::AlreadyRegistered(identifier));
        }
        if !self.is_known(&animation.preset().clone().into()) {
            return Err(CameraAnimationRegisterError::UnknownPreset {
                animation: identifier,
                preset: animation.preset().identifier().clone(),
            });
        }
        self.animations.insert(identifier, animation);
        Ok(())
    }

    /// It has to be the registered preset itself, not another one with the same identifier
    fn is_known(&self, preset: &CameraPreset) -> bool {
        preset.is_built_in() || self.presets.get(preset.identifier()) == Some(preset)
    }

    /// What was registered, for the session
    pub fn into_registered(self) -> (IndexMap<Identifier, CameraPreset>, IndexMap<Identifier, CameraAnimation>) {
        (self.presets, self.animations)
    }
}

impl Event for SessionDefineCameraPresetsEvent {}
