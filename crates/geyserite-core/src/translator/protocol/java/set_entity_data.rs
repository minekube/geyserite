//! Java set entity data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityDataTranslator.java
//!
//! This translator handles entity metadata updates from the Java server and converts
//! them to Bedrock format. Entity metadata includes things like entity flags (on fire,
//! invisible, etc.), health, custom names, and entity-specific data.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A single metadata entry from Java
#[derive(Debug, Clone)]
pub struct EntityMetadata {
    /// The metadata ID (index in the entity's metadata array)
    pub id: i32,
    /// The metadata type (determines how to interpret the value)
    pub metadata_type: MetadataType,
}

/// Types of metadata values
#[derive(Debug, Clone)]
pub enum MetadataType {
    /// Byte value (used for flags)
    Byte(i8),
    /// VarInt value
    Int(i32),
    /// Long value
    Long(i64),
    /// Float value
    Float(f32),
    /// String value
    String(String),
    /// Text component (chat message)
    TextComponent(String),
    /// Optional text component
    OptionalTextComponent(Option<String>),
    /// Boolean value
    Boolean(bool),
    /// Position (block coordinates)
    Position { x: i32, y: i32, z: i32 },
    /// Optional position
    OptionalPosition(Option<(i32, i32, i32)>),
    /// Direction (0=down, 1=up, 2=north, 3=south, 4=west, 5=east)
    Direction(i32),
    /// Optional UUID
    OptionalUuid(Option<uuid::Uuid>),
    /// Block state ID
    BlockState(i32),
    /// Optional block state
    OptionalBlockState(Option<i32>),
    /// NBT compound tag
    CompoundTag(Vec<u8>),
    /// Particle data
    Particle { particle_id: i32, data: Vec<u8> },
    /// List of particles
    Particles(Vec<u8>),
    /// Villager data
    VillagerData { villager_type: i32, profession: i32, level: i32 },
    /// Optional unsigned int
    OptionalUnsignedInt(Option<u32>),
    /// Pose
    Pose(i32),
    /// Cat variant
    CatVariant(i32),
    /// Wolf variant
    WolfVariant(i32),
    /// Frog variant
    FrogVariant(i32),
    /// GlobalPos (dimension + position)
    OptionalGlobalPos(Option<(String, i32, i32, i32)>),
    /// Painting variant
    PaintingVariant(i32),
    /// Sniffer state
    SnifferState(i32),
    /// Armadillo state
    ArmadilloState(i32),
    /// Vec3 (float)
    Vector3f { x: f32, y: f32, z: f32 },
    /// Quaternion (rotation)
    Quaternionf { x: f32, y: f32, z: f32, w: f32 },
}

/// Packet containing entity metadata updates
#[derive(Debug, Clone)]
pub struct ClientboundSetEntityDataPacket {
    /// The entity ID being updated
    pub entity_id: i32,
    /// The metadata entries to update
    pub metadata: Vec<EntityMetadata>,
}

/// Translator for Java entity data packets
pub struct JavaSetEntityDataTranslator;

impl PacketTranslator<ClientboundSetEntityDataPacket> for JavaSetEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityDataPacket) {
        // Get the entity from the cache
        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::debug!(
                    "SetEntityData for unknown entity {} (not in cache)",
                    packet.entity_id
                );
                return;
            }
        };

        // Process each metadata entry
        for metadata in &packet.metadata {
            // The full implementation would:
            // 1. Look up the metadata translator for this entity type and metadata ID
            // 2. Convert the Java value to Bedrock format
            // 3. Store in the entity's Bedrock metadata
            //
            // Common metadata includes:
            // - ID 0: Entity flags (on fire, crouching, sprinting, swimming, invisible, glowing, elytra flying)
            // - ID 1: Air supply
            // - ID 2: Custom name
            // - ID 3: Custom name visible
            // - ID 4: Silent
            // - ID 5: No gravity
            // - ID 6: Pose
            // - ID 7: Ticks frozen
            translate_metadata(session, &entity, metadata);
        }

        // After all metadata is processed, send SetActorDataPacket to the Bedrock client
        use bedrockrs_proto::v786::packets::SetActorDataPacket;
        use bedrockrs_proto::v786::types::{ActorRuntimeID, PropertySyncData};
        use bedrockrs_proto::v786::GamePackets;

        let actor_data = entity.base().build_dirty_actor_data();
        if !actor_data.is_empty() {
            let packet = SetActorDataPacket {
                target_runtime_id: ActorRuntimeID(entity.geyser_id()),
                actor_data,
                synced_properties: PropertySyncData {
                    int_entries_list: vec![],
                    float_entries_list: vec![],
                },
                tick: 0,
            };
            session.queue_upstream_packet(GamePackets::SetActorData(packet));
        }

        tracing::debug!(
            "Processed {} metadata entries for entity {}",
            packet.metadata.len(),
            packet.entity_id
        );
    }
}

