//! Minecart entity types
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/MinecartEntity.java
//! - org/geysermc/geyser/entity/type/FurnaceMinecartEntity.java
//! - org/geysermc/geyser/entity/type/CommandBlockMinecartEntity.java
//! - org/geysermc/geyser/entity/type/SpawnerMinecartEntity.java
//! - org/geysermc/geyser/entity/type/ChestBoatEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, Vec3f};
use super::throwable::Tickable;
use crate::session::GeyserSession;

/// Default Y offset for minecart entities
const MINECART_OFFSET: f32 = 0.35;

/// Minecart type enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum MinecartType {
    /// Regular rideable minecart
    #[default]
    Rideable = 0,
    /// Minecart with chest
    Chest = 1,
    /// Minecart with furnace (powered)
    Furnace = 2,
    /// Minecart with TNT
    Tnt = 3,
    /// Minecart with spawner
    Spawner = 4,
    /// Minecart with hopper
    Hopper = 5,
    /// Minecart with command block
    CommandBlock = 6,
}

impl MinecartType {
    /// Get from ordinal value
    pub fn from_ordinal(ordinal: u8) -> Self {
        match ordinal {
            0 => MinecartType::Rideable,
            1 => MinecartType::Chest,
            2 => MinecartType::Furnace,
            3 => MinecartType::Tnt,
            4 => MinecartType::Spawner,
            5 => MinecartType::Hopper,
            6 => MinecartType::CommandBlock,
            _ => MinecartType::Rideable,
        }
    }

    /// Get ordinal value
    pub fn ordinal(self) -> u8 {
        self as u8
    }

    /// Get the Bedrock entity type string
    pub fn bedrock_entity_type(self) -> &'static str {
        match self {
            MinecartType::Rideable => "minecraft:minecart",
            MinecartType::Chest => "minecraft:chest_minecart",
            MinecartType::Furnace => "minecraft:minecart", // Furnace minecart uses regular minecart with custom block
            MinecartType::Tnt => "minecraft:tnt_minecart",
            MinecartType::Spawner => "minecraft:minecart", // Spawner uses regular minecart with custom block
            MinecartType::Hopper => "minecraft:hopper_minecart",
            MinecartType::CommandBlock => "minecraft:command_block_minecart",
        }
    }
}

/// Linear interpolation
fn lerp(delta: f32, start: f32, end: f32) -> f32 {
    start + delta * (end - start)
}

/// Base minecart entity with full Entity trait support
///
/// Ported from: org/geysermc/geyser/entity/type/MinecartEntity.java
///
/// Per upstream 192c7551f, minecarts have their own lerping behavior:
/// - When using experimental minecart logic: uses NewMinecartBehavior (complex lerp steps)
/// - When NOT using experimental logic: uses OldMinecartBehavior (simple 3-tick lerp)
pub struct MinecartEntity {
    /// Base entity data
    base: EntityBase,
    /// Minecart type
    minecart_type: MinecartType,
    /// Custom display block ID
    custom_block: AtomicI32,
    /// Custom block offset
    custom_block_offset: AtomicI32,
    /// Whether to show custom block
    show_custom_block: AtomicBool,

    // OldMinecartBehavior lerping fields (per upstream 192c7551f)
    /// Target lerp position
    lerp_position: RwLock<Vec3f>,
    /// Number of lerp steps remaining
    steps: RwLock<i32>,
    /// Whether yaw changed and needs to be sent
    dirty_yaw: RwLock<bool>,
    /// Whether head yaw changed and needs to be sent
    dirty_head_yaw: RwLock<bool>,
    /// Whether pitch changed and needs to be sent
    dirty_pitch: RwLock<bool>,
}

