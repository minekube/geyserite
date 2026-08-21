//! Painting entity
//!
//! Ported from: org/geysermc/geyser/entity/type/PaintingEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/PaintingEntity.java
//!
//! Paintings are special entities that hang on walls.
//! They use AddPaintingPacket instead of AddEntityPacket.

use std::sync::atomic::{AtomicI32, Ordering};

use parking_lot::RwLock;
use uuid::Uuid;

use crate::session::GeyserSession;
use bedrock_protocol_rs::packet::AddPaintingPacket;

use super::base::{Entity, EntityBase, Vec3f};

/// Direction for hanging entities (paintings, item frames)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HangingDirection {
    #[default]
    South = 0,
    West = 1,
    North = 2,
    East = 3,
}

impl HangingDirection {
    /// Convert from Java direction ordinal
    pub fn from_java(ordinal: i32) -> Self {
        match ordinal {
            0 => HangingDirection::South,
            1 => HangingDirection::West,
            2 => HangingDirection::North,
            3 => HangingDirection::East,
            _ => HangingDirection::South,
        }
    }

    /// Convert to Bedrock direction value
    pub fn to_bedrock(self) -> i32 {
        match self {
            HangingDirection::South => 0,
            HangingDirection::West => 1,
            HangingDirection::North => 2,
            HangingDirection::East => 3,
        }
    }
}

/// Painting type/motive with dimensions
///
/// Based on PaintingType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintingType {
    /// Bedrock name for the painting
    pub bedrock_name: &'static str,
    /// Width in blocks
    pub width: i32,
    /// Height in blocks
    pub height: i32,
}

impl PaintingType {
    const fn new(bedrock_name: &'static str, width: i32, height: i32) -> Self {
        Self {
            bedrock_name,
            width,
            height,
        }
    }
}

/// All painting types
///
/// Based on Java's PaintingType enum
pub mod painting_types {
    use super::PaintingType;

    pub const KEBAB: PaintingType = PaintingType::new("Kebab", 1, 1);
    pub const AZTEC: PaintingType = PaintingType::new("Aztec", 1, 1);
    pub const ALBAN: PaintingType = PaintingType::new("Alban", 1, 1);
    pub const AZTEC2: PaintingType = PaintingType::new("Aztec2", 1, 1);
    pub const BOMB: PaintingType = PaintingType::new("Bomb", 1, 1);
    pub const PLANT: PaintingType = PaintingType::new("Plant", 1, 1);
    pub const WASTELAND: PaintingType = PaintingType::new("Wasteland", 1, 1);
    pub const WANDERER: PaintingType = PaintingType::new("Wanderer", 1, 2);
    pub const GRAHAM: PaintingType = PaintingType::new("Graham", 1, 2);
    pub const POOL: PaintingType = PaintingType::new("Pool", 2, 1);
    pub const COURBET: PaintingType = PaintingType::new("Courbet", 2, 1);
    pub const SUNSET: PaintingType = PaintingType::new("Sunset", 2, 1);
    pub const SEA: PaintingType = PaintingType::new("Sea", 2, 1);
    pub const CREEBET: PaintingType = PaintingType::new("Creebet", 2, 1);
    pub const MATCH: PaintingType = PaintingType::new("Match", 2, 2);
    pub const BUST: PaintingType = PaintingType::new("Bust", 2, 2);
    pub const STAGE: PaintingType = PaintingType::new("Stage", 2, 2);
    pub const VOID: PaintingType = PaintingType::new("Void", 2, 2);
    pub const SKULL_AND_ROSES: PaintingType = PaintingType::new("SkullAndRoses", 2, 2);
    pub const WITHER: PaintingType = PaintingType::new("Wither", 2, 2);
    pub const FIGHTERS: PaintingType = PaintingType::new("Fighters", 4, 2);
    pub const SKELETON: PaintingType = PaintingType::new("Skeleton", 4, 3);
    pub const DONKEY_KONG: PaintingType = PaintingType::new("DonkeyKong", 4, 3);
    pub const POINTER: PaintingType = PaintingType::new("Pointer", 4, 4);
    pub const PIGSCENE: PaintingType = PaintingType::new("Pigscene", 4, 4);
    pub const BURNING_SKULL: PaintingType = PaintingType::new("BurningSkull", 4, 4);
    pub const EARTH: PaintingType = PaintingType::new("Earth", 2, 2);
    pub const WIND: PaintingType = PaintingType::new("Wind", 2, 2);
    pub const WATER: PaintingType = PaintingType::new("Water", 2, 2);
    pub const FIRE: PaintingType = PaintingType::new("Fire", 2, 2);
    pub const MEDITATIVE: PaintingType = PaintingType::new("meditative", 1, 1);
    pub const PRAIRIE_RIDE: PaintingType = PaintingType::new("prairie_ride", 1, 2);
    pub const BAROQUE: PaintingType = PaintingType::new("baroque", 2, 2);
    pub const HUMBLE: PaintingType = PaintingType::new("humble", 2, 2);
    pub const UNPACKED: PaintingType = PaintingType::new("unpacked", 4, 4);
    pub const BACKYARD: PaintingType = PaintingType::new("backyard", 3, 4);
    pub const BOUQUET: PaintingType = PaintingType::new("bouquet", 3, 3);
    pub const CAVEBIRD: PaintingType = PaintingType::new("cavebird", 3, 3);
    pub const CHANGING: PaintingType = PaintingType::new("changing", 4, 2);
    pub const COTAN: PaintingType = PaintingType::new("cotan", 3, 3);
    pub const ENDBOSS: PaintingType = PaintingType::new("endboss", 3, 3);
    pub const FERN: PaintingType = PaintingType::new("fern", 3, 3);
    pub const FINDING: PaintingType = PaintingType::new("finding", 4, 2);
    pub const LOWMIST: PaintingType = PaintingType::new("lowmist", 4, 2);
    pub const ORB: PaintingType = PaintingType::new("orb", 4, 4);
    pub const OWLEMONS: PaintingType = PaintingType::new("owlemons", 3, 3);
    pub const PASSAGE: PaintingType = PaintingType::new("passage", 4, 2);
    pub const POND: PaintingType = PaintingType::new("pond", 3, 4);
    pub const SUNFLOWERS: PaintingType = PaintingType::new("sunflowers", 3, 3);
    pub const TIDES: PaintingType = PaintingType::new("tides", 3, 3);
    pub const DENNIS: PaintingType = PaintingType::new("dennis", 3, 3);

