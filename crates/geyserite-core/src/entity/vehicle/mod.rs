//! Vehicle components
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/vehicle
//!
//! Water floating fix (c1974f029): Vehicle components now support floating on water
//! via `can_float_while_ridden()` and `get_eye_height()` methods. The base VehicleComponent
//! has a `scale` field and `waterMovement` uses the height parameter to apply upward motion
//! when `canFloatWhileRidden() && height > threshold`.
//!
//! **Architecture status (verified 2026-08-20): this module is not wired into the live
//! entity/spawn/tick path.** No live entity type implements `ClientVehicle`, nothing
//! outside this directory constructs a `VehicleComponent`, and the live boat/minecart
//! implementation (`entity::boat_entity`, `entity::minecart_entities`) does not use it -
//! it relies on Bedrock's own client-side buoyancy simulation and forwards the Bedrock
//! client's self-reported vehicle position straight to the Java server instead of running
//! Java-equivalent physics. See the doc comment on
//! `client_vehicle::VehicleComponentBase::can_float_while_ridden()` for full evidence and
//! what would be required to make this module live.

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