impl MinecartEntity {
    /// Create a new minecart entity
    pub fn new(geyser_id: u64, minecart_type: MinecartType) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            minecart_type,
            custom_block: AtomicI32::new(0),
            custom_block_offset: AtomicI32::new(6),
            show_custom_block: AtomicBool::new(false),
            lerp_position: RwLock::new(Vec3f::zero()),
            steps: RwLock::new(0),
            dirty_yaw: RwLock::new(false),
            dirty_head_yaw: RwLock::new(false),
            dirty_pitch: RwLock::new(false),
        }
    }

    /// Create with position (applies offset)
    pub fn with_position(geyser_id: u64, minecart_type: MinecartType, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id, minecart_type);
        // Apply the offset for correct visual positioning
        let offset_pos = Vec3f::new(position.x, position.y + MINECART_OFFSET, position.z);
        entity.base.set_position(offset_pos);
        *entity.lerp_position.write() = offset_pos;
        entity
    }

    /// Get minecart type
    pub fn minecart_type(&self) -> MinecartType {
        self.minecart_type
    }

    /// Set custom block
    pub fn set_custom_block(&self, block_id: i32) {
        self.custom_block.store(block_id, Ordering::Relaxed);
        self.show_custom_block.store(block_id != 0, Ordering::Relaxed);
    }

    /// Get custom block
    pub fn custom_block(&self) -> i32 {
        self.custom_block.load(Ordering::Relaxed)
    }

    /// Set custom block offset
    pub fn set_custom_block_offset(&self, offset: i32) {
        self.custom_block_offset.store(offset, Ordering::Relaxed);
    }

    /// Get custom block offset
    pub fn custom_block_offset(&self) -> i32 {
        self.custom_block_offset.load(Ordering::Relaxed)
    }

    /// Get show custom block
    pub fn show_custom_block(&self) -> bool {
        self.show_custom_block.load(Ordering::Relaxed)
    }
}

impl Tickable for MinecartEntity {
    /// Tick the minecart entity for old minecart behavior lerping
    ///
    /// Based on Java OldMinecartBehavior class per upstream 192c7551f.
    /// Only runs when NOT using experimental minecart logic.
    fn tick(&self, session: &GeyserSession) {
        // Check if using experimental minecart logic - if so, skip old behavior lerping
        // NewMinecartBehavior lerping is handled via handleMinecartMovePacket instead
        if session.is_using_experimental_minecart_logic() {
            return;
        }

        let steps = *self.steps.read();
        if steps <= 0 {
            return;
        }

        let time = 1.0 / steps as f32;
        let current_pos = self.base.position();
        let lerp_pos = *self.lerp_position.read();

        // Lerp position
        let lerp_x = lerp(time, current_pos.x, lerp_pos.x);
        let lerp_y = lerp(time, current_pos.y - MINECART_OFFSET, lerp_pos.y) + MINECART_OFFSET;
        let lerp_z = lerp(time, current_pos.z, lerp_pos.z);

        // Build MoveEntityDeltaPacket
        use bedrock_protocol_rs::packet::MoveEntityDeltaPacket;

        let mut flags: u16 = 0;

        // Position flags
        if lerp_x != current_pos.x {
            flags |= 0x01; // HAS_X
        }
        if lerp_y != current_pos.y {
            flags |= 0x02; // HAS_Y
        }
        if lerp_z != current_pos.z {
            flags |= 0x04; // HAS_Z
        }

        // Rotation flags
        if *self.dirty_yaw.read() {
            flags |= 0x10; // HAS_YAW
        }
        if *self.dirty_head_yaw.read() {
            flags |= 0x40; // HAS_HEAD_YAW
        }
        if *self.dirty_pitch.read() {
            flags |= 0x08; // HAS_PITCH
        }

        // TELEPORTING flag for smooth movement
        flags |= 0x200; // TELEPORTING

        // On ground flag
        if self.base.is_on_ground() {
            flags |= 0x80; // ON_GROUND
        }

        let packet = MoveEntityDeltaPacket {
            runtime_entity_id: self.base.geyser_id(),
            flags,
            // Delta fields for older protocol versions (set to 0, we use absolute)
            delta_x: 0,
            delta_y: 0,
            delta_z: 0,
            // Absolute position for newer protocol versions
            x: lerp_x,
            y: lerp_y,
            z: lerp_z,
            pitch: self.base.pitch(),
            yaw: self.base.yaw(),
            head_yaw: self.base.head_yaw(),
        };

        // Clear dirty flags
        *self.dirty_yaw.write() = false;
        *self.dirty_head_yaw.write() = false;
        *self.dirty_pitch.write() = false;

        // Queue packet for immediate sending
        session.queue_packet_immediately(&packet);

        // Update position
        self.base.set_position(Vec3f::new(lerp_x, lerp_y, lerp_z));

        // Decrement steps
        *self.steps.write() = steps - 1;
    }
}

