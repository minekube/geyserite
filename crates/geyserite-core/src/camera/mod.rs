//! Camera utilities for Bedrock
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera

pub mod api;
pub mod definitions;
mod ease_type;
pub mod perspective;

pub use api::{
    CameraColor, CameraDataTrait, CameraFade, CameraFadeBuilder, CameraPerspective,
    CameraPosition, CameraPositionBuilder, CameraShake, GuiElement,
};
pub use definitions::{
    CameraAudioListener, CameraDefinition, CameraPreset, CAMERA_DEFINITIONS, CAMERA_PRESETS,
};
pub use ease_type::CameraEaseType;
pub use perspective::CameraPerspective as PerspectiveType;
