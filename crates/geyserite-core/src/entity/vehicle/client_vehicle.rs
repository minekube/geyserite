//! Client vehicle interface
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/ClientVehicle.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/ClientVehicle.java

use bedrock_protocol_rs::types::{Vector2f, Vector3f};

use super::vehicle_component::VehicleComponent;

/// Interface for entities that can be ridden and controlled by the client.
///
/// This trait provides the common functionality needed for client-side
/// vehicle physics simulation. Entities implementing this trait can be
/// steered by the Bedrock client.
pub trait ClientVehicle {
    /// Get the vehicle component for this entity.
    ///
    /// Returns a reference to the VehicleComponent that handles
    /// the physics simulation.
    fn vehicle_component(&self) -> Option<&VehicleComponent>;

    /// Get a mutable reference to the vehicle component.
    fn vehicle_component_mut(&mut self) -> Option<&mut VehicleComponent>;

    /// Get the movement input for this vehicle.
    ///
    /// Converts 2D directional input (forward/strafe) to 3D movement vector.
    /// MojMap: LivingEntity#getRiddenInput
    ///
    /// # Arguments
    /// * `input` - The 2D input vector (x = strafe, y = forward)
    ///
    /// # Returns
    /// A 3D movement vector
    fn get_ridden_input(&self, input: Vector2f) -> Vector3f;

    /// Get the vehicle's movement speed.
    ///
    /// MojMap: LivingEntity#getRiddenSpeed
    fn get_vehicle_speed(&self) -> f32;

    /// Check if this vehicle is client-controlled.
    ///
    /// MojMap: Mob#getControllingPassenger
    ///
    /// Returns true if the local player is the controlling passenger.
    fn is_client_controlled(&self) -> bool;

    /// Check if this vehicle can walk on lava.
    ///
    /// Default: false
    fn can_walk_on_lava(&self) -> bool {
        false
    }

    /// Check if this vehicle can climb blocks.
    ///
    /// Default: true
    fn can_climb(&self) -> bool {
        true
    }
}

/// Base trait for vehicle component implementations.
///
/// This trait defines the common interface for vehicle components
/// that handle physics simulation. It provides defaults that match
/// the Java VehicleComponent class defaults.
pub trait VehicleComponentBase {
    /// Get the movement speed attribute value.
    fn movement_speed(&self) -> f32;

    /// Check if this vehicle can float while being ridden.
    ///
    /// When true, the vehicle will apply upward motion when submerged
    /// past a certain depth, allowing it to float on water/lava.
    ///
    /// Default: false (matches Java VehicleComponent.canFloatWhileRidden())
    ///
    /// Architecture note (verified 2026-08-20): this whole `entity::vehicle`
    /// module - `ClientVehicle`, `VehicleComponentBase`, and every
    /// `*VehicleComponent` type in this directory - is **not wired into the
    /// live entity/spawn/tick path**. It is not dead in the sense of being
    /// unused-but-compiled-out: it compiles and has unit tests, but nothing
    /// outside `entity/vehicle/` constructs a `VehicleComponent`, and no live
    /// entity type implements `ClientVehicle`:
    ///   - `grep -rn "impl ClientVehicle" crates/` -> zero results.
    ///   - `grep -rn "VehicleComponent::new\|VehicleComponent {" crates/geyserite-core/src/`
    ///     outside this directory -> zero results.
    ///   - `crates/geyserite-core/src/entity/base.rs`'s `is_client_controlled_vehicle()`
    ///     and `should_lerp()` trait defaults document "vehicle entities should
    ///     override this", but grepping for overrides
    ///     (`grep -rn "fn should_lerp\|is_client_controlled_vehicle" crates/geyserite-core/src/entity/*.rs`)
    ///     shows only `player.rs` and `shulker.rs` override `should_lerp()` -
    ///     no vehicle entity overrides either method.
    ///
    /// The live boat/minecart implementation
    /// (`crates/geyserite-core/src/entity/boat_entity.rs`,
    /// `crates/geyserite-core/src/entity/minecart_entities.rs`) takes a
    /// completely different, simpler approach than upstream Java: it never
    /// simulates Java vehicle physics at all. It relies on Bedrock's own
    /// client-side buoyancy component (see `BUOYANCY_DATA` in
    /// `boat_entity.rs`) for visuals, and
    /// `translator/protocol/bedrock/player_auth_input.rs` forwards the
    /// Bedrock client's self-reported `predicted_vehicle` position/rotation
    /// straight through to the Java server via `session.send_vehicle_move()`
    /// - it does not run any Java-equivalent physics to compute what
    /// position *should* be reported, which is what upstream Java Geyser's
    /// `ClientVehicle`/`VehicleComponent.tickVehicle()`/`fluidMovement()`/
    /// `travel()` do (see
    /// `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/entity/vehicle/VehicleComponent.java`
    /// and `.../entity/type/BoatEntity.java`, which `implements ClientVehicle`
    /// directly - there is no separate Java implementation to compare against).
    ///
    /// So this module is best understood as a partial, standalone port of
    /// Java's vehicle-physics classes (like the entity OOP hierarchy found
    /// disconnected in earlier work) that was never hooked up to an
    /// equivalent Rust tick loop, rather than "one missing piece" blocking an
    /// otherwise-live feature. Finishing `fluidMovement()`/`travel()` here
    /// would be necessary but not sufficient - it would also require: (1)
    /// implementing `ClientVehicle` for `BoatEntity`/minecart entities/horse
    /// family entities, (2) wiring `is_client_controlled_vehicle()` and
    /// `should_lerp()` overrides into those types, and (3) replacing (or
    /// reconciling with) the existing `predicted_vehicle` passthrough in
    /// `player_auth_input.rs` so Java-equivalent physics actually drive what
    /// gets sent to the Java server. That is a substantially larger,
    /// cross-cutting change than porting one tick loop, so it is
    /// intentionally left undone here rather than force-wired as a narrow
    /// fix. `get_fluid_gravity()` in `vehicle_component.rs` is a related
    /// already-ported helper that is likewise unused until this is tackled.
    fn can_float_while_ridden(&self) -> bool {
        false
    }

    /// Get the eye height for fluid depth calculations.
    ///
    /// Used to determine how deep the vehicle is submerged for
    /// floating calculations.
    ///
    /// Default: 0 (matches Java VehicleComponent.getEyeHeight())
    fn get_eye_height(&self) -> f32 {
        0.0
    }

    /// Get the current scale factor.
    ///
    /// Affects bounding box calculations and fluid depth thresholds.
    fn scale(&self) -> f32 {
        1.0
    }

    /// Set the scale factor.
    fn set_scale(&mut self, scale: f32);

    /// Called every tick while the vehicle is being ridden.
    ///
    /// Subclasses override this to implement vehicle-specific behavior.
    fn tick(&mut self) {
        // Default implementation does nothing
    }
}
