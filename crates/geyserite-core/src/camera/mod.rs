//! Camera utilities for Bedrock
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera

pub mod api;
pub mod data;
pub mod definitions;
mod ease_type;
pub mod fade;
pub mod perspective;
pub mod position;
pub mod shake;

pub use api::{
    CameraColor, CameraDataTrait, CameraFade, CameraFadeBuilder, CameraPerspective,
    CameraPosition, CameraPositionBuilder, CameraShake, GuiElement,
};
pub use data::{CameraData, CameraDataHolder};
pub use definitions::{
    CameraAudioListener, CameraDefinition, CameraPreset, CAMERA_DEFINITIONS, CAMERA_PRESETS,
};
pub use ease_type::CameraEaseType;
pub use fade::{CameraFadeBuilder as FadeBuilder, CameraFadeInstruction, FadeColor};
pub use perspective::CameraPerspective as PerspectiveType;
pub use position::{CameraPositionBuilder as PositionBuilder, CameraPositionInstruction, Vec3f};
pub use shake::CameraShakeType;
