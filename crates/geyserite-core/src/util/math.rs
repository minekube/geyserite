//! Math utilities
//!
//! Ported from: org/geysermc/geyser/util/MathUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/MathUtils.java
//!
//! Provides mathematical utility functions.

use bedrock_protocol_rs::types::trig_math;

/// Wrap degrees to the range [-180, 180)
///
/// Based on Java's MathUtils.wrapDegrees(double)
#[inline]
pub fn wrap_degrees(value: f64) -> f64 {
    // Java makes a float of it first
    let mut result = value as f32 % 360.0;
    if result >= 180.0 {
        result -= 360.0;
    }
    if result < -180.0 {
        result += 360.0;
    }
    result.into()
}

/// Wrap degrees to the range [-180, 180) for f32
#[inline]
pub fn wrap_degrees_f32(value: f32) -> f32 {
    wrap_degrees(value as f64) as f32
}

/// The double that is written like this float, `Double.parseDouble(Float.toString(value))` in Java.
/// A cast keeps the exact value of the float instead, so 1.1 becomes 1.10000002384185791015625.
pub fn decimal_f32_as_f64(value: f32) -> f64 {
    // The decimal form of a float is always a valid double
    value.to_string().parse().unwrap_or(value as f64)
}

/// The float with which Java makes radians of some angles. Others are calculated with doubles.
pub const RADIANS_PER_DEGREE: f32 = 0.017_453_292;

/// The direction of an angle in degrees, where 0 is south and 90 east.
///
/// Ported from: `Vector3f.createDirectionDeg(0, float)`
pub fn direction(degrees: f32) -> crate::entity::Vec3f {
    let angle = f64::from(java_radians(degrees));
    crate::entity::Vec3f::new(trig_math::sin(angle), 0.0, trig_math::cos(angle))
}

/// `(float) Math.toRadians(float)` in Java, which has other last digits than [`f32::to_radians`]
pub fn java_radians(degrees: f32) -> f32 {
    f64::from(degrees).to_radians() as f32
}

/// Rotate velocity by pitch and then yaw.
///
/// Ported exactly from Java Geyser's `MathUtils.xYRot`.
pub fn x_y_rot(velocity: crate::entity::Vec3f, pitch: f32, yaw: f32) -> crate::entity::Vec3f {
    let (pitch_sin, pitch_cos) = (trig_math::sin(pitch.into()), trig_math::cos(pitch.into()));
    let rotated_y = velocity.y * pitch_cos + velocity.z * pitch_sin;
    let rotated_z = velocity.z * pitch_cos - velocity.y * pitch_sin;

    let (yaw_sin, yaw_cos) = (trig_math::sin(yaw.into()), trig_math::cos(yaw.into()));
    crate::entity::Vec3f::new(
        velocity.x * yaw_cos + rotated_z * yaw_sin,
        rotated_y,
        rotated_z * yaw_cos - velocity.x * yaw_sin,
    )
}

/// Clamp a value between min and max
#[inline]
pub fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Floor division for integers
#[inline]
pub fn floor_div(x: i32, y: i32) -> i32 {
    let r = x / y;
    // If the signs differ and there is a remainder, floor the result
    if (x ^ y) < 0 && (r * y != x) {
        r - 1
    } else {
        r
    }
}

/// Fast floor for f64 to i32
#[inline]
pub fn floor(value: f64) -> i32 {
    let i = value as i32;
    if value < i as f64 {
        i.wrapping_sub(1)
    } else {
        i
    }
}

/// Fast ceil for f64 to i32
#[inline]
pub fn ceil(value: f64) -> i32 {
    let i = value as i32;
    if value > i as f64 {
        i.wrapping_add(1)
    } else {
        i
    }
}

/// Clamp f32 value between min and max
#[inline]
pub fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Clamp f64 value between min and max
#[inline]
pub fn clamp_f64(value: f64, min: f64, max: f64) -> f64 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Constrain a value (alias for clamp)
#[inline]
pub fn constrain(value: f64, min: f64, max: f64) -> f64 {
    clamp_f64(value, min, max)
}

/// MathUtils struct for Java-style static method access
pub struct MathUtils;

impl MathUtils {
    pub fn wrap_degrees(value: f64) -> f64 {
        wrap_degrees(value)
    }

    pub fn wrap_degrees_f32(value: f32) -> f32 {
        wrap_degrees_f32(value)
    }

    pub fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
        clamp(value, min, max)
    }

    pub fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
        clamp_f32(value, min, max)
    }

    pub fn clamp_f64(value: f64, min: f64, max: f64) -> f64 {
        clamp_f64(value, min, max)
    }

    pub fn constrain(value: f64, min: f64, max: f64) -> f64 {
        constrain(value, min, max)
    }

    pub fn floor_div(x: i32, y: i32) -> i32 {
        floor_div(x, y)
    }

    pub fn floor(value: f64) -> i32 {
        floor(value)
    }

    pub fn ceil(value: f64) -> i32 {
        ceil(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap_degrees() {
        assert!((wrap_degrees(0.0) - 0.0).abs() < 0.001);
        assert!((wrap_degrees(180.0) - (-180.0)).abs() < 0.001);
        assert!((wrap_degrees(360.0) - 0.0).abs() < 0.001);
        assert!((wrap_degrees(540.0) - (-180.0)).abs() < 0.001);
        assert!((wrap_degrees(-180.0) - (-180.0)).abs() < 0.001);
        assert!((wrap_degrees(-360.0) - 0.0).abs() < 0.001);
        assert!((wrap_degrees(90.0) - 90.0).abs() < 0.001);
        // As exact as Java, and not more: -261.069626 is a float with fewer digits after the point
        assert_eq!(wrap_degrees(-261.069626) as f32, -261.069_64_f32 + 360.0);
        assert!((wrap_degrees(-90.0) - (-90.0)).abs() < 0.001);
    }

    #[test]
    fn test_x_y_rot_matches_java_operation_order() {
        let rotated = x_y_rot(
            crate::entity::Vec3f::new(1.0, 2.0, 3.0),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::FRAC_PI_2,
        );

        // The table of Java isn't more exact than this
        assert!((rotated.x + 2.0).abs() < 1.0e-5);
        assert!((rotated.y - 3.0).abs() < 1.0e-5);
        assert!((rotated.z + 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn test_floor() {
        assert_eq!(floor(1.5), 1);
        assert_eq!(floor(-1.5), -2);
        assert_eq!(floor(1.0), 1);
        assert_eq!(floor(-1.0), -1);
    }

    #[test]
    fn test_ceil() {
        assert_eq!(ceil(1.5), 2);
        assert_eq!(ceil(-1.5), -1);
        assert_eq!(ceil(1.0), 1);
        assert_eq!(ceil(-1.0), -1);
    }
    #[test]
    fn decimal_f32_as_f64_keeps_the_decimal_digits() {
        use crate::entity::player::PLAYER_OFFSET;

        assert_eq!(decimal_f32_as_f64(PLAYER_OFFSET), 1.62001_f64);
        assert_ne!(PLAYER_OFFSET as f64, 1.62001_f64);
        assert_eq!(decimal_f32_as_f64(-60.000004_f32), -60.000004_f64);
    }
}
