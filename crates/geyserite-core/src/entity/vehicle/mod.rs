//! Vehicle components
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/vehicle
//!
//! Water floating fix (c1974f029): Vehicle components now support floating on water
//! via `can_float_while_ridden()` and `get_eye_height()` methods. The base VehicleComponent
//! has a `scale` field and `waterMovement` uses the height parameter to apply upward motion
//! when `canFloatWhileRidden() && height > threshold`.

pub mod boat_vehicle_component;
pub mod boostable_vehicle_component;
pub mod camel_vehicle_component;
pub mod client_vehicle;
pub mod happy_ghast_vehicle_component;
pub mod horse_vehicle_component;
pub mod nautilus_vehicle_component;
pub mod vehicle_component;

pub use boat_vehicle_component::{BoatStatus, BoatVehicleComponent};
pub use boostable_vehicle_component::BoostableVehicleComponent;
pub use camel_vehicle_component::{CamelDismountResult, CamelTickResult, CamelVehicleComponent};
pub use client_vehicle::{ClientVehicle, VehicleComponentBase};
pub use happy_ghast_vehicle_component::{
    HappyGhastVehicleComponent, PlayerMetadataUpdate, VehicleTickResult,
};
pub use horse_vehicle_component::HorseVehicleComponent;
pub use nautilus_vehicle_component::{
    NautilusFlagUpdate, NautilusInputResult, NautilusTickResult, NautilusVehicleComponent,
};
pub use vehicle_component::{FluidHeightPair, VehicleComponent, VehicleContext};
