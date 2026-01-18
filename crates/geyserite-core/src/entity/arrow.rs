//! Arrow entity types
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/AbstractArrowEntity.java
//! - org/geysermc/geyser/entity/type/ArrowEntity.java
//!
//! Links:
//! - https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/AbstractArrowEntity.java
//! - https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/ArrowEntity.java
//!
//! Handles arrow entities. Arrows calculate their rotation from their motion
//! vector rather than using server-sent rotation values.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::definitions::JavaEntityType;
use crate::session::GeyserSession;

/// Abstract arrow entity
///
/// Base class for arrows and spectral arrows. Ignores server-sent rotation
/// and instead calculates rotation from the motion vector (like Java client).
pub struct AbstractArrowEntity {
    /// Base entity data
    base: EntityBase,

    /// Entity type (Arrow or SpectralArrow)
    entity_type: JavaEntityType,
}

impl AbstractArrowEntity {
    /// Create a new abstract arrow entity
    pub fn new(geyser_id: u64, entity_type: JavaEntityType) -> Self {
        let entity = Self {
            base: EntityBase::new(geyser_id),
            entity_type,
        };

        // Set BRIBED flag for spectral arrows (affects texture in resource pack)
        if entity_type == JavaEntityType::SpectralArrow {
            entity.base.set_flag(EntityFlag::Bribed, true);
        }

        entity
    }

    /// Create with position and motion
    pub fn with_position_and_motion(
        geyser_id: u64,
        entity_type: JavaEntityType,
        position: Vec3f,
        motion: Vec3f,
    ) -> Self {
        let entity = Self::new(geyser_id, entity_type);
        entity.base.set_position(position);
        entity.set_motion(motion);
        entity
    }

    /// Get entity type
    pub fn entity_type(&self) -> JavaEntityType {
        self.entity_type
    }

    /// Set arrow motion and calculate rotation from it
    ///
    /// Unlike other entities, arrows derive their rotation from motion.
    pub fn set_motion(&self, motion: Vec3f) {
        self.base.set_motion(motion);

        // Calculate rotation from motion vector
        let horizontal_speed = (motion.x * motion.x + motion.z * motion.z).sqrt();
        let yaw = (motion.x.atan2(motion.z)).to_degrees();
        let pitch = (motion.y.atan2(horizontal_speed)).to_degrees();

        self.base.set_yaw(yaw);
        self.base.set_pitch(pitch);
        self.base.set_head_yaw(yaw);
    }

    /// Set arrow flags from Java metadata
    ///
    /// Java arrow flags byte:
    /// - Bit 0: Critical hit
    /// - Other bits unused in Bedrock
    pub fn set_arrow_flags(&self, flags: i8) {
        self.base
            .set_flag(EntityFlag::Critical, (flags & 0x01) != 0);
    }

    /// Spawn the arrow entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{AddEntityPacket, EntityProperties};

        let pos = self.base.position();
        let motion = self.base.motion();

        let identifier = match self.entity_type {
            JavaEntityType::SpectralArrow => "minecraft:arrow", // Same identifier, BRIBED flag changes texture
            _ => "minecraft:arrow",
        };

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
            metadata: self.base.build_entity_data(),
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
        };

        session.send_packet(&packet);
        self.base.set_valid(true);

        tracing::trace!(
            "Spawned arrow {} at ({}, {}, {})",
            self.base.geyser_id(),
            pos.x,
            pos.y,
            pos.z
        );
    }

    /// Despawn the arrow entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::RemoveEntityPacket;

        let packet = RemoveEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
        };
        session.send_packet(&packet);
        self.base.set_valid(false);
    }

    /// Update motion and send to client
    pub fn update_motion(&self, session: &GeyserSession, motion: Vec3f) {
        use bedrock_protocol_rs::packet::SetEntityMotionPacket;

        self.set_motion(motion);

        let packet = SetEntityMotionPacket {
            runtime_entity_id: self.base.geyser_id(),
            motion: bedrock_protocol_rs::types::Vector3f::new(motion.x, motion.y, motion.z),
            tick: session.world_cache().world_ticks() as u64,
        };
        session.send_packet(&packet);
    }
}

impl Entity for AbstractArrowEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:arrow"
    }
}

/// Arrow entity with potion effect color support
///
/// Regular arrows can have potion effects (tipped arrows) which change
/// their appearance.
pub struct ArrowEntity {
    /// Base arrow data
    arrow: AbstractArrowEntity,

    /// Potion effect color (-1 = none)
    potion_color: parking_lot::RwLock<i32>,
}