    /// All painting types in order (by registry ID)
    pub static ALL: &[PaintingType] = &[
        KEBAB,
        AZTEC,
        ALBAN,
        AZTEC2,
        BOMB,
        PLANT,
        WASTELAND,
        WANDERER,
        GRAHAM,
        POOL,
        COURBET,
        SUNSET,
        SEA,
        CREEBET,
        MATCH,
        BUST,
        STAGE,
        VOID,
        SKULL_AND_ROSES,
        WITHER,
        FIGHTERS,
        SKELETON,
        DONKEY_KONG,
        POINTER,
        PIGSCENE,
        BURNING_SKULL,
        EARTH,
        WIND,
        WATER,
        FIRE,
        MEDITATIVE,
        PRAIRIE_RIDE,
        BAROQUE,
        HUMBLE,
        UNPACKED,
        BACKYARD,
        BOUQUET,
        CAVEBIRD,
        CHANGING,
        COTAN,
        ENDBOSS,
        FERN,
        FINDING,
        LOWMIST,
        ORB,
        OWLEMONS,
        PASSAGE,
        POND,
        SUNFLOWERS,
        TIDES,
        DENNIS,
    ];

    /// Get painting type by registry ID
    pub fn by_id(id: i32) -> Option<PaintingType> {
        ALL.get(id as usize).copied()
    }

    /// Get painting type by name (lowercase key)
    pub fn by_name(name: &str) -> PaintingType {
        match name {
            "kebab" => KEBAB,
            "aztec" => AZTEC,
            "alban" => ALBAN,
            "aztec2" => AZTEC2,
            "bomb" => BOMB,
            "plant" => PLANT,
            "wasteland" => WASTELAND,
            "wanderer" => WANDERER,
            "graham" => GRAHAM,
            "pool" => POOL,
            "courbet" => COURBET,
            "sunset" => SUNSET,
            "sea" => SEA,
            "creebet" => CREEBET,
            "match" => MATCH,
            "bust" => BUST,
            "stage" => STAGE,
            "void" => VOID,
            "skull_and_roses" => SKULL_AND_ROSES,
            "wither" => WITHER,
            "fighters" => FIGHTERS,
            "skeleton" => SKELETON,
            "donkey_kong" => DONKEY_KONG,
            "pointer" => POINTER,
            "pigscene" => PIGSCENE,
            "burning_skull" => BURNING_SKULL,
            "earth" => EARTH,
            "wind" => WIND,
            "water" => WATER,
            "fire" => FIRE,
            "meditative" => MEDITATIVE,
            "prairie_ride" => PRAIRIE_RIDE,
            "baroque" => BAROQUE,
            "humble" => HUMBLE,
            "unpacked" => UNPACKED,
            "backyard" => BACKYARD,
            "bouquet" => BOUQUET,
            "cavebird" => CAVEBIRD,
            "changing" => CHANGING,
            "cotan" => COTAN,
            "endboss" => ENDBOSS,
            "fern" => FERN,
            "finding" => FINDING,
            "lowmist" => LOWMIST,
            "orb" => ORB,
            "owlemons" => OWLEMONS,
            "passage" => PASSAGE,
            "pond" => POND,
            "sunflowers" => SUNFLOWERS,
            "tides" => TIDES,
            "dennis" => DENNIS,
            _ => KEBAB, // Default fallback
        }
    }
}

