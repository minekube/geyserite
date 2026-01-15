//! Vehicle components
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/vehicle

pub mod happy_ghast_vehicle_component;
// TODO: Port VehicleComponent (1000+ lines) before enabling
// pub mod horse_vehicle_component;
pub mod nautilus_vehicle_component;

pub use happy_ghast_vehicle_component::HappyGhastVehicleComponent;
// pub use horse_vehicle_component::HorseVehicleComponent;
pub use nautilus_vehicle_component::NautilusVehicleComponent;
