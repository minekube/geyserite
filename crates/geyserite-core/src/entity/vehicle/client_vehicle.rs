//! Client vehicle classification and trait surface.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/ClientVehicle.java

use crate::entity::class::vehicle::BoatVariant;
use crate::entity::JavaEntityType;

/// The Java entity classes that implement `ClientVehicle` in Geyser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    Boat,
    Pig,
    Strider,
    Horse,
    Camel,
    Nautilus,
    HappyGhast,
}

impl VehicleKind {
    /// Classify a live entity from its canonical Java type. This intentionally
    /// does not classify llamas: Java's `AbstractHorseEntity` input code excludes
    /// them from client prediction.
    pub fn from_java_type(kind: JavaEntityType) -> Option<Self> {
        use JavaEntityType as T;
        Some(match kind {
            T::Pig => Self::Pig,
            T::Strider => Self::Strider,
            T::Horse | T::Donkey | T::Mule | T::SkeletonHorse | T::ZombieHorse | T::Llama | T::TraderLlama => Self::Horse,
            T::Camel | T::CamelHusk => Self::Camel,
            T::Nautilus | T::ZombieNautilus => Self::Nautilus,
            T::HappyGhast => Self::HappyGhast,
            _ if BoatVariant::of(kind).is_some() => Self::Boat,
            _ => return None,
        })
    }

    pub fn is_horse_family(self) -> bool {
        matches!(self, Self::Horse | Self::Camel | Self::Nautilus)
    }
}

/// Rust equivalent of Java's `ClientVehicle` contract. The session controller
/// implements this for the generic live entity representation.
pub trait ClientVehicle {
    fn vehicle_kind(&self) -> VehicleKind;

    fn can_walk_on_lava(&self) -> bool {
        matches!(self.vehicle_kind(), VehicleKind::Strider)
    }

    fn can_climb(&self) -> bool {
        !matches!(self.vehicle_kind(), VehicleKind::Camel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_only_java_client_vehicle_types() {
        assert_eq!(VehicleKind::from_java_type(JavaEntityType::BambooRaft), Some(VehicleKind::Boat));
        assert_eq!(VehicleKind::from_java_type(JavaEntityType::Strider), Some(VehicleKind::Strider));
        assert_eq!(VehicleKind::from_java_type(JavaEntityType::Llama), Some(VehicleKind::Horse));
        assert_eq!(VehicleKind::from_java_type(JavaEntityType::Zombie), None);
    }
}