/// Offset for painting placement
const OFFSET: f64 = -0.46875;

/// Painting entity
///
/// Paintings are special entities that use AddPaintingPacket for spawning.
/// They don't spawn until both the painting type and direction are known.
pub struct PaintingEntity {
    /// Base entity data
    base: EntityBase,
    /// Painting variant/type ID (-1 = unknown)
    painting_id: AtomicI32,
    /// Direction the painting faces
    direction: RwLock<HangingDirection>,
    /// Whether to use post-1.18 position logic
    emulate_post_1_18_logic: bool,
}

impl PaintingEntity {
    /// Create a new painting entity
    pub fn new(
        geyser_id: u64,
        entity_id: i32,
        uuid: Uuid,
        position: Vec3f,
        emulate_post_1_18_logic: bool,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_entity_id(entity_id);
        base.set_uuid(uuid);

        Self {
            base,
            painting_id: AtomicI32::new(-1),
            direction: RwLock::new(HangingDirection::South),
            emulate_post_1_18_logic,
        }
    }

    /// Set the direction the painting faces
    ///
    /// If painting type is already set, this will spawn/respawn the painting.
    pub fn set_direction(&self, direction: HangingDirection, session: &GeyserSession) {
        *self.direction.write() = direction;
        self.update_painting(session);
    }

    /// Set the painting type by registry ID
    ///
    /// If direction is already set, this will spawn/respawn the painting.
    pub fn set_painting_type(&self, id: i32, session: &GeyserSession) {
        self.painting_id.store(id, Ordering::Release);
        self.update_painting(session);
    }

    /// Get the current painting type
    pub fn painting_type(&self) -> Option<PaintingType> {
        let id = self.painting_id.load(Ordering::Acquire);
        if id < 0 {
            None
        } else {
            painting_types::by_id(id)
        }
    }

    /// Set painting type ID without triggering spawn
    ///
    /// Use this when loading saved data or in tests. For normal gameplay,
    /// use `set_painting_type()` which also sends packets.
    pub fn set_painting_type_raw(&self, id: i32) {
        self.painting_id.store(id, Ordering::Release);
    }

    /// Set direction without triggering spawn
    ///
    /// Use this when loading saved data or in tests. For normal gameplay,
    /// use `set_direction()` which also sends packets.
    pub fn set_direction_raw(&self, direction: HangingDirection) {
        *self.direction.write() = direction;
    }

    /// Spawn or update the painting
    ///
    /// Called when painting type or direction is set. Despawns existing painting
    /// if valid, then spawns with current type and direction.
    fn update_painting(&self, session: &GeyserSession) {
        let painting_id = self.painting_id.load(Ordering::Acquire);
        if painting_id < 0 {
            return; // Wait for painting type
        }

        // If already spawned, despawn first
        if self.base.is_valid() {
            self.despawn(session);
        }

        let Some(painting_type) = painting_types::by_id(painting_id) else {
            tracing::warn!("Unknown painting type ID: {}", painting_id);
            return;
        };

        // Create and send the AddPaintingPacket
        let position = self.fix_offset(painting_type);
        let direction = *self.direction.read();

        let packet = AddPaintingPacket::new(
            self.base.geyser_id() as i64,
            self.base.geyser_id(),
            bedrock_protocol_rs::types::Vector3f::new(position.x, position.y, position.z),
            direction.to_bedrock(),
            painting_type.bedrock_name,
        );
        session.send_packet(&packet);

        self.base.set_valid(true);

        tracing::debug!(
            "Spawned painting '{}' at {:?} facing {:?}",
            painting_type.bedrock_name,
            position,
            direction
        );
    }

    /// Despawn this painting entity
    pub fn despawn(&self, session: &GeyserSession) {
        if !self.base.is_valid() {
            return;
        }

        use bedrock_protocol_rs::packet::RemoveEntityPacket;
        let packet = RemoveEntityPacket::new(self.base.geyser_id() as i64);
        session.send_packet(&packet);

        self.base.set_valid(false);
        tracing::debug!("Despawned painting {}", self.base.geyser_id());
    }

