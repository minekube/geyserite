//! What happens to a block when a piston moves it
//!
//! Ported from: org/geysermc/geyser/level/physics/PistonBehavior.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/PistonBehavior.java

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PistonBehavior {
    #[default]
    PushPull,
    /// Can only be pushed, not pulled
    Push,
    /// Breaks when a piston pushes it
    Popped,
    Immoveable,
    IgnoreEntity,
}

impl PistonBehavior {
    /// Unknown names are `PushPull`
    ///
    /// Ported from: `PistonBehavior.getByName`
    pub fn by_name(name: &str) -> Self {
        match name.to_uppercase().as_str() {
            "PUSH" => Self::Push,
            "POPPED" => Self::Popped,
            "IMMOVEABLE" => Self::Immoveable,
            "IGNORE_ENTITY" => Self::IgnoreEntity,
            _ => Self::PushPull,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_in_any_case() {
        assert_eq!(PistonBehavior::by_name("push"), PistonBehavior::Push);
        assert_eq!(PistonBehavior::by_name("Popped"), PistonBehavior::Popped);
        assert_eq!(PistonBehavior::by_name("IMMOVEABLE"), PistonBehavior::Immoveable);
        assert_eq!(PistonBehavior::by_name("ignore_entity"), PistonBehavior::IgnoreEntity);
        assert_eq!(PistonBehavior::by_name("PUSH_PULL"), PistonBehavior::PushPull);
        assert_eq!(PistonBehavior::by_name("block"), PistonBehavior::PushPull);
    }
}
