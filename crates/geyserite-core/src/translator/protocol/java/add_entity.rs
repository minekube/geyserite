//! Java add entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//!
//! Handles entity spawning from the Java server.
//! Converts Java spawn packets to Bedrock AddEntityPacket/AddItemEntityPacket packets.

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, AddItemEntityPacket, EntityLinkData, EntityLinkType, EntityProperties, ItemData,
    SpawnExperienceOrbPacket,
};
use bedrock_protocol_rs::types::EntityDataMap;

use geyserite_protocol_java::packets::clientbound::{ClientboundAddEntityPacket, Direction, ObjectData};

use crate::entity::{Entity, EntityBase, EntityFlag, JavaEntityType, PlayerEntity, Vec3f, ENTITY_DEFINITIONS};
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
                tracing::info!(
                    "[ENTITY] Could not find entity definition for type id={}",
                    packet.entity_type
                );
                return;
            }
        };

        let entity_type = match JavaEntityType::from_id(packet.entity_type) {
            Some(t) => t,
            None => {
                tracing::info!("[ENTITY] Unknown Java entity type id={}", packet.entity_type);
                return;
            }
        };

        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        let motion = Vec3f::new(
            packet.velocity_x as f32,
            packet.velocity_y as f32,
            packet.velocity_z as f32,
        );

        // Handle PLAYER entities - they are spawned differently
        if entity_type == JavaEntityType::Player {
            Self::handle_player_spawn(session, &packet, position, motion);
            return;
        }

        // Handle Experience Orbs - use SpawnExperienceOrbPacket
        if entity_type == JavaEntityType::ExperienceOrb {
            Self::spawn_experience_orb(session, &packet);
            return;
        }

        // Handle Items - use AddItemEntityPacket
        if entity_type == JavaEntityType::Item {
            Self::spawn_item(session, &packet);
            return;
        }

        // Handle FishingBobber - needs owner player linking
        if entity_type == JavaEntityType::FishingBobber {
            if !Self::spawn_fishing_bobber(session, &packet, definition, position, motion) {
                return;
            }
            return;
        }

        // Handle Item Frames - they're entities in Java but block entities in Bedrock
        if entity_type == JavaEntityType::ItemFrame || entity_type == JavaEntityType::GlowItemFrame {
            Self::spawn_item_frame(session, &packet, entity_type == JavaEntityType::GlowItemFrame);
            return;
        }

        // Get next Geyser entity ID
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Create cached entity
        let entity = Arc::new(CachedEntityWithType::with_living(
            packet.entity_id,
            geyser_id,
            packet.uuid,
            definition.identifier,
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
            entity_type.is_living(),
        ));

        // Handle HangingEntity direction (Painting - item frames handled separately)
        if entity_type == JavaEntityType::Painting {
            if let ObjectData::Direction(direction) = &packet.data {
                entity.set_hanging_direction(*direction);
            }
        }

        // Handle FallingBlock block state
        if entity_type == JavaEntityType::FallingBlock {
            if let ObjectData::FallingBlock { block_state } = &packet.data {
                entity.set_block_state(*block_state);
            }
        }

        // Handle Warden emerging pose
        if entity_type == JavaEntityType::Warden {
            if let ObjectData::Warden { emerging } = &packet.data {
                if *emerging {
                    entity.base.set_flag(EntityFlag::Emerging, true);
                }
            }
        }

        // Cache the entity
        {
            let cache = session.entity_cache().write();
            if !cache.spawn_entity(entity.clone()) {
                tracing::debug!("Entity {} already exists in cache", packet.entity_id);
                return;
            }
        }

        // Build entity metadata
        let mut metadata = entity.base.build_entity_data();

        // For falling blocks, add block runtime ID to metadata
        if entity_type == JavaEntityType::FallingBlock {
            if let ObjectData::FallingBlock { block_state } = &packet.data {
                // VARIANT metadata (id=2) holds the block runtime ID
                use bedrock_protocol_rs::types::EntityDataValue;
                metadata.entries.insert(2, EntityDataValue::Int(*block_state));
            }
        }

        // Create and send Bedrock AddEntityPacket
        let bedrock_packet = AddEntityPacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            identifier: definition.identifier.to_string(),
            entity_type: 0, // Not used in v313+
            position: (
                packet.x as f32,
                packet.y as f32 + definition.offset,
                packet.z as f32,
            ),
            motion: (
                packet.velocity_x as f32,
                packet.velocity_y as f32,
                packet.velocity_z as f32,
            ),
            rotation: (packet.pitch, packet.yaw),
            head_rotation: packet.head_yaw,
            body_rotation: packet.yaw,
            attributes: Vec::new(),
            metadata,
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
        };

        session.send_packet(&bedrock_packet);
        tracing::info!(
            "[ENTITY] Spawned entity java_id={} type={} (geyser_id={})",
            packet.entity_id,
            definition.identifier,
            geyser_id
        );
    }
}