    /// Calculate the adjusted position for the painting
    fn fix_offset(&self, painting_type: PaintingType) -> Vec3f {
        let mut position = self.base.position();

        // ViaVersion already adds the offset for us on older versions
        if self.emulate_post_1_18_logic {
            position = Vec3f::new(position.x + 0.5, position.y + 0.5, position.z + 0.5);
        }

        let width_offset = if painting_type.width > 1 && painting_type.width != 3 {
            0.5
        } else {
            0.0
        };
        let height_offset = if painting_type.height > 1 && painting_type.height != 3 {
            0.5
        } else {
            0.0
        };

        let direction = *self.direction.read();
        match direction {
            HangingDirection::South => Vec3f::new(
                position.x + width_offset as f32,
                position.y + height_offset as f32,
                position.z + OFFSET as f32,
            ),
            HangingDirection::West => Vec3f::new(
                position.x - OFFSET as f32,
                position.y + height_offset as f32,
                position.z + width_offset as f32,
            ),
            HangingDirection::North => Vec3f::new(
                position.x - width_offset as f32,
                position.y + height_offset as f32,
                position.z - OFFSET as f32,
            ),
            HangingDirection::East => Vec3f::new(
                position.x + OFFSET as f32,
                position.y + height_offset as f32,
                position.z - width_offset as f32,
            ),
        }
    }

    /// Create the AddPaintingPacket to spawn this entity
    pub fn create_spawn_packet(&self) -> Option<AddPaintingPacket> {
        let painting_type = self.painting_type()?;
        let position = self.fix_offset(painting_type);
        let direction = *self.direction.read();

        Some(AddPaintingPacket::new(
            self.base.geyser_id() as i64,
            self.base.geyser_id(),
            bedrock_protocol_rs::types::Vector3f::new(position.x, position.y, position.z),
            direction.to_bedrock(),
            painting_type.bedrock_name,
        ))
    }

    /// Spawn the painting entity on the session
    pub fn spawn(&self, session: &GeyserSession) {
        if let Some(packet) = self.create_spawn_packet() {
            session.send_packet(&packet);
            self.base.set_valid(true);
            tracing::debug!(
                "Spawned painting {} at {:?}",
                self.painting_type()
                    .map(|p| p.bedrock_name)
                    .unwrap_or("unknown"),
                self.base.position()
            );
        }
    }
}

impl Entity for PaintingEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &str {
        "minecraft:painting"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_painting_types() {
        assert_eq!(painting_types::KEBAB.width, 1);
        assert_eq!(painting_types::KEBAB.height, 1);
        assert_eq!(painting_types::FIGHTERS.width, 4);
        assert_eq!(painting_types::FIGHTERS.height, 2);
    }

    #[test]
    fn test_painting_type_by_id() {
        let painting = painting_types::by_id(0);
        assert!(painting.is_some());
        assert_eq!(painting.unwrap().bedrock_name, "Kebab");
    }

    #[test]
    fn test_painting_type_by_name() {
        let painting = painting_types::by_name("skull_and_roses");
        assert_eq!(painting.bedrock_name, "SkullAndRoses");
    }

    #[test]
    fn test_hanging_direction() {
        assert_eq!(HangingDirection::from_java(0), HangingDirection::South);
        assert_eq!(HangingDirection::from_java(1), HangingDirection::West);
        assert_eq!(HangingDirection::from_java(2), HangingDirection::North);
        assert_eq!(HangingDirection::from_java(3), HangingDirection::East);
    }

    #[test]
    fn test_painting_entity_creation() {
        let entity = PaintingEntity::new(1, 100, Uuid::nil(), Vec3f::new(10.0, 64.0, 20.0), true);
        assert_eq!(entity.base.geyser_id(), 1);
        assert_eq!(entity.base.entity_id(), 100);
        assert!(entity.painting_type().is_none());
    }

    #[test]
    fn test_set_painting_type() {
        let entity = PaintingEntity::new(1, 100, Uuid::nil(), Vec3f::new(10.0, 64.0, 20.0), true);
        entity.set_painting_type_raw(0);
        assert_eq!(entity.painting_type().unwrap().bedrock_name, "Kebab");
    }

    #[test]
    fn test_create_spawn_packet() {
        let entity = PaintingEntity::new(42, 100, Uuid::nil(), Vec3f::new(10.0, 64.0, 20.0), true);
        // No painting type set yet - should return None
        assert!(entity.create_spawn_packet().is_none());

        // Set painting type and direction
        entity.set_painting_type_raw(0); // Kebab
        entity.set_direction_raw(HangingDirection::North);

        let packet = entity.create_spawn_packet();
        assert!(packet.is_some());

        let packet = packet.unwrap();
        assert_eq!(packet.unique_entity_id, 42);
        assert_eq!(packet.runtime_entity_id, 42);
        assert_eq!(packet.motive, "Kebab");
        assert_eq!(packet.direction, 2); // North = 2
    }
}
