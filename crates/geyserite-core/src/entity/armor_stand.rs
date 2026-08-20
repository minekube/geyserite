//! Armor stand entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/ArmorStandEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/ArmorStandEntity.java
//!
//! Armor stands are special entities that can hold armor and items.
//! They have complex visibility handling: when invisible with armor,
//! a second entity is needed for the nametag to appear correctly.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::living::LivingEntity;
use crate::session::GeyserSession;

/// Entity data type IDs used for armor stand rotations
/// We hijack these unused data types to store rotation information
const ENTITY_DATA_VARIANT: u32 = 2;      // Body rotation
const ENTITY_DATA_MARK_VARIANT: u32 = 26; // Head rotation
const ENTITY_DATA_TRADE_TIER: u32 = 55;   // Left arm rotation
const ENTITY_DATA_MAX_TRADE_TIER: u32 = 56; // Right arm rotation
const ENTITY_DATA_SKIN_ID: u32 = 57;      // Left leg rotation
const ENTITY_DATA_HURT_DIRECTION: u32 = 23; // Right leg rotation

const ENTITY_DATA_WIDTH: u32 = 54;  // Bounding box width
#[allow(dead_code)]
const ENTITY_DATA_HEIGHT: u32 = 55; // Bounding box height (same as trade tier for non-armor stands)
#[allow(dead_code)]
const ENTITY_DATA_NAME: u32 = 4;    // Nametag
#[allow(dead_code)]
const ENTITY_DATA_NAMETAG_ALWAYS_SHOW: u32 = 81; // Always show nametag

/// Armor stand entity
///
/// Armor stands have complex visibility handling:
/// - Normal: Just show the armor stand
/// - Invisible with armor + nametag: Show invisible armor stand + second entity for nametag
/// - Invisible with nametag, no armor: Show shrunk entity for nametag only
/// - Invisible with armor, no nametag: Show invisible armor stand
pub struct ArmorStandEntity {
    /// The living entity base
    living: LivingEntity,
    /// Whether this is a marker armor stand (no collision)
    is_marker: AtomicBool,
    /// Whether this armor stand is invisible
    is_invisible: AtomicBool,
    /// Whether this is a small armor stand
    is_small: AtomicBool,
    /// Whether the nametag should be visible
    is_nametag_visible: AtomicBool,
    /// Whether this is the primary entity (holds armor) vs the secondary (holds nametag)
    is_primary_entity: AtomicBool,
    /// Whether the position needs a Y offset for the nametag
    position_requires_offset: AtomicBool,
    /// Whether a position update is required after metadata changes
    position_update_required: AtomicBool,
    /// Whether this armor stand has any equipment
    has_equipment: AtomicBool,
    /// The second entity Geyser ID for nametag display (0 if none)
    second_entity_geyser_id: AtomicI32,
}