/// A cached entity with type information
pub struct CachedEntityWithType {
    base: EntityBase,
    /// The Bedrock entity type identifier (e.g. "minecraft:zombie")
    entity_type: &'static str,
    /// Whether this is a living entity (mob, animal, player, etc.)
    is_living: bool,
    /// For hanging entities (item frames, paintings): direction they face
    hanging_direction: parking_lot::RwLock<Option<Direction>>,
    /// For falling blocks: block state ID
    block_state: parking_lot::RwLock<Option<i32>>,
    /// Equipment slots for living entities
    equipment: parking_lot::RwLock<std::collections::HashMap<crate::entity::EquipmentSlot, crate::inventory::GeyserItemStack>>,
}

impl CachedEntityWithType {
    pub fn new(
        java_id: i32,
        geyser_id: u64,
        uuid: uuid::Uuid,
        entity_type: &'static str,
        position: Vec3f,
        motion: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        Self::with_living(java_id, geyser_id, uuid, entity_type, position, motion, yaw, pitch, head_yaw, false)
    }

    pub fn with_living(
        java_id: i32,
        geyser_id: u64,
        uuid: uuid::Uuid,
        entity_type: &'static str,
        position: Vec3f,
        motion: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        is_living: bool,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_entity_id(java_id);
        base.set_uuid(uuid);
        base.set_motion(motion);
        base.set_rotation(yaw, pitch, head_yaw);

        Self {
            base,
            entity_type,
            is_living,
            hanging_direction: parking_lot::RwLock::new(None),
            block_state: parking_lot::RwLock::new(None),
            equipment: parking_lot::RwLock::new(std::collections::HashMap::new()),
        }
    }

    pub fn entity_type_name(&self) -> &'static str {
        self.entity_type
    }

    /// Set the hanging direction for item frames and paintings
    pub fn set_hanging_direction(&self, direction: Direction) {
        *self.hanging_direction.write() = Some(direction);
    }

    /// Get the hanging direction
    pub fn hanging_direction(&self) -> Option<Direction> {
        *self.hanging_direction.read()
    }

    /// Set the block state for falling blocks
    pub fn set_block_state(&self, state: i32) {
        *self.block_state.write() = Some(state);
    }

    /// Get the block state
    pub fn block_state(&self) -> Option<i32> {
        *self.block_state.read()
    }
}

