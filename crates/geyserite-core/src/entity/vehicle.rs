//! Vehicle entity types (boats, minecarts)
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/BoatEntity.java
//! - org/geysermc/geyser/entity/type/MinecartEntity.java
//!
//! Links:
//! - https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/BoatEntity.java
//! - https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/MinecartEntity.java
//!
//! Handles rideable vehicle entities. Boats use special buoyancy data for water
//! physics, and minecarts can display custom blocks.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::throwable::Tickable;
use crate::session::GeyserSession;

/// Boat variant types (wood types)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BoatVariant {
    Oak = 0,
    Spruce = 1,
    Birch = 2,
    Jungle = 3,
    Acacia = 4,
    DarkOak = 5,
    Mangrove = 6,
    Bamboo = 7,
    Cherry = 8,
    PaleOak = 9,
}

impl BoatVariant {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => BoatVariant::Oak,
            1 => BoatVariant::Spruce,
            2 => BoatVariant::Birch,
            3 => BoatVariant::Jungle,
            4 => BoatVariant::Acacia,
            5 => BoatVariant::DarkOak,
            6 => BoatVariant::Mangrove,
            7 => BoatVariant::Bamboo,
            8 => BoatVariant::Cherry,
            9 => BoatVariant::PaleOak,
            _ => BoatVariant::Oak,
        }
    }
}

/// Boat entity
///
/// Boats require special buoyancy data to work properly in water.
/// They also track paddling state for the rowing animation.
pub struct BoatEntity {
    /// Base entity data
    base: EntityBase,

    /// Whether this is a chest boat
    is_chest_boat: bool,

    /// Wood variant (affects appearance)
    variant: BoatVariant,

    /// Is paddling on the left side
    is_paddling_left: RwLock<bool>,

    /// Is paddling on the right side
    is_paddling_right: RwLock<bool>,

    /// Paddle time left (animation progress)
    paddle_time_left: RwLock<f32>,

    /// Paddle time right (animation progress)
    paddle_time_right: RwLock<f32>,

    /// Leash holder entity ID (-1 = no leash)
    leash_holder_id: RwLock<i64>,

    /// Tick counter for animation updates (every other tick)
    do_tick: RwLock<bool>,
}

impl BoatEntity {
    /// Entity offset for boats
    pub const OFFSET: f32 = 0.35;

    /// Rowing animation speed
    const ROWING_SPEED: f32 = 0.04;

    /// Buoyancy data for water physics
    /// Taken from BDS 1.16.200, with simulate_waves disabled since Java doesn't bob
    const BUOYANCY_DATA: &'static str = r#"{"apply_gravity":true,"base_buoyancy":1.0,"big_wave_probability":0.02999999932944775,"big_wave_speed":10.0,"drag_down_on_buoyancy_removed":0.0,"liquid_blocks":["minecraft:water","minecraft:flowing_water"],"simulate_waves":false}"#;

    /// Create a new boat entity
    pub fn new(geyser_id: u64, variant: BoatVariant, is_chest_boat: bool) -> Self {
        let base = EntityBase::new(geyser_id);
        // Boats need to be collidable so players can stand on them
        base.set_flag(EntityFlag::HasCollision, true);

        Self {
            base,
            is_chest_boat,
            variant,
            is_paddling_left: RwLock::new(false),
            is_paddling_right: RwLock::new(false),
            paddle_time_left: RwLock::new(0.0),
            paddle_time_right: RwLock::new(0.0),
            leash_holder_id: RwLock::new(-1),
            do_tick: RwLock::new(false),
        }
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        variant: BoatVariant,
        is_chest_boat: bool,
        position: Vec3f,
        yaw: f32,
    ) -> Self {
        let entity = Self::new(geyser_id, variant, is_chest_boat);
        entity.base.set_position(Vec3f::new(
            position.x,
            position.y + Self::OFFSET,
            position.z,
        ));
        // Boats have 90 degree rotation offset
        entity.base.set_yaw(yaw + 90.0);
        entity.base.set_head_yaw(yaw + 90.0);
        entity
    }

    /// Get the boat variant
    pub fn variant(&self) -> BoatVariant {
        self.variant
    }