impl Entity for MinecartEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.minecart_type.bedrock_entity_type()
    }

    fn is_tickable(&self) -> bool {
        true
    }

    /// Override move_absolute for minecart lerping behavior
    ///
    /// Per upstream 192c7551f, when NOT using experimental minecart logic,
    /// minecarts lerp if within 64 blocks and close to player.
    /// Per upstream 9aa51fbf9, rotation and onGround are only set when lerping.
    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, _teleported: bool, session: &GeyserSession) {
        // Check if we should lerp (within 64 blocks of current position and player)
        let current_pos = self.base.position();
        let dist_sq = (position.x - current_pos.x).powi(2)
            + (position.y - current_pos.y).powi(2)
            + (position.z - current_pos.z).powi(2);

        let player_pos = session.player_entity().position();
        let player_dist_sq = (position.x - player_pos.x).powi(2)
            + (position.y - player_pos.y).powi(2)
            + (position.z - player_pos.z).powi(2);

        // 4096 = 64^2
        if dist_sq < 4096.0 && player_dist_sq < 4096.0 {
            // Set dirty flags
            *self.dirty_pitch.write() = true;
            *self.dirty_yaw.write() = true;
            *self.dirty_head_yaw.write() = true;

            // Update rotation and on_ground when lerping (per 9aa51fbf9)
            self.base.set_yaw(yaw);
            self.base.set_pitch(pitch);
            self.base.set_head_yaw(head_yaw);
            self.base.set_on_ground(on_ground);

            // Store lerp target
            *self.lerp_position.write() = position;
            *self.steps.write() = 3;
        } else {
            // Too far, teleport directly
            self.base.move_absolute_raw(
                Vec3f::new(position.x, position.y + MINECART_OFFSET, position.z),
                yaw, pitch, head_yaw, on_ground, true,
            );
        }
    }

    /// Override move_relative for minecart lerping behavior
    ///
    /// Per upstream 9aa51fbf9: use `position` (not `lerpPosition`) as base for delta,
    /// and call setOnGround when lerping.
    /// Per upstream a870c6e6a: use Java position (without offset) for distance calc
    /// and lerp target to prevent minecarts from "desiring the skies".
    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        // Check if any delta is non-zero
        if delta_x != 0.0 || delta_y != 0.0 || delta_z != 0.0 {
            let player_pos = session.player_entity().position();
            let current_pos = self.base.position();

            // Temp fix till we separate java entity position from bedrock pos (per a870c6e6a)
            // Use Java position (without Bedrock offset) for distance check and lerp target
            let java_pos = Vec3f::new(current_pos.x, current_pos.y - MINECART_OFFSET, current_pos.z);

            let player_dist_sq = (java_pos.x - player_pos.x).powi(2)
                + (java_pos.y - player_pos.y).powi(2)
                + (java_pos.z - player_pos.z).powi(2);

            // Only lerp if close to player
            if player_dist_sq < 4096.0 {
                *self.dirty_pitch.write() = pitch != self.base.pitch();
                *self.dirty_yaw.write() = yaw != self.base.yaw();
                *self.dirty_head_yaw.write() = head_yaw != self.base.head_yaw();

                self.base.set_yaw(yaw);
                self.base.set_pitch(pitch);
                self.base.set_head_yaw(head_yaw);
                self.base.set_on_ground(on_ground);

                // Update lerp target with delta - use JAVA POSITION (per a870c6e6a)
                *self.lerp_position.write() = Vec3f::new(
                    java_pos.x + delta_x as f32,
                    java_pos.y + delta_y as f32,
                    java_pos.z + delta_z as f32,
                );
                *self.steps.write() = 3;
            } else {
                // Too far from player, use raw movement
                self.base.move_relative_raw(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground);
            }
        } else {
            // No movement delta, use raw
            self.base.move_relative_raw(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground);
        }
    }
}

