//! Java add entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//!
//! Handles entity spawning from the Java server.
//! Converts Java spawn packets to Bedrock AddActor/AddItemActor packets.

use std::sync::Arc;

use bedrockrs_proto::v786::packets::{AddActorPacket, AddItemActorPacket, SpawnExperienceOrbPacket};
use bedrockrs_proto::v786::types::{ActorRuntimeID, ActorUniqueID, NetworkItemStackDescriptor, PropertySyncData};
use bedrockrs_proto::v786::GamePackets;
use vek::{Vec2, Vec3};

use geyserite_protocol_java::packets::clientbound::ClientboundAddEntityPacket;

use crate::entity::{Entity, EntityBase, JavaEntityType, Vec3f, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java AddEntity packets to Bedrock AddActor/AddItemActor packets
pub struct JavaAddEntityTranslator;

impl PacketTranslator<ClientboundAddEntityPacket> for JavaAddEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAddEntityPacket) {
        // Look up entity definition
        let definition = match ENTITY_DEFINITIONS.get_by_id(packet.entity_type) {
            Some(def) => def,
            None => {
                tracing::debug!(
                    "Could not find an entity definition for type {}",
                    packet.entity_type
                );
                return;
            }
        };

        let entity_type = match JavaEntityType::from_id(packet.entity_type) {
            Some(t) => t,
            None => {
                tracing::debug!("Unknown Java entity type: {}", packet.entity_type);
                return;
            }
        };

        // Skip Player entities - they are handled separately by JavaAddPlayerTranslator
        if entity_type == JavaEntityType::Player {
            tracing::trace!("Skipping Player entity - handled by separate translator");
            return;
        }

        // Handle Experience Orbs - use SpawnExperienceOrbPacket
        if entity_type == JavaEntityType::ExperienceOrb {
            Self::spawn_experience_orb(session, &packet);
            return;
        }

        // Handle Items - use AddItemActorPacket
        if entity_type == JavaEntityType::Item {
            Self::spawn_item(session, &packet);
            return;
        }

        // Create position/motion/rotation
        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        let motion = Vec3f::new(
            packet.velocity_x as f32,
            packet.velocity_y as f32,
            packet.velocity_z as f32,
        );

        // Get next Geyser entity ID
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Create cached entity
        let entity = Arc::new(CachedEntityWithType::new(
            packet.entity_id,
            geyser_id,
            packet.uuid,
            definition.identifier.to_string(),
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
        ));

        // Cache the entity
        {
            let mut cache = session.entity_cache().write();
            if !cache.spawn_entity(entity.clone()) {
                tracing::debug!("Entity {} already exists in cache", packet.entity_id);
                return;
            }
        }

        // Create and send Bedrock AddActorPacket
        let bedrock_packet = AddActorPacket {
            target_actor_id: ActorUniqueID(geyser_id),
            target_runtime_id: ActorRuntimeID(geyser_id),
            actor_type: definition.identifier.to_string(),
            position: Vec3::new(
                packet.x as f32,
                packet.y as f32 + definition.offset,
                packet.z as f32,
            ),
            velocity: Vec3::new(
                packet.velocity_x as f32,
                packet.velocity_y as f32,
                packet.velocity_z as f32,
            ),
            rotation: Vec2::new(packet.pitch, packet.yaw),
            y_head_rotation: packet.head_yaw,
            y_body_rotation: packet.yaw,
            attributes: Vec::new(), // TODO: Entity attributes
            actor_data: Vec::new(), // TODO: Entity metadata
            synced_properties: PropertySyncData {
                int_entries_list: Vec::new(),
                float_entries_list: Vec::new(),
            },
            actor_links: Vec::new(), // TODO: Entity links (e.g., leash)
        };

        session.queue_upstream_packet(GamePackets::AddActor(bedrock_packet));
        tracing::trace!(
            "Spawned entity {} type {} (geyser: {})",
            packet.entity_id,
            definition.identifier,
            geyser_id
        );