    /// Check if this is a chest boat
    pub fn is_chest_boat(&self) -> bool {
        self.is_chest_boat
    }

    /// Set paddling left state from Java metadata
    pub fn set_paddling_left(&self, paddling: bool) {
        *self.is_paddling_left.write() = paddling;
        if !paddling {
            *self.paddle_time_left.write() = 0.0;
        }
    }

    /// Set paddling right state from Java metadata
    pub fn set_paddling_right(&self, paddling: bool) {
        *self.is_paddling_right.write() = paddling;
        if !paddling {
            *self.paddle_time_right.write() = 0.0;
        }
    }

    /// Set leash holder entity ID
    pub fn set_leash_holder(&self, bedrock_id: i64) {
        *self.leash_holder_id.write() = bedrock_id;
    }

    /// Spawn the boat entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{AddEntityPacket, EntityProperties};
        use bedrock_protocol_rs::types::EntityDataValue;

        let pos = self.base.position();
        let motion = self.base.motion();

        let identifier = if self.is_chest_boat {
            "minecraft:chest_boat"
        } else {
            "minecraft:boat"
        };

        // Build metadata with boat-specific data
        let mut metadata = self.base.build_entity_data();

        // VARIANT (id=2) - boat wood type
        metadata.entries.insert(2, EntityDataValue::Int(self.variant as i32));

        // IS_BUOYANT (id=108) - required for water physics
        metadata.entries.insert(108, EntityDataValue::Byte(1));

        // BUOYANCY_DATA (id=109) - buoyancy configuration
        metadata
            .entries
            .insert(109, EntityDataValue::String(Self::BUOYANCY_DATA.to_string()));

        // ROW_TIME_LEFT (id=110) - paddle animation
        metadata.entries.insert(110, EntityDataValue::Float(0.0));

        // ROW_TIME_RIGHT (id=111) - paddle animation
        metadata.entries.insert(111, EntityDataValue::Float(0.0));

        let packet = AddEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
            runtime_entity_id: self.base.geyser_id(),
            identifier: identifier.to_string(),
            entity_type: 0,
            position: (pos.x, pos.y, pos.z),
            motion: (motion.x, motion.y, motion.z),
            rotation: (self.base.pitch(), self.base.yaw()),
            head_rotation: self.base.head_yaw(),
            body_rotation: self.base.yaw(),
            attributes: Vec::new(),
            metadata,
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
        };

        session.send_packet(&packet);
        self.base.set_valid(true);

        tracing::trace!(
            "Spawned {} {} at ({}, {}, {})",
            if self.is_chest_boat { "chest boat" } else { "boat" },
            self.base.geyser_id(),
            pos.x,
            pos.y,
            pos.z
        );
    }

    /// Despawn the boat entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::RemoveEntityPacket;

        let packet = RemoveEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
        };
        session.send_packet(&packet);
        self.base.set_valid(false);
    }

    /// Move the boat without Java adjustments
    pub fn move_absolute_without_adjustments(
        &self,
        session: &GeyserSession,
        position: Vec3f,
        yaw: f32,
        on_ground: bool,
        teleported: bool,
    ) {
        use bedrock_protocol_rs::packet::{MoveEntityAbsolutePacket, Vector3f};

        self.base.set_position(position);
        self.base.set_yaw(yaw);
        self.base.set_head_yaw(yaw);
        self.base.set_on_ground(on_ground);

        let packet = MoveEntityAbsolutePacket {
            runtime_entity_id: self.base.geyser_id(),
            position: Vector3f::new(position.x, position.y, position.z),
            rotation: Vector3f::new(0.0, yaw, yaw), // (pitch, yaw, head_yaw)
            on_ground,
            teleported,
            force_move: false,
        };

        session.send_packet(&packet);
    }
}