/// Furnace minecart entity
pub struct FurnaceMinecartEntity {
    /// Base minecart
    minecart: MinecartEntity,
    /// Has fuel (lit)
    has_fuel: AtomicBool,
}

impl FurnaceMinecartEntity {
    /// Display offset for furnace block
    pub const DISPLAY_OFFSET: i32 = 6;

    /// Create a new furnace minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            minecart: MinecartEntity::new(geyser_id, MinecartType::Furnace),
            has_fuel: AtomicBool::new(false),
        }
    }

    /// Set fuel state
    pub fn set_has_fuel(&self, has_fuel: bool) {
        self.has_fuel.store(has_fuel, Ordering::Relaxed);
    }

    /// Check if has fuel
    pub fn has_fuel(&self) -> bool {
        self.has_fuel.load(Ordering::Relaxed)
    }
}

impl Entity for FurnaceMinecartEntity {
    fn base(&self) -> &EntityBase {
        self.minecart.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:minecart"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, session: &GeyserSession) {
        self.minecart.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        self.minecart.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

impl Tickable for FurnaceMinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.minecart, session);
    }
}

/// Command block minecart entity
pub struct CommandBlockMinecartEntity {
    /// Base minecart
    minecart: MinecartEntity,
    /// The command stored in this command block
    command: RwLock<String>,
    /// Last output from the command
    last_output: RwLock<Option<String>>,
}

impl CommandBlockMinecartEntity {
    /// Create a new command block minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            minecart: MinecartEntity::new(geyser_id, MinecartType::CommandBlock),
            command: RwLock::new(String::new()),
            last_output: RwLock::new(None),
        }
    }

    /// Set the command
    pub fn set_command(&self, command: String) {
        *self.command.write() = command;
    }

    /// Get the command
    pub fn command(&self) -> String {
        self.command.read().clone()
    }

    /// Set last output
    pub fn set_last_output(&self, output: Option<String>) {
        *self.last_output.write() = output;
    }

    /// Get last output
    pub fn last_output(&self) -> Option<String> {
        self.last_output.read().clone()
    }
}

impl Entity for CommandBlockMinecartEntity {
    fn base(&self) -> &EntityBase {
        self.minecart.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:command_block_minecart"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, session: &GeyserSession) {
        self.minecart.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        self.minecart.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

impl Tickable for CommandBlockMinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.minecart, session);
    }
}

/// Spawner minecart entity
pub struct SpawnerMinecartEntity {
    /// Base minecart
    minecart: MinecartEntity,
}

impl SpawnerMinecartEntity {
    /// Create a new spawner minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            minecart: MinecartEntity::new(geyser_id, MinecartType::Spawner),
        }
    }
}

impl Entity for SpawnerMinecartEntity {
    fn base(&self) -> &EntityBase {
        self.minecart.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:minecart"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, session: &GeyserSession) {
        self.minecart.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        self.minecart.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

impl Tickable for SpawnerMinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.minecart, session);
    }
}

/// Chest minecart entity
pub struct ChestMinecartEntity {
    /// Base minecart
    minecart: MinecartEntity,
}

impl ChestMinecartEntity {
    /// Create a new chest minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            minecart: MinecartEntity::new(geyser_id, MinecartType::Chest),
        }
    }
}

impl Entity for ChestMinecartEntity {
    fn base(&self) -> &EntityBase {
        self.minecart.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:chest_minecart"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, session: &GeyserSession) {
        self.minecart.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        self.minecart.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

impl Tickable for ChestMinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.minecart, session);
    }
}

/// Hopper minecart entity
pub struct HopperMinecartEntity {
    /// Base minecart
    minecart: MinecartEntity,
}