impl ArrowEntity {
    /// Create a new arrow entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            arrow: AbstractArrowEntity::new(geyser_id, JavaEntityType::Arrow),
            potion_color: parking_lot::RwLock::new(-1),
        }
    }

    /// Create with position and motion
    pub fn with_position_and_motion(geyser_id: u64, position: Vec3f, motion: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.arrow.base.set_position(position);
        entity.arrow.set_motion(motion);
        entity
    }

    /// Get the underlying abstract arrow
    pub fn arrow(&self) -> &AbstractArrowEntity {
        &self.arrow
    }

    /// Set potion effect color from Java metadata
    ///
    /// -1 means no color (normal arrow).
    /// Other values are ARGB color codes that determine the tipped arrow type.
    ///
    /// Updated in upstream commit f0815a95a to strip alpha channel before converting.
    pub fn set_potion_effect_color(&self, color: i32) {
        *self.potion_color.write() = color;

        // Update metadata with Bedrock's CUSTOM_DISPLAY field
        // This determines which arrow texture/effect to show
        // Strip out the alpha channel if it exists before sending to Bedrock (f0815a95a)
        let tipped_arrow_id = Self::to_tipped_arrow_id(if color == -1 { color } else { color & 0xFFFFFF });

        // CUSTOM_DISPLAY metadata (id=39) determines arrow effect appearance
        // 0 = no effect, 1+ = tipped arrow type
        use bedrock_protocol_rs::types::EntityDataValue;
        self.arrow
            .base
            .build_entity_data()
            .entries
            .insert(39, EntityDataValue::Byte(tipped_arrow_id));
    }

    /// Get potion effect color
    pub fn potion_color(&self) -> i32 {
        *self.potion_color.read()
    }

    /// Convert potion effect color to Bedrock tipped arrow ID
    ///
    /// Bedrock uses CUSTOM_DISPLAY metadata (id=39) to determine arrow type.
    /// Java uses RGB color, we need to map to Bedrock's numeric IDs.
    pub fn to_tipped_arrow_id(color: i32) -> i8 {
        use crate::inventory::Potion;

        if color == -1 {
            return 0; // No effect
        }

        // Map Java particle color to Bedrock tipped arrow ID
        Potion::color_to_tipped_arrow_id(color)
    }

    /// Spawn the arrow entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        self.arrow.spawn_entity(session);
    }

    /// Despawn the arrow entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        self.arrow.despawn_entity(session);
    }

    /// Set motion
    pub fn set_motion(&self, motion: Vec3f) {
        self.arrow.set_motion(motion);
    }

    /// Set arrow flags
    pub fn set_arrow_flags(&self, flags: i8) {
        self.arrow.set_arrow_flags(flags);
    }

    /// Update motion
    pub fn update_motion(&self, session: &GeyserSession, motion: Vec3f) {
        self.arrow.update_motion(session, motion);
    }
}

impl Entity for ArrowEntity {
    fn base(&self) -> &EntityBase {
        self.arrow.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.arrow.bedrock_entity_type()
    }
}

/// Spectral arrow entity
///
/// Spectral arrows cause the glowing effect on hit targets.
/// On Bedrock, they're rendered with a different texture using the BRIBED flag.
pub struct SpectralArrowEntity {
    /// Base arrow data
    arrow: AbstractArrowEntity,
}

impl SpectralArrowEntity {
    /// Create a new spectral arrow entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            arrow: AbstractArrowEntity::new(geyser_id, JavaEntityType::SpectralArrow),
        }
    }

    /// Create with position and motion
    pub fn with_position_and_motion(geyser_id: u64, position: Vec3f, motion: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.arrow.base.set_position(position);
        entity.arrow.set_motion(motion);
        entity
    }

    /// Spawn the arrow entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        self.arrow.spawn_entity(session);
    }

    /// Despawn the arrow entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        self.arrow.despawn_entity(session);
    }

    /// Set motion
    pub fn set_motion(&self, motion: Vec3f) {
        self.arrow.set_motion(motion);
    }

    /// Set arrow flags
    pub fn set_arrow_flags(&self, flags: i8) {
        self.arrow.set_arrow_flags(flags);
    }

    /// Update motion
    pub fn update_motion(&self, session: &GeyserSession, motion: Vec3f) {
        self.arrow.update_motion(session, motion);
    }
}

impl Entity for SpectralArrowEntity {
    fn base(&self) -> &EntityBase {
        self.arrow.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:arrow" // Same as regular arrow on Bedrock
    }
}

/// Trident entity
///
/// Tridents are thrown and can be retrieved by players.
pub struct TridentEntity {
    /// Base entity data
    base: EntityBase,

    /// Whether the trident is enchanted with loyalty
    loyalty: parking_lot::RwLock<bool>,
}