impl ArmorStandEntity {
    /// Create a new armor stand entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            living: LivingEntity::new(geyser_id, "minecraft:armor_stand"),
            is_marker: AtomicBool::new(false),
            is_invisible: AtomicBool::new(false),
            is_small: AtomicBool::new(false),
            is_nametag_visible: AtomicBool::new(false),
            is_primary_entity: AtomicBool::new(true),
            position_requires_offset: AtomicBool::new(false),
            position_update_required: AtomicBool::new(false),
            has_equipment: AtomicBool::new(false),
            second_entity_geyser_id: AtomicI32::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            living: LivingEntity::with_position(geyser_id, "minecraft:armor_stand", position),
            is_marker: AtomicBool::new(false),
            is_invisible: AtomicBool::new(false),
            is_small: AtomicBool::new(false),
            is_nametag_visible: AtomicBool::new(false),
            is_primary_entity: AtomicBool::new(true),
            position_requires_offset: AtomicBool::new(false),
            position_update_required: AtomicBool::new(false),
            has_equipment: AtomicBool::new(false),
            second_entity_geyser_id: AtomicI32::new(0),
        }
    }

    /// Create a secondary armor stand entity for holding the nametag
    pub fn new_secondary(geyser_id: u64) -> Self {
        let entity = Self::new(geyser_id);
        entity.is_primary_entity.store(false, Ordering::Relaxed);
        entity.position_requires_offset.store(true, Ordering::Relaxed);
        entity
    }

    /// Get the living entity
    pub fn living(&self) -> &LivingEntity {
        &self.living
    }

    /// Check if this is a marker armor stand
    pub fn is_marker(&self) -> bool {
        self.is_marker.load(Ordering::Relaxed)
    }

    /// Check if this armor stand is invisible
    pub fn is_invisible(&self) -> bool {
        self.is_invisible.load(Ordering::Relaxed)
    }

    /// Check if this is a small armor stand
    pub fn is_small(&self) -> bool {
        self.is_small.load(Ordering::Relaxed)
    }

    /// Check if this is the primary entity
    pub fn is_primary(&self) -> bool {
        self.is_primary_entity.load(Ordering::Relaxed)
    }

    /// Get the scale factor for this armor stand
    pub fn get_scale(&self) -> f32 {
        if self.is_small.load(Ordering::Relaxed) { 0.5 } else { 1.0 }
    }

    /// Get the Y offset for position adjustment
    ///
    /// This is used when the armor stand needs to be offset to show the nametag correctly.
    pub fn get_y_offset(&self, definition_height: f32) -> f32 {
        if !self.position_requires_offset.load(Ordering::Relaxed)
           || self.is_marker.load(Ordering::Relaxed)
           || self.second_entity_geyser_id.load(Ordering::Relaxed) != 0 {
            return 0.0;
        }
        definition_height * self.get_scale()
    }

    /// Check if position update is required
    pub fn needs_position_update(&self) -> bool {
        self.position_update_required.load(Ordering::Relaxed)
    }

    /// Clear the position update flag
    pub fn clear_position_update(&self) {
        self.position_update_required.store(false, Ordering::Relaxed);
    }

    /// Set whether this armor stand has equipment
    pub fn set_has_equipment(&self, has_equipment: bool) {
        self.has_equipment.store(has_equipment, Ordering::Relaxed);
    }

    /// Check if this armor stand has any equipment
    pub fn has_equipment(&self) -> bool {
        self.has_equipment.load(Ordering::Relaxed)
    }

    /// Get the second entity geyser ID (0 if none)
    pub fn second_entity_geyser_id(&self) -> i32 {
        self.second_entity_geyser_id.load(Ordering::Relaxed)
    }

    /// Set the second entity geyser ID
    pub fn set_second_entity_geyser_id(&self, id: i32) {
        self.second_entity_geyser_id.store(id, Ordering::Relaxed);
    }

    /// Set armor stand flags from Java metadata
    ///
    /// Based on Java's setArmorStandFlags(ByteEntityMetadata).
    /// Returns (offset_changed, needs_second_entity_update)
    pub fn set_armor_stand_flags(&self, flags: u8, definition_width: f32, definition_height: f32) -> (bool, bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let mut offset_changed = false;

        // isSmall (bit 0)
        let new_is_small = (flags & 0x01) == 0x01;
        let old_is_small = self.is_small.swap(new_is_small, Ordering::Relaxed);
        if new_is_small != old_is_small {
            offset_changed = true;
        }

        // isMarker (bit 4)
        let new_is_marker = (flags & 0x10) == 0x10;
        let old_is_marker = self.is_marker.swap(new_is_marker, Ordering::Relaxed);
        if new_is_marker != old_is_marker {
            // Update bounding box
            if new_is_marker {
                self.living.base().set_entity_data(ENTITY_DATA_WIDTH, EntityDataValue::Float(0.0));
                self.living.base().set_entity_data(ENTITY_DATA_HEIGHT, EntityDataValue::Float(0.0));
            } else {
                self.living.base().set_entity_data(ENTITY_DATA_WIDTH, EntityDataValue::Float(definition_width));
                self.living.base().set_entity_data(ENTITY_DATA_HEIGHT, EntityDataValue::Float(definition_height));
            }
            offset_changed = true;
        }

        // Set flags for resource pack visual properties
        // These don't do anything on vanilla Bedrock but can be used by resource packs
        self.living.base().set_flag(EntityFlag::Angry, (flags & 0x04) != 0x04); // Has arms (inverted)
        self.living.base().set_flag(EntityFlag::Admiring, (flags & 0x08) == 0x08); // Has no baseplate
        self.living.base().set_flag(EntityFlag::Baby, new_is_small); // Is small

        if offset_changed && self.position_requires_offset.load(Ordering::Relaxed) {
            self.position_update_required.store(true, Ordering::Relaxed);
        }

        (offset_changed, offset_changed)
    }

    /// Set armor stand invisibility
    ///
    /// This updates the internal state and triggers second entity status check.
    /// Returns true if second entity status needs to be updated.
    pub fn set_invisible(&self, invisible: bool) -> bool {
        if self.is_primary_entity.load(Ordering::Relaxed) {
            self.is_invisible.store(invisible, Ordering::Relaxed);
            true // Need to update second entity status
        } else {
            false
        }
    }

    /// Set nametag visibility
    pub fn set_nametag_visible(&self, visible: bool) -> bool {
        self.is_nametag_visible.store(visible, Ordering::Relaxed);
        true // Need to update second entity status
    }

    /// Determine the second entity status
    ///
    /// Returns information about what action to take:
    /// - `SecondEntityAction::None` - No change needed
    /// - `SecondEntityAction::Spawn` - Need to spawn a second entity
    /// - `SecondEntityAction::Despawn` - Need to despawn the second entity
    /// - `SecondEntityAction::Update` - Update the second entity metadata
    pub fn determine_second_entity_action(&self, has_nametag: bool) -> SecondEntityAction {
        if !self.is_primary_entity.load(Ordering::Relaxed) {
            return SecondEntityAction::None;
        }

        let is_invisible = self.is_invisible.load(Ordering::Relaxed);
        let has_equipment = self.has_equipment.load(Ordering::Relaxed);
        let has_second = self.second_entity_geyser_id.load(Ordering::Relaxed) != 0;

        if !is_invisible {
            // Not invisible - no second entity needed
            self.living.base().set_flag(EntityFlag::Invisible, false);
            self.living.base().set_scale(self.get_scale());
            self.update_offset_requirement(false);

            if has_second {
                return SecondEntityAction::Despawn;
            }
            return SecondEntityAction::None;
        }

        if has_nametag && has_equipment {
            // Invisible with armor and nametag - need second entity for nametag
            self.living.base().set_scale(self.get_scale());
            self.living.base().set_flag(EntityFlag::Invisible, true);
            self.update_offset_requirement(false);

            if has_second {
                return SecondEntityAction::Update;
            } else {
                return SecondEntityAction::Spawn;
            }
        } else if !has_nametag {
            // Invisible without nametag - just make invisible
            self.living.base().set_scale(self.get_scale());
            self.living.base().set_flag(EntityFlag::Invisible, true);
            self.update_offset_requirement(false);

            if has_second {
                return SecondEntityAction::Despawn;
            }
            return SecondEntityAction::None;
        } else {
            // Has nametag but no armor - shrink the entity to show just nametag
            self.living.base().set_flag(EntityFlag::Invisible, false);
            self.living.base().set_scale(0.0);
            self.update_offset_requirement(!self.is_marker.load(Ordering::Relaxed));

            if has_second {
                return SecondEntityAction::Despawn;
            }
            return SecondEntityAction::None;
        }
    }

    /// Update offset requirement
    fn update_offset_requirement(&self, new_value: bool) {
        let old_value = self.position_requires_offset.swap(new_value, Ordering::Relaxed);
        if old_value != new_value {
            self.position_update_required.store(true, Ordering::Relaxed);
        }
    }

    /// Set head rotation from Java metadata
    ///
    /// Based on Java's setHeadRotation(EntityMetadata<Vector3f, ?>).
    pub fn set_head_rotation(&self, rotation: Vec3f) {
        self.on_rotation_update(
            ENTITY_DATA_MARK_VARIANT,
            EntityFlag::Interested,
            EntityFlag::Charged,
            EntityFlag::Powered,
            rotation,
        );
    }

    /// Set body rotation from Java metadata
    pub fn set_body_rotation(&self, rotation: Vec3f) {
        self.on_rotation_update(
            ENTITY_DATA_VARIANT,
            EntityFlag::InLove,
            EntityFlag::Celebrating,
            EntityFlag::CelebratingSpecial,
            rotation,
        );
    }

    /// Set left arm rotation from Java metadata
    pub fn set_left_arm_rotation(&self, rotation: Vec3f) {
        self.on_rotation_update(
            ENTITY_DATA_TRADE_TIER,
            EntityFlag::Charging,
            EntityFlag::Critical,
            EntityFlag::Dancing,
            rotation,
        );
    }

    /// Set right arm rotation from Java metadata
    pub fn set_right_arm_rotation(&self, rotation: Vec3f) {
        self.on_rotation_update(
            ENTITY_DATA_MAX_TRADE_TIER,
            EntityFlag::Elder,
            EntityFlag::Emoting,
            EntityFlag::Idling,
            rotation,
        );
    }

    /// Set left leg rotation from Java metadata
    pub fn set_left_leg_rotation(&self, rotation: Vec3f) {
        self.on_rotation_update(
            ENTITY_DATA_SKIN_ID,
            EntityFlag::IsIllagerCaptain,
            EntityFlag::IsInUi,
            EntityFlag::Lingering,
            rotation,
        );
    }

    /// Set right leg rotation from Java metadata
    pub fn set_right_leg_rotation(&self, rotation: Vec3f) {
        self.on_rotation_update(
            ENTITY_DATA_HURT_DIRECTION,
            EntityFlag::IsPregnant,
            EntityFlag::Sheared,
            EntityFlag::Stalking,
            rotation,
        );
    }

    /// Internal rotation update handler
    ///
    /// Encodes rotation into entity data by hijacking unused Bedrock data types.
    /// Resource packs can read these to apply the rotation visually.
    fn on_rotation_update(
        &self,
        data_leech: u32,
        negative_x_toggle: EntityFlag,
        negative_y_toggle: EntityFlag,
        negative_z_toggle: EntityFlag,
        rotation: Vec3f,
    ) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Indicate that rotation should be checked by resource pack
        self.living.base().set_flag(EntityFlag::Bribed, true);

        // Wrap degrees to -180..180 range and convert to int
        let rotation_x = wrap_degrees_to_int(rotation.x);
        let rotation_y = wrap_degrees_to_int(rotation.y);
        let rotation_z = wrap_degrees_to_int(rotation.z);

        // Encode top bit to indicate values >= 100
        let top_bit = (if rotation_x.abs() >= 100 { 4 } else { 0 })
            + (if rotation_y.abs() >= 100 { 2 } else { 0 })
            + (if rotation_z.abs() >= 100 { 1 } else { 0 });

        // Pack the rotation values into a single integer
        let value = (top_bit * 1_000_000)
            + ((rotation_x.abs() % 100) * 10_000)
            + ((rotation_y.abs() % 100) * 100)
            + (rotation_z.abs() % 100);

        self.living.base().set_entity_data(data_leech, EntityDataValue::Int(value));

        // Set flags to indicate negative values
        self.living.base().set_flag(negative_x_toggle, rotation_x < 0);
        self.living.base().set_flag(negative_y_toggle, rotation_y < 0);
        self.living.base().set_flag(negative_z_toggle, rotation_z < 0);
    }

    /// Internal method for move absolute raw - handles second entity and Y offset
    ///
    /// Internal method to move the armor stand without lerping.
    ///
    /// Per upstream 192c7551f, armor stands use Raw variant to bypass lerping.
    ///
    /// # Note on Rotation Parameters
    /// The pitch and head_yaw parameters are intentionally unused for armor
    /// stands. Unlike living entities, armor stands use yaw for all rotation axes
    /// (the base move_absolute_raw is called with yaw, yaw, yaw).
    ///
    /// Note: Second entity movement is handled externally by the session/entity cache
    /// when it looks up the armor stand by geyser ID and calls move_absolute.
    /// The second_entity_geyser_id field tracks whether a second entity exists,
    /// and the entity cache is responsible for updating both entities together.
    /// This follows Java's pattern where ArmorStandEntity.secondEntity is a field
    /// that gets its moveAbsoluteRaw called directly, but in Rust we use the
    /// entity cache for entity lookups rather than direct object references.
    fn move_absolute_raw_internal(&self, position: Vec3f, yaw: f32, _: f32, _: f32, on_ground: bool, teleported: bool) {
        // Apply Y offset for nametag positioning
        // Uses definition height (default 1.975) which we approximate here
        let y_offset = self.get_y_offset(1.975);
        let offset_pos = if y_offset != 0.0 {
            Vec3f::new(position.x, position.y + y_offset, position.z)
        } else {
            position
        };

        // Call base move_absolute_raw (bypasses lerping)
        // For armor stands, all axes use yaw for rotation
        self.living.base().move_absolute_raw(offset_pos, yaw, yaw, yaw, on_ground, teleported);

        // Store the original position (without offset) for later use
        self.living.base().set_position(position);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.living.base().build_entity_data()
    }
}