impl Tickable for BoatEntity {
    fn tick(&self, session: &GeyserSession) {
        // Check if the player is riding this boat and send paddle packet to Java
        // This is done every tick for proper input synchronization (Java 1.21.3 behavior)
        // We check if the player entity's passengers include this boat, or use the vehicle tracking
        let is_riding_this = session
            .entity_cache()
            .read()
            .player_vehicle_geyser_id()
            .map(|id| id == self.base.geyser_id())
            .unwrap_or(false);

        if is_riding_this {
            // Send paddle boat packet to Java server
            session.send_paddle_boat(session.steering_left(), session.steering_right());

            // If in client-predicted vehicle mode, we don't need to update rowing animations
            // (the client handles the animation locally)
            if session.in_client_predicted_vehicle() {
                return;
            }
        }

        // Toggle tick (every other tick)
        let mut do_tick = self.do_tick.write();
        *do_tick = !*do_tick;

        if !*do_tick {
            return;
        }
        drop(do_tick);

        // Update paddle times if paddling
        let is_paddling_left = *self.is_paddling_left.read();
        let is_paddling_right = *self.is_paddling_right.read();

        if !is_paddling_left && !is_paddling_right {
            return;
        }

        let mut needs_update = false;

        if is_paddling_left {
            let mut paddle_time = self.paddle_time_left.write();
            *paddle_time += Self::ROWING_SPEED;
            needs_update = true;
        }

        if is_paddling_right {
            let mut paddle_time = self.paddle_time_right.write();
            *paddle_time += Self::ROWING_SPEED;
            needs_update = true;
        }

        // Send metadata update if paddle times changed
        if needs_update {
            use bedrock_protocol_rs::packet::SetEntityDataPacket;
            use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};

            let mut metadata = EntityDataMap::new();
            metadata
                .entries
                .insert(110, EntityDataValue::Float(*self.paddle_time_left.read()));
            metadata
                .entries
                .insert(111, EntityDataValue::Float(*self.paddle_time_right.read()));

            let packet = SetEntityDataPacket::new(self.base.geyser_id()).with_metadata(metadata);
            session.send_packet(&packet);
        }
    }
}

impl Entity for BoatEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        if self.is_chest_boat {
            "minecraft:chest_boat"
        } else {
            "minecraft:boat"
        }
    }
}

/// Minecart entity
///
/// Minecarts can display custom blocks inside them and have special
/// lerp interpolation for smooth movement on rails.
pub struct MinecartEntity {
    /// Base entity data
    base: EntityBase,

    /// Minecart variant type
    minecart_type: MinecartType,

    /// Custom display block runtime ID (0 = none)
    custom_block: RwLock<i32>,

    /// Custom block Y offset
    custom_block_offset: RwLock<i32>,

    // Lerp interpolation fields (based on Java NewMinecartBehavior)
    /// Incoming lerp steps from MoveMinecart packets
    lerp_steps: RwLock<Vec<MinecartStep>>,

    /// Current lerp steps being processed
    current_lerp_steps: RwLock<Vec<MinecartStep>>,

    /// Last completed step (used as reference for interpolation)
    last_completed_step: RwLock<MinecartStep>,

    /// Total weight of current lerp steps
    current_steps_total_weight: RwLock<f32>,

    /// Delay counter for lerp processing
    lerp_delay: RwLock<i32>,
}

/// A lerp step for smooth minecart movement
/// Re-exported from protocol crate for convenience
pub use geyserite_protocol_java::packets::MinecartStep;

/// Minecart types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinecartType {
    Rideable,
    Chest,
    Furnace,
    TntMinecart,
    Spawner,
    Hopper,
    CommandBlock,
}

impl MinecartEntity {
    /// Entity offset for minecarts
    pub const OFFSET: f32 = 0.35;

    /// Number of ticks to lerp position/rotation over
    const POS_ROT_LERP_TICKS: i32 = 3;

