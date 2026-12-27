//! The poses of an entity
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/entity/metadata/Pose.java

/// The order is the one of Java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pose {
    #[default]
    Standing,
    FallFlying,
    Sleeping,
    Swimming,
    SpinAttack,
    Sneaking,
    LongJumping,
    Dying,
    Croaking,
    UsingTongue,
    Sitting,
    Roaring,
    Sniffing,
    Emerging,
    Digging,
    Sliding,
    Shooting,
    Inhaling,
}

impl Pose {
    const VALUES: [Self; 18] = [
        Self::Standing,
        Self::FallFlying,
        Self::Sleeping,
        Self::Swimming,
        Self::SpinAttack,
        Self::Sneaking,
        Self::LongJumping,
        Self::Dying,
        Self::Croaking,
        Self::UsingTongue,
        Self::Sitting,
        Self::Roaring,
        Self::Sniffing,
        Self::Emerging,
        Self::Digging,
        Self::Sliding,
        Self::Shooting,
        Self::Inhaling,
    ];

    pub fn from_id(id: i32) -> Option<Self> {
        Self::VALUES.get(usize::try_from(id).ok()?).copied()
    }
}