impl Entity for ArmorStandEntity {
    fn base(&self) -> &EntityBase {
        self.living.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:armor_stand"
    }

    /// Matches Java: `ArmorStandEntity.updateNametag(Team)` always calls
    /// `super.updateNametag(team, true)` - "unlike all other LivingEntities, armor stands are
    /// not affected by team nametag visibility" - always shows the (styled) nametag
    /// regardless of `NameTagVisibility`.
    fn nametag_ignores_team_visibility(&self) -> bool {
        true
    }

    /// Armor stands are a `LivingEntity` subtype in Java (unlike in this port, where
    /// `is_living_entity()` returns `false` for `ArmorStandEntity` since equipment/attributes
    /// use a separate code path) - so they still participate in the passengers-hide-nametag
    /// behavior. See `Entity::nametag_hides_for_passengers()`'s default-impl doc comment and
    /// commit 3e9112967 ("Fix: hide living entity name when it is a vehicle (#6290)").
    fn nametag_hides_for_passengers(&self) -> bool {
        true
    }

    /// Override move_relative to use Raw variant (no lerping).
    ///
    /// Per upstream 192c7551f, armor stands bypass lerping.
    ///
    /// The session parameter is intentionally unused as armor stand movement
    /// uses the Raw variant which sends packets via the entity base, not through
    /// session-level methods.
    fn move_relative(&self, delta_x: f64, delta_y: f64, delta_z: f64, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, _: &GeyserSession) {
        let pos = self.base().position();
        self.move_absolute_raw_internal(
            Vec3f::new(pos.x + delta_x as f32, pos.y + delta_y as f32, pos.z + delta_z as f32),
            yaw, pitch, head_yaw, on_ground, false,
        );
    }