    /// Create a new minecart entity
    pub fn new(geyser_id: u64, minecart_type: MinecartType) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            minecart_type,
            custom_block: RwLock::new(0),
            custom_block_offset: RwLock::new(6), // Default offset
            lerp_steps: RwLock::new(Vec::new()),
            current_lerp_steps: RwLock::new(Vec::new()),
            last_completed_step: RwLock::new(MinecartStep::default()),
            current_steps_total_weight: RwLock::new(0.0),
            lerp_delay: RwLock::new(0),
        }
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        minecart_type: MinecartType,
        position: Vec3f,
    ) -> Self {
        let entity = Self::new(geyser_id, minecart_type);
        entity.base.set_position(Vec3f::new(
            position.x,
            position.y + Self::OFFSET,
            position.z,
        ));
        entity
    }

    /// Get minecart type
    pub fn minecart_type(&self) -> MinecartType {
        self.minecart_type
    }

    /// Set custom block from Java metadata (block state ID)
    pub fn set_custom_block(&self, block_state: i32) {
        *self.custom_block.write() = block_state;
    }

    /// Set custom block offset from Java metadata
    pub fn set_custom_block_offset(&self, offset: i32) {
        *self.custom_block_offset.write() = offset;
    }

    /// Spawn the minecart entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{AddEntityPacket, EntityProperties};
        use bedrock_protocol_rs::types::EntityDataValue;

        let pos = self.base.position();
        let motion = self.base.motion();

        let identifier = match self.minecart_type {
            MinecartType::Rideable => "minecraft:minecart",
            MinecartType::Chest => "minecraft:chest_minecart",
            MinecartType::Furnace => "minecraft:furnace_minecart",
            MinecartType::TntMinecart => "minecraft:tnt_minecart",
            MinecartType::Spawner => "minecraft:spawner_minecart",
            MinecartType::Hopper => "minecraft:hopper_minecart",
            MinecartType::CommandBlock => "minecraft:command_block_minecart",
        };

        // Build metadata with minecart-specific data
        let mut metadata = self.base.build_entity_data();

        let custom_block = *self.custom_block.read();
        if custom_block != 0 {
            use crate::registry::BlockRegistries;

            // CUSTOM_DISPLAY (id=77) - whether to show custom block
            metadata.entries.insert(77, EntityDataValue::Byte(1));

            // DISPLAY_BLOCK_STATE (id=78) - the block to display
            // Convert Java block state to Bedrock runtime ID
            let bedrock_block_id = BlockRegistries::get_default_mappings()
                .map(|m| m.get_bedrock_block_id(custom_block))
                .unwrap_or(custom_block);
            metadata.entries.insert(78, EntityDataValue::Int(bedrock_block_id));

            // DISPLAY_OFFSET (id=79) - Y offset for the block
            metadata
                .entries
                .insert(79, EntityDataValue::Int(*self.custom_block_offset.read()));
        }

        let packet = AddEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
            runtime_entity_id: self.base.geyser_id(),
            identifier: identifier.to_string(),
            entity_type: 0,
            position: (pos.x, pos.y, pos.z),
            motion: (motion.x, motion.y, motion.z),
            rotation: (0.0, self.base.yaw()), // Minecarts don't use pitch
            head_rotation: 0.0,
            body_rotation: self.base.yaw(),
            attributes: Vec::new(),
            metadata,
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
        };

        session.send_packet(&packet);
        self.base.set_valid(true);

        tracing::trace!(
            "Spawned {:?} {} at ({}, {}, {})",
            self.minecart_type,
            self.base.geyser_id(),
            pos.x,
            pos.y,
            pos.z
        );
    }

    /// Despawn the minecart entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::RemoveEntityPacket;

        let packet = RemoveEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
        };
        session.send_packet(&packet);
        self.base.set_valid(false);
    }

    // -------------------------------------------------------------------------
    // Lerp Step Handling (based on Java NewMinecartBehavior)
    // -------------------------------------------------------------------------

    /// Handle incoming MoveMinecart packet by storing the lerp steps
    ///
    /// Based on Java's MinecartEntity.handleMinecartMovePacket()
    pub fn handle_minecart_move_packet(&self, steps: Vec<MinecartStep>) {
        self.lerp_steps.write().extend(steps);
    }

    /// Check if the minecart is currently lerping
    pub fn is_lerping(&self) -> bool {
        !self.current_lerp_steps.read().is_empty()
    }

    /// Update the completed step reference point
    fn update_completed_step(&self) {
        let pos = self.base.position();
        let motion = self.base.motion();
        let yaw = self.base.yaw();
        let pitch = self.base.pitch();

        *self.last_completed_step.write() = MinecartStep {
            x: pos.x as f64,
            y: pos.y as f64,
            z: pos.z as f64,
            mov_x: motion.x as f64,
            mov_y: motion.y as f64,
            mov_z: motion.z as f64,
            y_rot: yaw,
            x_rot: pitch,
            weight: 0.0,
        };
    }

    /// Linear interpolation between two values
    fn lerp(delta: f64, start: f64, end: f64) -> f64 {
        start + delta * (end - start)
    }

    /// Wrap degrees to -180..180 range
    fn wrap_degrees(degrees: f32) -> f32 {
        let mut d = degrees % 360.0;
        if d >= 180.0 {
            d -= 360.0;
        }
        if d < -180.0 {
            d += 360.0;
        }
        d
    }

    /// Linear interpolation for rotation with degree wrapping
    fn lerp_rotation(delta: f32, start: f32, end: f32) -> f32 {
        start + delta * Self::wrap_degrees(end - start)
    }
}

