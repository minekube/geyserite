//! Vanilla-like custom waypoint style implementation.
//!
//! Ported from: org.geysermc.geyser.session.cache.waypoint.VanillaWaypoint.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/waypoint/VanillaWaypoint.java

use super::CustomWaypointStyle;
use crate::Identifier;

/// A Java-style distance-banded waypoint texture set.
#[derive(Debug, Clone, PartialEq)]
pub struct VanillaWaypointStyle {
    near_distance: i32,
    far_distance: i32,
    textures: Vec<String>,
}

impl VanillaWaypointStyle {
    pub const DEFAULT_NEAR_DISTANCE: i32 = 128;
    pub const DEFAULT_FAR_DISTANCE: i32 = 332;

    /// Creates a validated vanilla-like style.
    pub fn new(
        near_distance: i32,
        far_distance: i32,
        textures: Vec<String>,
    ) -> Result<Self, String> {
        if near_distance < 0 {
            return Err("near_distance may not be below 0".to_string());
        }
        if near_distance >= far_distance {
            return Err("near_distance may not be equal to or above far_distance".to_string());
        }
        if textures.is_empty() {
            return Err("waypoint style must have at least one texture".to_string());
        }
        Ok(Self {
            near_distance,
            far_distance,
            textures,
        })
    }

    /// The built-in Bedrock locator-bar style used when no custom mapping is registered.
    pub fn vanilla_default() -> Self {
        Self::new(
            Self::DEFAULT_NEAR_DISTANCE,
            Self::DEFAULT_FAR_DISTANCE,
            (0..=3)
                .map(|index| format!("ui/locator_bar_dot_{index}"))
                .collect(),
        )
        .expect("the built-in waypoint style is valid")
    }

    fn lerp_index(&self, distance: f32) -> usize {
        let alpha = (distance - self.near_distance as f32)
            / (self.far_distance - self.near_distance) as f32;
        let upper = self.textures.len() as i32 - 1;
        (1 + (alpha * (upper - 1) as f32).floor() as i32).max(0) as usize
    }
}

impl CustomWaypointStyle for VanillaWaypointStyle {
    fn texture_path(&self, style: &Identifier, distance: f32) -> String {
        // The style parameter is intentionally unused, matching Java's VanillaWaypoint.
        let _ = style;
        if distance < self.near_distance as f32 {
            self.textures[0].clone()
        } else if distance >= self.far_distance as f32 {
            self.textures.last().expect("textures is non-empty").clone()
        } else if self.textures.len() == 1 {
            self.textures[0].clone()
        } else if self.textures.len() == 3 {
            self.textures[1].clone()
        } else {
            self.textures[self.lerp_index(distance)].clone()
        }
    }

    fn texture_size(&self, style: &Identifier, distance: f32) -> (f32, f32) {
        // The style parameter is intentionally unused, matching Java's VanillaWaypoint.
        let _ = style;
        if distance < self.near_distance as f32 {
            (1.0, 1.0)
        } else if distance >= self.far_distance as f32 {
            (0.2, 0.2)
        } else {
            let index = self.lerp_index(distance);
            let midpoint = (self.textures.len() as i32 - 2) / 2;
            if index as i32 <= midpoint {
                (1.0, 1.0)
            } else {
                (0.6, 0.6)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> Identifier {
        Identifier::minecraft("default").unwrap()
    }

    #[test]
    fn vanilla_default_matches_bedrock_distance_bands() {
        let style = VanillaWaypointStyle::vanilla_default();
        assert_eq!(style.texture_path(&id(), 127.9), "ui/locator_bar_dot_0");
        assert_eq!(style.texture_path(&id(), 128.0), "ui/locator_bar_dot_1");
        assert_eq!(style.texture_path(&id(), 230.0), "ui/locator_bar_dot_2");
        assert_eq!(style.texture_path(&id(), 332.0), "ui/locator_bar_dot_3");
        assert_eq!(style.texture_size(&id(), 127.9), (1.0, 1.0));
        assert_eq!(style.texture_size(&id(), 230.0), (0.6, 0.6));
        assert_eq!(style.texture_size(&id(), 332.0), (0.2, 0.2));
    }

    #[test]
    fn rejects_invalid_style_ranges_and_empty_textures() {
        assert!(VanillaWaypointStyle::new(-1, 10, vec!["x".into()]).is_err());
        assert!(VanillaWaypointStyle::new(10, 10, vec!["x".into()]).is_err());
        assert!(VanillaWaypointStyle::new(0, 10, Vec::new()).is_err());
    }
}