    /// Override move_absolute to use Raw variant (no lerping).
    ///
    /// Per upstream 192c7551f, armor stands bypass lerping.
    ///
    /// The session parameter is intentionally unused as armor stand movement
    /// uses the Raw variant which sends packets via the entity base, not through
    /// session-level methods.
    fn move_absolute(&self, position: Vec3f, yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool, teleported: bool, _: &GeyserSession) {
        self.move_absolute_raw_internal(position, yaw, pitch, head_yaw, on_ground, teleported);
    }
}

/// Action to take regarding the second entity
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondEntityAction {
    /// No action needed
    None,
    /// Spawn a new second entity for nametag display
    Spawn,
    /// Despawn the existing second entity
    Despawn,
    /// Update the existing second entity's metadata
    Update,
}

/// Wrap degrees to the -180..180 range as an integer
fn wrap_degrees_to_int(degrees: f32) -> i32 {
    let mut wrapped = degrees % 360.0;
    if wrapped >= 180.0 {
        wrapped -= 360.0;
    }
    if wrapped < -180.0 {
        wrapped += 360.0;
    }
    wrapped as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_armor_stand_creation() {
        let stand = ArmorStandEntity::new(100);
        assert_eq!(stand.geyser_id(), 100);
        assert_eq!(stand.bedrock_entity_type(), "minecraft:armor_stand");
        assert!(!stand.is_marker());
        assert!(!stand.is_invisible());
        assert!(!stand.is_small());
        assert!(stand.is_primary());
    }

    #[test]
    fn test_armor_stand_secondary() {
        let stand = ArmorStandEntity::new_secondary(200);
        assert!(!stand.is_primary());
    }

    #[test]
    fn test_armor_stand_scale() {
        let stand = ArmorStandEntity::new(1);
        assert_eq!(stand.get_scale(), 1.0);

        stand.is_small.store(true, Ordering::Relaxed);
        assert_eq!(stand.get_scale(), 0.5);
    }

    #[test]
    fn test_armor_stand_flags() {
        let stand = ArmorStandEntity::new(1);

        // Set small and no baseplate
        let (offset_changed, _) = stand.set_armor_stand_flags(0x09, 0.5, 1.975);
        assert!(offset_changed);
        assert!(stand.is_small());
        assert!(!stand.is_marker());

        // Set marker
        let (offset_changed, _) = stand.set_armor_stand_flags(0x10, 0.5, 1.975);
        assert!(offset_changed);
        assert!(stand.is_marker());
        assert!(!stand.is_small());
    }

    #[test]
    fn test_second_entity_action_not_invisible() {
        let stand = ArmorStandEntity::new(1);
        stand.set_invisible(false);
        let action = stand.determine_second_entity_action(true);
        assert_eq!(action, SecondEntityAction::None);
    }

    #[test]
    fn test_second_entity_action_invisible_with_armor_and_nametag() {
        let stand = ArmorStandEntity::new(1);
        stand.set_invisible(true);
        stand.set_has_equipment(true);

        let action = stand.determine_second_entity_action(true);
        assert_eq!(action, SecondEntityAction::Spawn);

        // After spawning second entity
        stand.set_second_entity_geyser_id(123);
        let action = stand.determine_second_entity_action(true);
        assert_eq!(action, SecondEntityAction::Update);
    }

    #[test]
    fn test_second_entity_action_invisible_no_nametag() {
        let stand = ArmorStandEntity::new(1);
        stand.set_invisible(true);
        stand.set_has_equipment(true);

        let action = stand.determine_second_entity_action(false);
        assert_eq!(action, SecondEntityAction::None);
    }

    #[test]
    fn test_second_entity_action_invisible_nametag_no_armor() {
        let stand = ArmorStandEntity::new(1);
        stand.set_invisible(true);
        stand.set_has_equipment(false);

        let action = stand.determine_second_entity_action(true);
        assert_eq!(action, SecondEntityAction::None);
    }

    #[test]
    fn test_wrap_degrees() {
        assert_eq!(wrap_degrees_to_int(0.0), 0);
        assert_eq!(wrap_degrees_to_int(90.0), 90);
        assert_eq!(wrap_degrees_to_int(180.0), -180);
        assert_eq!(wrap_degrees_to_int(-90.0), -90);
        assert_eq!(wrap_degrees_to_int(360.0), 0);
        assert_eq!(wrap_degrees_to_int(450.0), 90);
        assert_eq!(wrap_degrees_to_int(-450.0), -90);
    }

    #[test]
    fn test_head_rotation() {
        let stand = ArmorStandEntity::new(1);
        stand.set_head_rotation(Vec3f { x: 45.0, y: -30.0, z: 120.0 });

        // Check that BRIBED flag is set
        assert!(stand.living.base().get_flag(EntityFlag::Bribed));

        // Check negative flags
        assert!(!stand.living.base().get_flag(EntityFlag::Interested)); // X not negative
        assert!(stand.living.base().get_flag(EntityFlag::Charged)); // Y is negative
        assert!(!stand.living.base().get_flag(EntityFlag::Powered)); // Z not negative (120 >= 100 is ok)
    }
}
