//! Math utilities
//!
//! Ported from: org/geysermc/geyser/util/MathUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/MathUtils.java
//!
//! Provides mathematical utility functions.

/// Wrap degrees to the range [-180, 180)
///
/// Based on Java's MathUtils.wrapDegrees(double)
#[inline]
pub fn wrap_degrees(value: f64) -> f64 {
    let mut result = value % 360.0;
    if result >= 180.0 {
        result -= 360.0;
    }
    if result < -180.0 {
        result += 360.0;
    }
    result
}

/// Wrap degrees to the range [-180, 180) for f32
#[inline]
pub fn wrap_degrees_f32(value: f32) -> f32 {
    wrap_degrees(value as f64) as f32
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
        i - 1
    } else {
        i
    }
}

/// Fast ceil for f64 to i32
#[inline]
pub fn ceil(value: f64) -> i32 {
    let i = value as i32;
    if value > i as f64 {
        i + 1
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
        assert!((wrap_degrees(-90.0) - (-90.0)).abs() < 0.001);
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
}