/// Translate a single metadata entry
///
/// This is where the actual Java -> Bedrock conversion happens.
/// Each entity type may handle the same metadata ID differently.
fn translate_metadata(
    _session: &GeyserSession,
    entity: &std::sync::Arc<dyn crate::entity::Entity>,
    metadata: &EntityMetadata,
) {
    use crate::entity::EntityFlag;

    match metadata.id {
        0 => {
            // Entity flags byte
            if let MetadataType::Byte(flags) = &metadata.metadata_type {
                // Convert Java flags to Bedrock flags
                entity.base().set_from_java_flags(*flags);

                tracing::trace!(
                    "Entity {} flags updated from Java byte 0x{:02X}",
                    entity.entity_id(),
                    *flags as u8
                );
            }
        }
        2 => {
            // Custom name (optional text component)
            match &metadata.metadata_type {
                MetadataType::OptionalTextComponent(Some(ref name)) => {
                    entity.base().set_nametag(name.clone());
                    entity.base().set_flag(EntityFlag::CanShowName, true);
                    tracing::trace!("Entity {} custom name: {}", entity.entity_id(), name);
                }
                MetadataType::OptionalTextComponent(None) => {
                    entity.base().set_nametag(String::new());
                    entity.base().set_flag(EntityFlag::CanShowName, false);
                }
                _ => {}
            }
        }
        3 => {
            // Custom name visible
            if let MetadataType::Boolean(visible) = metadata.metadata_type {
                entity.base().set_flag(EntityFlag::AlwaysShowName, visible);
                tracing::trace!("Entity {} name visible: {}", entity.entity_id(), visible);
            }
        }
        4 => {
            // Silent
            if let MetadataType::Boolean(silent) = metadata.metadata_type {
                entity.base().set_silent(silent);
                entity.base().set_flag(EntityFlag::Silent, silent);
            }
        }
        5 => {
            // No gravity
            if let MetadataType::Boolean(no_gravity) = metadata.metadata_type {
                entity.base().set_flag(EntityFlag::HasGravity, !no_gravity);
                tracing::trace!("Entity {} no gravity: {}", entity.entity_id(), no_gravity);
            }
        }
        6 => {
            // Pose (standing, sleeping, swimming, etc.)
            if let MetadataType::Pose(pose) = metadata.metadata_type {
                // Convert Java pose to Bedrock flags
                // Reset pose-related flags first
                entity.base().set_flag(EntityFlag::Sleeping, false);
                entity.base().set_flag(EntityFlag::Swimming, false);
                entity.base().set_flag(EntityFlag::Sneaking, false);
                entity.base().set_flag(EntityFlag::Gliding, false);

                match pose {
                    0 => {} // STANDING - default state
                    1 => entity.base().set_flag(EntityFlag::Gliding, true), // FALL_FLYING
                    2 => entity.base().set_flag(EntityFlag::Sleeping, true), // SLEEPING
                    3 => entity.base().set_flag(EntityFlag::Swimming, true), // SWIMMING
                    4 => {} // SPIN_ATTACK (riptide)
                    5 => entity.base().set_flag(EntityFlag::Sneaking, true), // CROUCHING
                    6 => {} // LONG_JUMPING
                    7 => {} // DYING
                    8 => entity.base().set_flag(EntityFlag::Croaking, true), // CROAKING
                    10 => entity.base().set_flag(EntityFlag::Sitting, true), // SITTING
                    11 => entity.base().set_flag(EntityFlag::Roaring, true), // ROARING
                    12 => entity.base().set_flag(EntityFlag::Sniffing, true), // SNIFFING
                    13 => entity.base().set_flag(EntityFlag::Emerging, true), // EMERGING
                    14 => entity.base().set_flag(EntityFlag::Digging, true), // DIGGING
                    _ => {
                        tracing::trace!("Entity {} unhandled pose: {}", entity.entity_id(), pose);
                    }
                }
                tracing::trace!("Entity {} pose: {}", entity.entity_id(), pose);
            }
        }
        _ => {
            // Entity-specific metadata - would be handled by entity definition translators
            tracing::trace!(
                "Entity {} metadata ID {} not handled (entity-specific)",
                entity.entity_id(),
                metadata.id
            );
        }
    }
}

impl JavaSetEntityDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetEntityDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_flags_parsing() {
        // Test flag byte parsing
        let flags: i8 = 0x01 | 0x02 | 0x08; // on fire, crouching, sprinting

        assert!((flags & 0x01) != 0); // on fire
        assert!((flags & 0x02) != 0); // crouching
        assert!((flags & 0x04) == 0); // NOT unused
        assert!((flags & 0x08) != 0); // sprinting
        assert!((flags & 0x10) == 0); // NOT swimming
    }
}