        // TODO: Handle special entity types:
        // - FallingBlock: needs block state mapping
        // - FishingBobber: needs owner player linking
        // - Warden: needs emerging pose if packet.data is Warden { emerging: true }
        // - HangingEntity (ItemFrame, Painting): needs direction handling
    }
}

/// A cached entity with type information
pub struct CachedEntityWithType {
    base: EntityBase,
    entity_type: String,
}

impl CachedEntityWithType {
    pub fn new(
        java_id: i32,
        geyser_id: u64,
        uuid: uuid::Uuid,
        entity_type: String,
        position: Vec3f,
        motion: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_entity_id(java_id);
        base.set_uuid(uuid);
        base.set_motion(motion);
        base.set_rotation(yaw, pitch, head_yaw);

        Self { base, entity_type }
    }

    pub fn entity_type_name(&self) -> &str {
        &self.entity_type
    }
}

impl Entity for CachedEntityWithType {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        // We can't return the dynamic string, so return a placeholder
        // The actual type is stored in entity_type field
        "minecraft:entity"
    }
}

impl JavaAddEntityTranslator {
    /// Spawn an experience orb
    fn spawn_experience_orb(session: &GeyserSession, packet: &ClientboundAddEntityPacket) {
        use geyserite_protocol_java::packets::clientbound::ObjectData;

        // XP value is encoded in the packet.data field as Generic(i32)
        let xp_value = match &packet.data {
            ObjectData::Generic(value) => *value,
            _ => {
                tracing::warn!(
                    "Experience orb {} has unexpected data type: {:?}",
                    packet.entity_id,
                    packet.data
                );
                1 // Default to 1 XP if data is malformed
            }
        };

        let bedrock_packet = SpawnExperienceOrbPacket {
            position: Vec3::new(packet.x as f32, packet.y as f32, packet.z as f32),
            xp_value,
        };

        session.queue_upstream_packet(GamePackets::SpawnExperienceOrb(bedrock_packet));
        tracing::trace!(
            "Spawned experience orb {} with {} XP at ({}, {}, {})",
            packet.entity_id,
            xp_value,
            packet.x,
            packet.y,
            packet.z
        );
    }

    /// Spawn a dropped item entity
    fn spawn_item(session: &GeyserSession, packet: &ClientboundAddEntityPacket) {
        // Get next entity ID
        let geyser_id = session.entity_cache().read().next_entity_id();

        // TODO: The actual item data comes from entity metadata (SetEntityData packet)
        // which arrives after the spawn packet. For now, create a placeholder.
        // In full implementation:
        // 1. Create entity in cache with pending item data
        // 2. Wait for SetEntityData with item slot metadata
        // 3. Then send AddItemActorPacket with proper NetworkItemStackDescriptor
        //
        // For now, we'll send an air item which will be updated when metadata arrives
        let item_descriptor = NetworkItemStackDescriptor::air();

        let bedrock_packet = AddItemActorPacket {
            target_actor_id: ActorUniqueID(geyser_id as i64 as u64),
            target_runtime_id: ActorRuntimeID(geyser_id),
            item: item_descriptor,
            position: Vec3::new(packet.x as f32, packet.y as f32, packet.z as f32),
            velocity: Vec3::new(
                packet.velocity_x as f32,
                packet.velocity_y as f32,
                packet.velocity_z as f32,
            ),
            entity_data: Vec::new(),
            from_fishing: false,
        };

        // Cache the entity so we can update it when metadata arrives
        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        let motion = Vec3f::new(
            packet.velocity_x as f32,
            packet.velocity_y as f32,
            packet.velocity_z as f32,
        );

        let entity = Arc::new(CachedEntityWithType::new(
            packet.entity_id,
            geyser_id,
            packet.uuid,
            "minecraft:item".to_string(),
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
        ));

        {
            let mut cache = session.entity_cache().write();
            cache.spawn_entity(entity);
        }

        session.queue_upstream_packet(GamePackets::AddItemActor(bedrock_packet));
        tracing::trace!(
            "Spawned item entity {} (geyser: {}) at ({}, {}, {})",
            packet.entity_id,
            geyser_id,
            packet.x,
            packet.y,
            packet.z
        );
    }
}
