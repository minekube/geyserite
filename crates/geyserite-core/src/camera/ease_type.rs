//! Camera ease types for transitions
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraEaseType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraEaseType.java
//!
//! These are all the easing types that can be used when sending camera position instructions.
//! See https://easings.net/ for more information.

/// Camera easing types for smooth transitions
///
/// When using these, the client won't teleport to the new camera position,
/// but instead transition to it smoothly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraEaseType {
    /// Linear interpolation
    Linear,
    /// Spring physics
    Spring,
    /// Sine ease in
    EaseInSine,
    /// Sine ease out
    EaseOutSine,
    /// Sine ease in-out
    EaseInOutSine,
    /// Quadratic ease in
    EaseInQuad,
    /// Quadratic ease out
    EaseOutQuad,
    /// Quadratic ease in-out
    EaseInOutQuad,
    /// Cubic ease in
    EaseInCubic,
    /// Cubic ease out
    EaseOutCubic,
    /// Cubic ease in-out
    EaseInOutCubic,
    /// Quartic ease in
    EaseInQuart,
    /// Quartic ease out
    EaseOutQuart,
    /// Quartic ease in-out
    EaseInOutQuart,
    /// Quintic ease in
    EaseInQuint,
    /// Quintic ease out
    EaseOutQuint,
    /// Quintic ease in-out
    EaseInOutQuint,
    /// Exponential ease in
    EaseInExpo,
    /// Exponential ease out
    EaseOutExpo,
    /// Exponential ease in-out
    EaseInOutExpo,
    /// Circular ease in
    EaseInCirc,
    /// Circular ease out
    EaseOutCirc,
    /// Circular ease in-out
    EaseInOutCirc,
    /// Back ease in
    EaseInBack,
    /// Back ease out
    EaseOutBack,
    /// Back ease in-out
    EaseInOutBack,
    /// Elastic ease in
    EaseInElastic,
    /// Elastic ease out
    EaseOutElastic,
    /// Elastic ease in-out
    EaseInOutElastic,
    /// Bounce ease in
    EaseInBounce,
    /// Bounce ease out
    EaseOutBounce,
    /// Bounce ease in-out
    EaseInOutBounce,
}

