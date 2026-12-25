//! Client-controlled vehicle simulation.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//!
//! The live Rust entity path uses `CachedEntityWithType` rather than Java's
//! per-species subclasses. `VehicleController` therefore owns the equivalent
//! component for the currently ridden entity in `GeyserSession`, while retaining
//! the Java component split here for the per-vehicle rules.

mod boat_vehicle_component;
mod boostable_vehicle_component;
mod camel_vehicle_component;
mod client_vehicle;
mod happy_ghast_vehicle_component;
mod horse_vehicle_component;
mod nautilus_vehicle_component;
mod vehicle_component;

pub use boat_vehicle_component::BoatVehicleComponent;
pub use boostable_vehicle_component::BoostableVehicleComponent;
pub use camel_vehicle_component::CamelVehicleComponent;
pub use client_vehicle::{ClientVehicle, VehicleKind};
pub use happy_ghast_vehicle_component::HappyGhastVehicleComponent;
pub use horse_vehicle_component::HorseVehicleComponent;
pub use nautilus_vehicle_component::NautilusVehicleComponent;
pub use vehicle_component::{effect_from_java, should_simulate, VehicleAttribute, VehicleComponent, VehicleController, VehicleEffect, VehicleTrait};
