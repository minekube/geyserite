//! Firework explosion shape enumeration
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/FireworkExplosionShape.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/FireworkExplosionShape.java

/// Firework explosion shape
///
/// Ordered and named by Java ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FireworkExplosionShape {
    SmallBall,
    LargeBall,
    Star,
    Creeper,
    Burst,
}

impl FireworkExplosionShape {
    /// Get all shapes in order
    pub fn values() -> &'static [FireworkExplosionShape] {
        &[
            FireworkExplosionShape::SmallBall,
            FireworkExplosionShape::LargeBall,
            FireworkExplosionShape::Star,
            FireworkExplosionShape::Creeper,
            FireworkExplosionShape::Burst,
        ]
    }

    /// Get the shape from a Java identifier (lowercase snake_case name)
    pub fn from_java_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            "small_ball" => Some(FireworkExplosionShape::SmallBall),
            "large_ball" => Some(FireworkExplosionShape::LargeBall),
            "star" => Some(FireworkExplosionShape::Star),
            "creeper" => Some(FireworkExplosionShape::Creeper),
            "burst" => Some(FireworkExplosionShape::Burst),
            _ => None,
        }
    }

    /// Get the Java identifier (lowercase snake_case name)
    pub fn to_java_identifier(&self) -> &'static str {
        match self {
            FireworkExplosionShape::SmallBall => "small_ball",
            FireworkExplosionShape::LargeBall => "large_ball",
            FireworkExplosionShape::Star => "star",
            FireworkExplosionShape::Creeper => "creeper",
            FireworkExplosionShape::Burst => "burst",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_java_identifier() {
        assert_eq!(
            FireworkExplosionShape::from_java_identifier("small_ball"),
            Some(FireworkExplosionShape::SmallBall)
        );
        assert_eq!(
            FireworkExplosionShape::from_java_identifier("large_ball"),
            Some(FireworkExplosionShape::LargeBall)
        );
        assert_eq!(
            FireworkExplosionShape::from_java_identifier("star"),
            Some(FireworkExplosionShape::Star)
        );
        assert_eq!(
            FireworkExplosionShape::from_java_identifier("creeper"),
            Some(FireworkExplosionShape::Creeper)
        );
        assert_eq!(
            FireworkExplosionShape::from_java_identifier("burst"),
            Some(FireworkExplosionShape::Burst)
        );
        assert_eq!(FireworkExplosionShape::from_java_identifier("unknown"), None);
    }

    #[test]
    fn test_to_java_identifier() {
        assert_eq!(FireworkExplosionShape::SmallBall.to_java_identifier(), "small_ball");
        assert_eq!(FireworkExplosionShape::LargeBall.to_java_identifier(), "large_ball");
        assert_eq!(FireworkExplosionShape::Star.to_java_identifier(), "star");
        assert_eq!(FireworkExplosionShape::Creeper.to_java_identifier(), "creeper");
        assert_eq!(FireworkExplosionShape::Burst.to_java_identifier(), "burst");
    }

    #[test]
    fn test_roundtrip() {
        for shape in FireworkExplosionShape::values() {
            let identifier = shape.to_java_identifier();
            assert_eq!(FireworkExplosionShape::from_java_identifier(identifier), Some(*shape));
        }
    }
}