impl Entity for CachedEntityWithType {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.entity_type
    }

    fn is_living_entity(&self) -> bool {
        self.is_living
    }

    fn set_equipment_slot(
        &self,
        slot: crate::entity::EquipmentSlot,
        item: crate::inventory::GeyserItemStack,
    ) -> bool {
        if !self.is_living {
            return false;
        }
        self.equipment.write().insert(slot, item);
        true
    }

    fn update_main_hand(&self, session: &GeyserSession) {
        if !self.is_living {
            return;
        }
        let item = self.equipment.read()
            .get(&crate::entity::EquipmentSlot::MainHand)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        use crate::entity::living::item_to_item_data_with_session;
        use bedrock_protocol_rs::packet::MobEquipmentPacket;
        let packet = MobEquipmentPacket::new(self.base.geyser_id(), item_to_item_data_with_session(session, &item))
            .with_inventory_slot(0)
            .with_hotbar_slot(0)
            .with_container_id(0);
        session.send_packet(&packet);
    }

    fn update_off_hand(&self, session: &GeyserSession) {
        if !self.is_living {
            return;
        }
        let item = self.equipment.read()
            .get(&crate::entity::EquipmentSlot::OffHand)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        use crate::entity::living::item_to_item_data_with_session;
        use bedrock_protocol_rs::packet::MobEquipmentPacket;
        let packet = MobEquipmentPacket::new(self.base.geyser_id(), item_to_item_data_with_session(session, &item))
            .with_inventory_slot(0)
            .with_hotbar_slot(0)
            .with_container_id(119);
        session.send_packet(&packet);
    }

    fn update_armor(&self, _session: &GeyserSession) {
        // TODO: MobArmorEquipmentPacket not yet implemented in bedrock-protocol-rs
    }
}

impl JavaAddEntityTranslator {
    /// Handle player entity spawning
    ///
    /// Players are handled differently - they must exist in the player list first,
    /// then we update their position and spawn them.
    fn handle_player_spawn(
        session: &GeyserSession,
        packet: &ClientboundAddEntityPacket,
        position: Vec3f,
        motion: Vec3f,
    ) {
        // Check if this is the session player's own entity
        if packet.uuid == session.player_entity().uuid() {
            // Server is sending a fake version of the current player
            let geyser_id = session.entity_cache().read().next_entity_id();
            let player = Arc::new(PlayerEntity::with_position(
                geyser_id,
                session.player_entity().uuid(),
                position,
                Some(session.username()),
                None, // No textures property for fake player
            ));
            player.set_entity_id(packet.entity_id);
            player.set_motion(motion);
            player.set_rotation(packet.yaw, packet.pitch, packet.head_yaw);
            player.send_player(session);
            return;
        }

        // Look up existing player from player list
        let player = session.entity_cache().read().get_player_entity(&packet.uuid);

        if let Some(player) = player {
            // Update the player entity with spawn data
            player.set_entity_id(packet.entity_id);
            player.set_position(position);
            player.set_motion(motion);
            player.set_rotation(packet.yaw, packet.pitch, packet.head_yaw);

            // Spawn the player
            player.send_player(session);
        } else {
            tracing::error!(
                "Received add entity packet for player {} but player not in player list",
                packet.uuid
            );
        }
    }

    /// Spawn an experience orb
    fn spawn_experience_orb(session: &GeyserSession, packet: &ClientboundAddEntityPacket) {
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
            position: (packet.x as f32, packet.y as f32, packet.z as f32),
            amount: xp_value,
        };

        session.send_packet(&bedrock_packet);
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

        // Item data comes from entity metadata (SetEntityData packet) which arrives later.
        // Send air item now - it will be updated when metadata arrives.
        let item_data = ItemData::air();