impl CameraEaseType {
    /// Get the Bedrock protocol ID for this ease type
    pub fn id(&self) -> &'static str {
        match self {
            CameraEaseType::Linear => "linear",
            CameraEaseType::Spring => "spring",
            CameraEaseType::EaseInSine => "in_sine",
            CameraEaseType::EaseOutSine => "out_sine",
            CameraEaseType::EaseInOutSine => "in_out_sine",
            CameraEaseType::EaseInQuad => "in_quad",
            CameraEaseType::EaseOutQuad => "out_quad",
            CameraEaseType::EaseInOutQuad => "in_out_quad",
            CameraEaseType::EaseInCubic => "in_cubic",
            CameraEaseType::EaseOutCubic => "out_cubic",
            CameraEaseType::EaseInOutCubic => "in_out_cubic",
            CameraEaseType::EaseInQuart => "in_quart",
            CameraEaseType::EaseOutQuart => "out_quart",
            CameraEaseType::EaseInOutQuart => "in_out_quart",
            CameraEaseType::EaseInQuint => "in_quint",
            CameraEaseType::EaseOutQuint => "out_quint",
            CameraEaseType::EaseInOutQuint => "in_out_quint",
            CameraEaseType::EaseInExpo => "in_expo",
            CameraEaseType::EaseOutExpo => "out_expo",
            CameraEaseType::EaseInOutExpo => "in_out_expo",
            CameraEaseType::EaseInCirc => "in_circ",
            CameraEaseType::EaseOutCirc => "out_circ",
            CameraEaseType::EaseInOutCirc => "in_out_circ",
            CameraEaseType::EaseInBack => "in_back",
            CameraEaseType::EaseOutBack => "out_back",
            CameraEaseType::EaseInOutBack => "in_out_back",
            CameraEaseType::EaseInElastic => "in_elastic",
            CameraEaseType::EaseOutElastic => "out_elastic",
            CameraEaseType::EaseInOutElastic => "in_out_elastic",
            CameraEaseType::EaseInBounce => "in_bounce",
            CameraEaseType::EaseOutBounce => "out_bounce",
            CameraEaseType::EaseInOutBounce => "in_out_bounce",
        }
    }

    /// Get ease type from ID string
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "linear" => Some(CameraEaseType::Linear),
            "spring" => Some(CameraEaseType::Spring),
            "in_sine" => Some(CameraEaseType::EaseInSine),
            "out_sine" => Some(CameraEaseType::EaseOutSine),
            "in_out_sine" => Some(CameraEaseType::EaseInOutSine),
            "in_quad" => Some(CameraEaseType::EaseInQuad),
            "out_quad" => Some(CameraEaseType::EaseOutQuad),
            "in_out_quad" => Some(CameraEaseType::EaseInOutQuad),
            "in_cubic" => Some(CameraEaseType::EaseInCubic),
            "out_cubic" => Some(CameraEaseType::EaseOutCubic),
            "in_out_cubic" => Some(CameraEaseType::EaseInOutCubic),
            "in_quart" => Some(CameraEaseType::EaseInQuart),
            "out_quart" => Some(CameraEaseType::EaseOutQuart),
            "in_out_quart" => Some(CameraEaseType::EaseInOutQuart),
            "in_quint" => Some(CameraEaseType::EaseInQuint),
            "out_quint" => Some(CameraEaseType::EaseOutQuint),
            "in_out_quint" => Some(CameraEaseType::EaseInOutQuint),
            "in_expo" => Some(CameraEaseType::EaseInExpo),
            "out_expo" => Some(CameraEaseType::EaseOutExpo),
            "in_out_expo" => Some(CameraEaseType::EaseInOutExpo),
            "in_circ" => Some(CameraEaseType::EaseInCirc),
            "out_circ" => Some(CameraEaseType::EaseOutCirc),
            "in_out_circ" => Some(CameraEaseType::EaseInOutCirc),
            "in_back" => Some(CameraEaseType::EaseInBack),
            "out_back" => Some(CameraEaseType::EaseOutBack),
            "in_out_back" => Some(CameraEaseType::EaseInOutBack),
            "in_elastic" => Some(CameraEaseType::EaseInElastic),
            "out_elastic" => Some(CameraEaseType::EaseOutElastic),
            "in_out_elastic" => Some(CameraEaseType::EaseInOutElastic),
            "in_bounce" => Some(CameraEaseType::EaseInBounce),
            "out_bounce" => Some(CameraEaseType::EaseOutBounce),
            "in_out_bounce" => Some(CameraEaseType::EaseInOutBounce),
            _ => None,
        }
    }
}

impl Default for CameraEaseType {
    fn default() -> Self {
        CameraEaseType::Linear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id() {
        assert_eq!(CameraEaseType::Linear.id(), "linear");
        assert_eq!(CameraEaseType::EaseInOutBounce.id(), "in_out_bounce");
    }

    #[test]
    fn test_from_id() {
        assert_eq!(CameraEaseType::from_id("linear"), Some(CameraEaseType::Linear));
        assert_eq!(CameraEaseType::from_id("in_out_elastic"), Some(CameraEaseType::EaseInOutElastic));
        assert_eq!(CameraEaseType::from_id("invalid"), None);
    }

    #[test]
    fn test_roundtrip() {
        for ease_type in [
            CameraEaseType::Linear,
            CameraEaseType::Spring,
            CameraEaseType::EaseInSine,
            CameraEaseType::EaseOutBounce,
        ] {
            let id = ease_type.id();
            let parsed = CameraEaseType::from_id(id);
            assert_eq!(parsed, Some(ease_type));
        }
    }
}