impl Tickable for MinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        // All minecart lerp code is based on Java's NewMinecartBehavior class

        // Decrement lerp delay
        {
            let mut delay = self.lerp_delay.write();
            *delay -= 1;

            if *delay <= 0 {
                // Update reference point
                self.update_completed_step();

                // Move pending steps to current
                let mut current = self.current_lerp_steps.write();
                current.clear();

                let mut pending = self.lerp_steps.write();
                if !pending.is_empty() {
                    current.extend(pending.drain(..));

                    // Calculate total weight
                    let total_weight: f32 = current.iter().map(|s| s.weight).sum();
                    *self.current_steps_total_weight.write() = total_weight;

                    // Set lerp delay based on weight
                    *delay = if total_weight == 0.0 {
                        0
                    } else {
                        Self::POS_ROT_LERP_TICKS
                    };
                }
            }
        }

        // Process lerp if we have steps
        if self.is_lerping() {
            let delay = *self.lerp_delay.read();
            let total_weight = *self.current_steps_total_weight.read();
            let current_steps = self.current_lerp_steps.read();
            let last_step = self.last_completed_step.read();

            // Calculate progress through lerp (0.0 to 1.0)
            let progress = ((Self::POS_ROT_LERP_TICKS - delay) as f32 + 1.0)
                / Self::POS_ROT_LERP_TICKS as f32;

            // Find the current step based on weight
            let mut accumulated_weight = 0.0f32;
            let mut step_delta = 1.0f32;
            let mut step_index = 0;

            for (i, step) in current_steps.iter().enumerate() {
                if step.weight <= 0.0 {
                    continue;
                }
                accumulated_weight += step.weight;
                if accumulated_weight >= total_weight * progress {
                    let prev_weight = accumulated_weight - step.weight;
                    step_delta = (progress * total_weight - prev_weight) / step.weight;
                    step_index = i;
                    break;
                }
            }

            if step_index >= current_steps.len() {
                step_index = current_steps.len().saturating_sub(1);
            }

            let current_step = &current_steps[step_index];
            let previous_step = if step_index > 0 {
                &current_steps[step_index - 1]
            } else {
                &*last_step
            };

            // Interpolate position
            let x = Self::lerp(step_delta as f64, previous_step.x, current_step.x);
            let y = Self::lerp(step_delta as f64, previous_step.y, current_step.y);
            let z = Self::lerp(step_delta as f64, previous_step.z, current_step.z);

            // Interpolate motion
            let mov_x = Self::lerp(step_delta as f64, previous_step.mov_x, current_step.mov_x);
            let mov_y = Self::lerp(step_delta as f64, previous_step.mov_y, current_step.mov_y);
            let mov_z = Self::lerp(step_delta as f64, previous_step.mov_z, current_step.mov_z);

            // Interpolate rotation
            let yaw = Self::lerp_rotation(step_delta, previous_step.y_rot, current_step.y_rot);
            let pitch = Self::lerp_rotation(step_delta, previous_step.x_rot, current_step.x_rot);

            drop(current_steps);
            drop(last_step);

            // Update entity state
            self.base.set_position(Vec3f::new(x as f32, y as f32 + Self::OFFSET, z as f32));
            self.base.set_motion(Vec3f::new(mov_x as f32, mov_y as f32, mov_z as f32));
            self.base.set_yaw(180.0 - yaw);
            self.base.set_pitch(pitch);

            // Send movement packet to Bedrock
            use bedrock_protocol_rs::packet::{MoveEntityAbsolutePacket, SetEntityMotionPacket};

            let move_packet = MoveEntityAbsolutePacket {
                runtime_entity_id: self.base.geyser_id(),
                position: bedrock_protocol_rs::packet::Vector3f::new(
                    x as f32,
                    y as f32 + Self::OFFSET,
                    z as f32,
                ),
                rotation: bedrock_protocol_rs::packet::Vector3f::new(
                    pitch,
                    180.0 - yaw,
                    0.0, // head yaw
                ),
                on_ground: true,
                teleported: false,
                force_move: false,
            };

            let motion_packet = SetEntityMotionPacket {
                runtime_entity_id: self.base.geyser_id(),
                motion: bedrock_protocol_rs::packet::Vector3f::new(mov_x as f32, mov_y as f32, mov_z as f32),
                tick: 0,
            };

            session.send_packet(&move_packet);
            session.send_packet(&motion_packet);
        }
    }
}