impl HopperMinecartEntity {
    /// Create a new hopper minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            minecart: MinecartEntity::new(geyser_id, MinecartType::Hopper),
        }
    }
}

impl Entity for HopperMinecartEntity {
    fn base(&self) -> &EntityBase {
        self.minecart.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:hopper_minecart"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, session: &GeyserSession) {
        self.minecart.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        self.minecart.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

impl Tickable for HopperMinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.minecart, session);
    }
}

/// TNT minecart entity
pub struct TntMinecartEntity {
    /// Base minecart
    minecart: MinecartEntity,
}

impl TntMinecartEntity {
    /// Create a new TNT minecart entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            minecart: MinecartEntity::new(geyser_id, MinecartType::Tnt),
        }
    }
}

impl Entity for TntMinecartEntity {
    fn base(&self) -> &EntityBase {
        self.minecart.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:tnt_minecart"
    }

    fn is_tickable(&self) -> bool {
        true
    }

    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, session: &GeyserSession) {
        self.minecart.move_absolute(position, yaw, pitch, head_yaw, on_ground, teleported, session);
    }

    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, session: &GeyserSession) {
        self.minecart.move_relative(delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session);
    }
}

impl Tickable for TntMinecartEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.minecart, session);
    }
}

/// Chest boat entity (boat with chest)
pub struct ChestBoatEntity {
    /// Base entity
    base: EntityBase,
    /// Boat variant (wood type)
    variant: AtomicI32,
}

impl ChestBoatEntity {
    /// Create a new chest boat entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            variant: AtomicI32::new(0),
        }
    }

    /// Set boat variant (wood type)
    pub fn set_variant(&self, variant: i32) {
        self.variant.store(variant, Ordering::Relaxed);
    }

    /// Get boat variant
    pub fn variant(&self) -> i32 {
        self.variant.load(Ordering::Relaxed)
    }
}

impl Entity for ChestBoatEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:chest_boat"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minecart_creation() {
        let minecart = MinecartEntity::new(123, MinecartType::Rideable);
        assert_eq!(minecart.geyser_id(), 123);
        assert_eq!(minecart.minecart_type(), MinecartType::Rideable);
        assert_eq!(minecart.bedrock_entity_type(), "minecraft:minecart");
    }

    #[test]
    fn test_minecart_types() {
        assert_eq!(MinecartType::Chest.bedrock_entity_type(), "minecraft:chest_minecart");
        assert_eq!(MinecartType::Tnt.bedrock_entity_type(), "minecraft:tnt_minecart");
        assert_eq!(MinecartType::Hopper.bedrock_entity_type(), "minecraft:hopper_minecart");
    }

    #[test]
    fn test_furnace_minecart_fuel() {
        let minecart = FurnaceMinecartEntity::new(1);
        assert!(!minecart.has_fuel());
        minecart.set_has_fuel(true);
        assert!(minecart.has_fuel());
    }

    #[test]
    fn test_command_block_minecart() {
        let minecart = CommandBlockMinecartEntity::new(1);
        assert!(minecart.command().is_empty());
        minecart.set_command("say hello".to_string());
        assert_eq!(minecart.command(), "say hello");
    }

    #[test]
    fn test_chest_boat_variant() {
        let boat = ChestBoatEntity::new(1);
        assert_eq!(boat.variant(), 0);
        boat.set_variant(3);
        assert_eq!(boat.variant(), 3);
    }

    #[test]
    fn test_minecart_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.0);
        let minecart = MinecartEntity::with_position(456, MinecartType::Rideable, pos);

        // Y should have the offset applied
        assert_eq!(minecart.position().x, 10.0);
        assert!((minecart.position().y - 64.35).abs() < 0.01);
        assert_eq!(minecart.position().z, -20.0);
    }

    #[test]
    fn test_lerp() {
        assert_eq!(lerp(0.0, 0.0, 10.0), 0.0);
        assert_eq!(lerp(1.0, 0.0, 10.0), 10.0);
        assert_eq!(lerp(0.5, 0.0, 10.0), 5.0);
    }
}