        let bedrock_packet = AddItemEntityPacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            item_in_hand: item_data,
            position: (packet.x as f32, packet.y as f32, packet.z as f32),
            motion: (
                packet.velocity_x as f32,
                packet.velocity_y as f32,
                packet.velocity_z as f32,
            ),
            metadata: EntityDataMap::default(),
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
            "minecraft:item",
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
        ));

        {
            let cache = session.entity_cache().write();
            cache.spawn_entity(entity);
        }

        session.send_packet(&bedrock_packet);
        tracing::trace!(
            "Spawned item entity {} (geyser: {}) at ({}, {}, {})",
            packet.entity_id,
            geyser_id,
            packet.x,
            packet.y,
            packet.z
        );
    }

    /// Spawn a fishing bobber with owner linking
    ///
    /// Returns true if spawned successfully, false if owner not found.
    fn spawn_fishing_bobber(
        session: &GeyserSession,
        packet: &ClientboundAddEntityPacket,
        definition: &crate::entity::EntityDefinition,
        position: Vec3f,
        motion: Vec3f,
    ) -> bool {
        // Extract owner entity ID from projectile data
        let owner_id = match &packet.data {
            ObjectData::Projectile { owner_id } => *owner_id,
            _ => {
                tracing::warn!(
                    "Fishing bobber {} has no owner data: {:?}",
                    packet.entity_id,
                    packet.data
                );
                return false;
            }
        };

        // Look up owner entity - must be a player (includes session player check)
        let owner_geyser_id = match session.get_entity_by_java_id(owner_id) {
            Some(entity) => entity.geyser_id(),
            None => {
                tracing::debug!(
                    "Fishing bobber {} owner {} not found, skipping spawn",
                    packet.entity_id,
                    owner_id
                );
                return false;
            }
        };

        // Get next Geyser entity ID
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Create cached entity
        let entity = Arc::new(CachedEntityWithType::with_living(
            packet.entity_id,
            geyser_id,
            packet.uuid,
            definition.identifier,
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
            false, // Fishing bobbers are not living entities
        ));

        // Cache the entity
        {
            let cache = session.entity_cache().write();
            if !cache.spawn_entity(entity.clone()) {
                tracing::debug!("Entity {} already exists in cache", packet.entity_id);
                return false;
            }
        }

        // Create entity link to owner (fishing line)
        let link = EntityLinkData::new(geyser_id as i64, owner_geyser_id as i64, EntityLinkType::Rider);

        // Create and send Bedrock AddEntityPacket with link
        let bedrock_packet = AddEntityPacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            identifier: definition.identifier.to_string(),
            entity_type: 0,
            position: (
                packet.x as f32,
                packet.y as f32 + definition.offset,
                packet.z as f32,
            ),
            motion: (
                packet.velocity_x as f32,
                packet.velocity_y as f32,
                packet.velocity_z as f32,
            ),
            rotation: (packet.pitch, packet.yaw),
            head_rotation: packet.head_yaw,
            body_rotation: packet.yaw,
            attributes: Vec::new(),
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            entity_links: vec![link],
        };

        session.send_packet(&bedrock_packet);
        tracing::trace!(
            "Spawned fishing bobber {} (geyser: {}) owned by {}",
            packet.entity_id,
            geyser_id,
            owner_id
        );

        true
    }

    /// Spawn an item frame as a block entity
    ///
    /// Item frames are entities in Java but block entities in Bedrock.
    /// We create an ItemFrameEntity and add it to the item frame cache.
    fn spawn_item_frame(
        session: &GeyserSession,
        packet: &ClientboundAddEntityPacket,
        is_glow: bool,
    ) {
        use crate::entity::item_frame::{BlockPos, ItemFrameEntity};
        use geyserite_protocol_java::packets::clientbound::Direction;

        // Get the direction from object data
        let direction = match &packet.data {
            ObjectData::Direction(dir) => *dir,
            _ => {
                tracing::warn!(
                    "Item frame {} has no direction data: {:?}",
                    packet.entity_id,
                    packet.data
                );
                Direction::South // Default to South if no direction
            }
        };

        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Create the item frame entity
        let item_frame = Arc::new(ItemFrameEntity::new(
            geyser_id,
            packet.entity_id,
            packet.uuid,
            position,
            is_glow,
        ));

        // Set the direction
        item_frame.set_direction(direction);

        // Add to item frame cache
        let block_pos = BlockPos::from_position(position);
        {
            let mut cache = session.item_frame_cache().write();
            cache.insert(block_pos, item_frame.clone());
        }

        // Spawn the item frame (sends block update packets)
        item_frame.spawn(session);

        tracing::debug!(
            "Spawned {} item frame {} at {:?} facing {:?}",
            if is_glow { "glow" } else { "regular" },
            packet.entity_id,
            block_pos,
            direction
        );
    }
}