impl Entity for MinecartEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        match self.minecart_type {
            MinecartType::Rideable => "minecraft:minecart",
            MinecartType::Chest => "minecraft:chest_minecart",
            MinecartType::Furnace => "minecraft:furnace_minecart",
            MinecartType::TntMinecart => "minecraft:tnt_minecart",
            MinecartType::Spawner => "minecraft:spawner_minecart",
            MinecartType::Hopper => "minecraft:hopper_minecart",
            MinecartType::CommandBlock => "minecraft:command_block_minecart",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boat_variant() {
        assert_eq!(BoatVariant::from_id(0), BoatVariant::Oak);
        assert_eq!(BoatVariant::from_id(5), BoatVariant::DarkOak);
        assert_eq!(BoatVariant::from_id(8), BoatVariant::Cherry);
        assert_eq!(BoatVariant::from_id(100), BoatVariant::Oak); // Default
    }

    #[test]
    fn test_boat_creation() {
        let boat = BoatEntity::new(123, BoatVariant::Birch, false);
        assert_eq!(boat.geyser_id(), 123);
        assert_eq!(boat.variant(), BoatVariant::Birch);
        assert!(!boat.is_chest_boat());
        assert_eq!(boat.bedrock_entity_type(), "minecraft:boat");
    }

    #[test]
    fn test_chest_boat() {
        let boat = BoatEntity::new(456, BoatVariant::Oak, true);
        assert!(boat.is_chest_boat());
        assert_eq!(boat.bedrock_entity_type(), "minecraft:chest_boat");
    }

    #[test]
    fn test_minecart_types() {
        let rideable = MinecartEntity::new(1, MinecartType::Rideable);
        assert_eq!(rideable.bedrock_entity_type(), "minecraft:minecart");

        let chest = MinecartEntity::new(2, MinecartType::Chest);
        assert_eq!(chest.bedrock_entity_type(), "minecraft:chest_minecart");

        let tnt = MinecartEntity::new(3, MinecartType::TntMinecart);
        assert_eq!(tnt.bedrock_entity_type(), "minecraft:tnt_minecart");
    }

    #[test]
    fn test_minecart_custom_block() {
        let minecart = MinecartEntity::new(1, MinecartType::Rideable);
        assert_eq!(*minecart.custom_block.read(), 0);

        minecart.set_custom_block(123);
        assert_eq!(*minecart.custom_block.read(), 123);
    }

    #[test]
    fn test_boat_paddling() {
        let boat = BoatEntity::new(1, BoatVariant::Oak, false);

        boat.set_paddling_left(true);
        assert!(*boat.is_paddling_left.read());
        assert_eq!(*boat.paddle_time_left.read(), 0.0);

        boat.set_paddling_left(false);
        assert!(!*boat.is_paddling_left.read());
        assert_eq!(*boat.paddle_time_left.read(), 0.0);
    }
}