impl TridentEntity {
    /// Create a new trident entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            loyalty: parking_lot::RwLock::new(false),
        }
    }

    /// Create with position and motion
    pub fn with_position_and_motion(geyser_id: u64, position: Vec3f, motion: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        entity.set_motion(motion);
        entity
    }

    /// Set motion and calculate rotation from it
    pub fn set_motion(&self, motion: Vec3f) {
        self.base.set_motion(motion);

        // Calculate rotation from motion vector (same as arrows)
        let horizontal_speed = (motion.x * motion.x + motion.z * motion.z).sqrt();
        let yaw = (motion.x.atan2(motion.z)).to_degrees();
        let pitch = (motion.y.atan2(horizontal_speed)).to_degrees();

        self.base.set_yaw(yaw);
        self.base.set_pitch(pitch);
        self.base.set_head_yaw(yaw);
    }

    /// Set trident flags from Java metadata
    ///
    /// Bit 2: Has enchantment glint
    /// Bit 0: Critical (inherited from arrow)
    pub fn set_trident_flags(&self, flags: i8) {
        self.base
            .set_flag(EntityFlag::Critical, (flags & 0x01) != 0);
        self.base
            .set_flag(EntityFlag::Enchanted, (flags & 0x04) != 0);
    }

    /// Set loyalty level
    pub fn set_loyalty(&self, level: i32) {
        *self.loyalty.write() = level > 0;
        self.base.set_flag(EntityFlag::ReturnTrident, level > 0);
    }

    /// Spawn the trident entity
    pub fn spawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{AddEntityPacket, EntityProperties};

        let pos = self.base.position();
        let motion = self.base.motion();

        let packet = AddEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
            runtime_entity_id: self.base.geyser_id(),
            identifier: "minecraft:thrown_trident".to_string(),
            entity_type: 0,
            position: (pos.x, pos.y, pos.z),
            motion: (motion.x, motion.y, motion.z),
            rotation: (self.base.pitch(), self.base.yaw()),
            head_rotation: self.base.head_yaw(),
            body_rotation: self.base.yaw(),
            attributes: Vec::new(),
            metadata: self.base.build_entity_data(),
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
        };

        session.send_packet(&packet);
        self.base.set_valid(true);
    }

    /// Despawn the trident entity
    pub fn despawn_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::RemoveEntityPacket;

        let packet = RemoveEntityPacket {
            unique_entity_id: self.base.geyser_id() as i64,
        };
        session.send_packet(&packet);
        self.base.set_valid(false);
    }
}

impl Entity for TridentEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:thrown_trident"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arrow_rotation_from_motion() {
        let arrow = AbstractArrowEntity::new(1, JavaEntityType::Arrow);

        // Arrow moving north (positive Z)
        arrow.set_motion(Vec3f::new(0.0, 0.0, 1.0));
        assert!((arrow.base.yaw() - 0.0).abs() < 0.1);

        // Arrow moving east (positive X)
        arrow.set_motion(Vec3f::new(1.0, 0.0, 0.0));
        assert!((arrow.base.yaw() - 90.0).abs() < 0.1);

        // Arrow moving up
        arrow.set_motion(Vec3f::new(0.0, 1.0, 0.0));
        assert!((arrow.base.pitch() - 90.0).abs() < 0.1);
    }

    #[test]
    fn test_spectral_arrow_flag() {
        let spectral = AbstractArrowEntity::new(1, JavaEntityType::SpectralArrow);
        assert!(spectral.base.get_flag(EntityFlag::Bribed));

        let normal = AbstractArrowEntity::new(2, JavaEntityType::Arrow);
        assert!(!normal.base.get_flag(EntityFlag::Bribed));
    }

    #[test]
    fn test_arrow_critical_flag() {
        let arrow = ArrowEntity::new(1);
        arrow.set_arrow_flags(0x01);
        assert!(arrow.base().get_flag(EntityFlag::Critical));

        arrow.set_arrow_flags(0x00);
        assert!(!arrow.base().get_flag(EntityFlag::Critical));
    }

    #[test]
    fn test_trident_loyalty() {
        let trident = TridentEntity::new(1);

        trident.set_loyalty(3);
        assert!(trident.base.get_flag(EntityFlag::ReturnTrident));

        trident.set_loyalty(0);
        assert!(!trident.base.get_flag(EntityFlag::ReturnTrident));
    }

    #[test]
    fn test_bedrock_entity_types() {
        let arrow = ArrowEntity::new(1);
        assert_eq!(arrow.bedrock_entity_type(), "minecraft:arrow");

        let spectral = SpectralArrowEntity::new(2);
        assert_eq!(spectral.bedrock_entity_type(), "minecraft:arrow");

        let trident = TridentEntity::new(3);
        assert_eq!(trident.bedrock_entity_type(), "minecraft:thrown_trident");
    }
}
