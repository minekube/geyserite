//! Camera fade types
//!
//! Ported from: org/geysermc/geyser/impl/camera/GeyserCameraFade.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/GeyserCameraFade.java
//!
//! Also implements: org/geysermc/geyser/api/bedrock/camera/CameraFade.java

/// RGB color for camera fade
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeColor {
    /// Red component (0-255)
    pub red: u8,
    /// Green component (0-255)
    pub green: u8,
    /// Blue component (0-255)
    pub blue: u8,
}

impl FadeColor {
    /// Create a new fade color
    pub fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Create from RGB values (0.0-1.0)
    pub fn from_normalized(red: f32, green: f32, blue: f32) -> Self {
        Self {
            red: (red * 255.0) as u8,
            green: (green * 255.0) as u8,
            blue: (blue * 255.0) as u8,
        }
    }

    /// Create black color
    pub fn black() -> Self {
        Self::new(0, 0, 0)
    }

    /// Create white color
    pub fn white() -> Self {
        Self::new(255, 255, 255)
    }
}

impl Default for FadeColor {
    fn default() -> Self {
        Self::black()
    }
}

/// Camera fade instruction
///
/// Represents a colored fade overlay on the camera.
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraFade.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraFade.java
#[derive(Debug, Clone, PartialEq)]
pub struct CameraFadeInstruction {
    /// The color of the fade overlay
    pub color: FadeColor,
    /// Seconds it takes to fade in (0-10)
    pub fade_in_seconds: f32,
    /// Seconds the overlay is held (0-10)
    pub fade_hold_seconds: f32,
    /// Seconds it takes to fade out (0-10)
    pub fade_out_seconds: f32,
}

impl CameraFadeInstruction {
    /// Minimum total fade time
    pub const MIN_TOTAL_TIME: f32 = 0.5;
    /// Maximum total fade time
    pub const MAX_TOTAL_TIME: f32 = 30.0;
    /// Maximum individual phase time
    pub const MAX_PHASE_TIME: f32 = 10.0;

    /// Create a new camera fade instruction
    pub fn new(
        color: FadeColor,
        fade_in_seconds: f32,
        fade_hold_seconds: f32,
        fade_out_seconds: f32,
    ) -> Self {
        Self {
            color,
            fade_in_seconds: fade_in_seconds.clamp(0.0, Self::MAX_PHASE_TIME),
            fade_hold_seconds: fade_hold_seconds.clamp(0.0, Self::MAX_PHASE_TIME),
            fade_out_seconds: fade_out_seconds.clamp(0.0, Self::MAX_PHASE_TIME),
        }
    }

    /// Create a builder
    pub fn builder() -> CameraFadeBuilder {
        CameraFadeBuilder::new()
    }

    /// Get the total duration
    pub fn total_duration(&self) -> f32 {
        self.fade_in_seconds + self.fade_hold_seconds + self.fade_out_seconds
    }

    /// Check if the fade times are valid
    pub fn is_valid(&self) -> bool {
        let total = self.total_duration();
        total >= Self::MIN_TOTAL_TIME && total <= Self::MAX_TOTAL_TIME
    }
}

/// Builder for CameraFadeInstruction
#[derive(Debug, Clone, Default)]
pub struct CameraFadeBuilder {
    color: FadeColor,
    fade_in_seconds: f32,
    fade_hold_seconds: f32,
    fade_out_seconds: f32,
}

impl CameraFadeBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the fade color
    pub fn color(mut self, color: FadeColor) -> Self {
        self.color = color;
        self
    }

    /// Set the fade in duration
    pub fn fade_in_seconds(mut self, seconds: f32) -> Self {
        self.fade_in_seconds = seconds.clamp(0.0, CameraFadeInstruction::MAX_PHASE_TIME);
        self
    }

    /// Set the fade hold duration
    pub fn fade_hold_seconds(mut self, seconds: f32) -> Self {
        self.fade_hold_seconds = seconds.clamp(0.0, CameraFadeInstruction::MAX_PHASE_TIME);
        self
    }

    /// Set the fade out duration
    pub fn fade_out_seconds(mut self, seconds: f32) -> Self {
        self.fade_out_seconds = seconds.clamp(0.0, CameraFadeInstruction::MAX_PHASE_TIME);
        self
    }

    /// Build the camera fade instruction
    pub fn build(self) -> CameraFadeInstruction {
        CameraFadeInstruction {
            color: self.color,
            fade_in_seconds: self.fade_in_seconds,
            fade_hold_seconds: self.fade_hold_seconds,
            fade_out_seconds: self.fade_out_seconds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fade_color() {
        let color = FadeColor::new(255, 128, 0);
        assert_eq!(color.red, 255);
        assert_eq!(color.green, 128);
        assert_eq!(color.blue, 0);
    }

    #[test]
    fn test_fade_color_normalized() {
        let color = FadeColor::from_normalized(1.0, 0.5, 0.0);
        assert_eq!(color.red, 255);
        assert_eq!(color.green, 127);
        assert_eq!(color.blue, 0);
    }

    #[test]
    fn test_camera_fade() {
        let fade = CameraFadeInstruction::builder()
            .color(FadeColor::black())
            .fade_in_seconds(0.5)
            .fade_hold_seconds(1.0)
            .fade_out_seconds(0.5)
            .build();

        assert_eq!(fade.total_duration(), 2.0);
        assert!(fade.is_valid());
    }

    #[test]
    fn test_fade_validation() {
        // Too short
        let fade = CameraFadeInstruction::new(FadeColor::black(), 0.1, 0.1, 0.1);
        assert!(!fade.is_valid());

        // Valid
        let fade = CameraFadeInstruction::new(FadeColor::black(), 1.0, 1.0, 1.0);
        assert!(fade.is_valid());
    }
}
