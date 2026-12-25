//! Java set entity data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetEntityDataTranslator.java
//!
//! This translator handles entity metadata updates from the Java server and converts
//! them to Bedrock format. Entity metadata includes things like entity flags (on fire,
//! invisible, etc.), health, custom names, and entity-specific data.

use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::text::convert_message_raw;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetEntityDataPacket;

/// A single metadata entry from Java (internal representation)
#[derive(Debug, Clone)]
pub struct EntityMetadata {
    /// The metadata ID (index in the entity's metadata array)
    pub id: i32,
    /// The metadata type (determines how to interpret the value)
    pub metadata_type: MetadataType,
}

impl EntityMetadata {
    /// Convert from protocol packet entry
    pub fn from_protocol(entry: &geyserite_protocol_java::packets::EntityMetadataEntry) -> Self {
        use geyserite_protocol_java::packets::EntityMetadataValue;

        let metadata_type = match &entry.value {
            EntityMetadataValue::Byte(v) => MetadataType::Byte(*v),
            EntityMetadataValue::Int(v) => MetadataType::Int(*v),
            EntityMetadataValue::Long(v) => MetadataType::Long(*v),
            EntityMetadataValue::Float(v) => MetadataType::Float(*v),
            EntityMetadataValue::String(v) => MetadataType::String(v.clone()),
            EntityMetadataValue::Component(v) => MetadataType::TextComponent(v.clone()),
            EntityMetadataValue::OptionalComponent(v) => MetadataType::OptionalTextComponent(v.clone()),
            EntityMetadataValue::Boolean(v) => MetadataType::Boolean(*v),
            EntityMetadataValue::BlockPos { x, y, z } => MetadataType::Position { x: *x, y: *y, z: *z },
            EntityMetadataValue::OptionalBlockPos(v) => MetadataType::OptionalPosition(*v),
            EntityMetadataValue::Direction(v) => MetadataType::Direction(*v),
            EntityMetadataValue::OptionalUuid(v) => MetadataType::OptionalUuid(*v),
            EntityMetadataValue::BlockState(v) => MetadataType::BlockState(*v),
            EntityMetadataValue::OptionalBlockState(v) => MetadataType::OptionalBlockState(*v),
            EntityMetadataValue::VillagerData { villager_type, profession, level } => {
                MetadataType::VillagerData {
                    villager_type: *villager_type,
                    profession: *profession,
                    level: *level,
                }
            }
            EntityMetadataValue::OptionalUnsignedInt(v) => {
                MetadataType::OptionalUnsignedInt(v.map(|x| x as u32))
            }
            EntityMetadataValue::Pose(v) => MetadataType::Pose(*v),
            EntityMetadataValue::Variant(v) => MetadataType::Int(*v), // Cat/Wolf/Frog variants etc
            EntityMetadataValue::Vector3 { x, y, z } => MetadataType::Vector3f { x: *x, y: *y, z: *z },
            EntityMetadataValue::Quaternion { x, y, z, w } => {
                MetadataType::Quaternionf { x: *x, y: *y, z: *z, w: *w }
            }
            EntityMetadataValue::OptionalGlobalPos(v) => {
                MetadataType::OptionalGlobalPos(v.clone())
            }
            EntityMetadataValue::Rotations { x, y, z } => MetadataType::Vector3f { x: *x, y: *y, z: *z },
            EntityMetadataValue::ItemStack(v) => MetadataType::ItemStack(v.clone()),
            _ => MetadataType::Int(0), // Fallback for unhandled types
        };

        Self {
            id: entry.id as i32,
            metadata_type,
        }
    }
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
    /// Java item stack metadata.
    ItemStack(geyserite_protocol_java::packets::ItemStackJava),
}

/// Translator for Java entity data packets
pub struct JavaSetEntityDataTranslator;

impl PacketTranslator<ClientboundSetEntityDataPacket> for JavaSetEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetEntityDataPacket) {
        // Check if this is the session player first
        if session.is_session_player(packet.entity_id) {
            // Handle session player metadata
            let player = session.player_entity();
            let entity_type = crate::entity::JavaEntityType::Player;

            for entry in &packet.metadata {
                let metadata = EntityMetadata::from_protocol(entry);
                translate_metadata_for_player(session, player, entity_type, &metadata);
            }

            // Send updated metadata to Bedrock client
            use bedrock_protocol_rs::packet::{SetEntityDataPacket, EntityProperties};
            let metadata = player.base().build_dirty_entity_data();
            if !metadata.entries.is_empty() || metadata.flags != 0 {
                let packet = SetEntityDataPacket {
                    runtime_entity_id: player.geyser_id(),
                    metadata,
                    tick: 0,
                    properties: EntityProperties::default(),
                };
                session.send_packet(&packet);
            }

            tracing::debug!(
                "Processed {} metadata entries for session player (entity {})",
                packet.metadata.len(),
                packet.entity_id
            );
            return;
        }

        // Get the entity from cache
        let entity = match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::debug!(
                    "SetEntityData for unknown entity {} (not in cache)",
                    packet.entity_id
                );
                return;
            }
        };

        // Get the Java entity type for entity-specific metadata translation
        let entity_type = entity.java_entity_type();

        // Track whether health metadata (ID 9) was received
        let mut has_health_metadata = false;

        // Convert protocol entries to internal representation and process each
        for entry in &packet.metadata {
            let metadata = EntityMetadata::from_protocol(entry);
            if metadata.id == 9 {
                has_health_metadata = true;
            }
            if let Some(java_type) = entity_type {
                translate_metadata(session, &entity, java_type, &metadata);
            } else {
                translate_metadata_common(session, &entity, &metadata);
            }
        }

        // If health metadata was received, always send UpdateAttributesPacket
        // (Java's LivingEntity.setHealth always sends this)
        if has_health_metadata && entity.is_living_entity() {
            use bedrock_protocol_rs::packet::{UpdateAttributesPacket, AttributeData};
            let health = entity.health();
            let max_health = entity.max_health().max(1.0);
            let health_attr = AttributeData {
                name: "minecraft:health".to_string(),
                minimum: 0.0,
                maximum: max_health,
                value: health.clamp(0.0, max_health),
                default_minimum: 0.0,
                default_maximum: 20.0,
                default_value: 20.0,
                modifiers: Vec::new(),
            };
            let attr_pkt = UpdateAttributesPacket {
                runtime_entity_id: entity.geyser_id(),
                attributes: vec![health_attr],
                tick: 0,
            };
            session.send_packet(&attr_pkt);
        }

        if entity.is_awaiting_spawn() {
            return;
        }

        // After all metadata is processed, send SetEntityDataPacket to the Bedrock client
        use bedrock_protocol_rs::packet::{SetEntityDataPacket, EntityProperties};

        let mut metadata = entity.base().build_dirty_entity_data();

        // Re-assert the first-person hide: a server-triggered flags refresh (any metadata
        // update always re-includes the current flags value here - see
        // `EntityBase::build_entity_data`) would otherwise un-hide the entity currently being
        // spectated in first person.
        //
        // Ported from: Java's `Entity.updateBedrockMetadata()` special-case, added by
        // GeyserMC/Geyser@15559c6ad ("Add support for spectating entities on Bedrock"):
        // `if (session.getSpectatedEntity() == this && session.getSpectateMode() ==
        // FIRST_PERSON) { entityDataPacket.getMetadata().putFlags(spectateHiddenFlags()); }`.
        if let Some(spectated) = session.spectated_entity() {
            if std::sync::Arc::ptr_eq(&spectated, &entity)
                && session.spectate_mode() == crate::entity::spectate::SpectateMode::FirstPerson
            {
                metadata.flags = entity.spectate_hidden_flags();
            }
        }

        // Note: EntityDataMap.entries being empty and flags being 0 means no data to send
        if !metadata.entries.is_empty() || metadata.flags != 0 {
            let packet = SetEntityDataPacket {
                runtime_entity_id: entity.geyser_id(),
                metadata,
                tick: 0,
                properties: EntityProperties::default(),
            };
            session.send_packet(&packet);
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
///
/// The translation proceeds in two phases:
/// 1. Check if there's an entity-type-specific translator registered
/// 2. Fall back to common metadata handling for base IDs (0-7)
fn translate_metadata(
    session: &GeyserSession,
    entity: &std::sync::Arc<dyn crate::entity::Entity>,
    entity_type: crate::entity::JavaEntityType,
    metadata: &EntityMetadata,
) {
    use crate::entity::{EntityFlag, ENTITY_METADATA_REGISTRY};

    // Handle special cases that require session access (e.g., sound effects)
    handle_session_dependent_metadata(session, entity.as_ref(), entity_type, metadata);

    if metadata.id == 8 && entity.is_living_entity() {
        if let MetadataType::Byte(flags) = metadata.metadata_type {
            apply_living_hand_state(
                session,
                entity.as_ref(),
                flags,
                entity.equipment_item(crate::entity::EquipmentSlot::MainHand),
                entity.equipment_item(crate::entity::EquipmentSlot::OffHand),
            );
        }
        return;
    }

    // First, try entity-type-specific translator
    if let Some(translator) = ENTITY_METADATA_REGISTRY.get(entity_type, metadata.id) {
        translator(entity.as_ref(), &metadata.metadata_type);
        // Don't return - still process common metadata for IDs 0-7
        // Entity-specific translators are additive, not exclusive
        if metadata.id >= 8 {
            return; // Only entity-specific for IDs >= 8
        }
    }

    // Common metadata (all entities)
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
        1 => {
            // Air supply (short)
            if let MetadataType::Int(air) = metadata.metadata_type {
                entity.base().set_air_supply(air as i16);
            }
        }
        2 => {
            // Custom name (optional text component). Ported from: Java's
            // Entity.setCustomName(EntityMetadata) - applies team styling via
            // Entity::set_custom_name, which also handles the standard-type-name fallback
            // and PlayerEntity's "ignore, name is always the username" override.
            match &metadata.metadata_type {
                MetadataType::OptionalTextComponent(Some(ref name)) => {
                    let owned_ctx = crate::entity::OwnedNametagContext::for_session(session);
                    let name = convert_message_raw(name, &session.locale());
                    entity.set_custom_name(Some(name), &owned_ctx.as_context(session.scoreboard()));
                    suppress_spectated_living_nametag(session, entity.as_ref());
                    tracing::trace!("Entity {} custom name: {}", entity.entity_id(), entity.base().custom_name().unwrap_or_default());
                }
                MetadataType::OptionalTextComponent(None) => {
                    let owned_ctx = crate::entity::OwnedNametagContext::for_session(session);
                    entity.set_custom_name(None, &owned_ctx.as_context(session.scoreboard()));
                    suppress_spectated_living_nametag(session, entity.as_ref());
                }
                _ => {}
            }
        }
        3 => {
            // Custom name visible. Ported from: Java's
            // Entity.setCustomNameVisible(BooleanEntityMetadata).
            if let MetadataType::Boolean(visible) = metadata.metadata_type {
                let owned_ctx = crate::entity::OwnedNametagContext::for_session(session);
                entity.set_custom_name_visible(visible, &owned_ctx.as_context(session.scoreboard()));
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
                entity.base().set_flag(EntityFlag::Croaking, false);
                entity.base().set_flag(EntityFlag::Sitting, false);
                entity.base().set_flag(EntityFlag::Roaring, false);
                entity.base().set_flag(EntityFlag::Sniffing, false);
                entity.base().set_flag(EntityFlag::Emerging, false);
                entity.base().set_flag(EntityFlag::Digging, false);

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
        7 => {
            // Ticks frozen (in powdered snow)
            if let MetadataType::Int(ticks) = metadata.metadata_type {
                // Calculate freezing effect strength (0-140 ticks = 0.0-1.0)
                let strength = (ticks as f32 / 140.0).clamp(0.0, 1.0);
                entity.base().set_freezing_effect_strength(strength);
            }
        }
        _ => {
            // Entity-specific metadata not handled by registry
            tracing::trace!(
                "Entity {} metadata ID {} not handled (no translator registered)",
                entity.entity_id(),
                metadata.id
            );
        }
    }
}

/// Translate common metadata (IDs 0-7) for entities without a known Java type
///
/// This is a fallback for entities that don't implement java_entity_type().
fn translate_metadata_common(
    session: &GeyserSession,
    entity: &std::sync::Arc<dyn crate::entity::Entity>,
    metadata: &EntityMetadata,
) {
    use crate::entity::EntityFlag;

    match metadata.id {
        0 => {
            if let MetadataType::Byte(flags) = &metadata.metadata_type {
                entity.base().set_from_java_flags(*flags);
            }
        }
        1 => {
            if let MetadataType::Int(air) = metadata.metadata_type {
                entity.base().set_air_supply(air as i16);
            }
        }
        2 => {
            // See translate_metadata's id=2 arm - same Entity::set_custom_name port.
            match &metadata.metadata_type {
                MetadataType::OptionalTextComponent(Some(ref name)) => {
                    let owned_ctx = crate::entity::OwnedNametagContext::for_session(session);
                    let name = convert_message_raw(name, &session.locale());
                    entity.set_custom_name(Some(name), &owned_ctx.as_context(session.scoreboard()));
                    suppress_spectated_living_nametag(session, entity.as_ref());
                }
                MetadataType::OptionalTextComponent(None) => {
                    let owned_ctx = crate::entity::OwnedNametagContext::for_session(session);
                    entity.set_custom_name(None, &owned_ctx.as_context(session.scoreboard()));
                    suppress_spectated_living_nametag(session, entity.as_ref());
                }
                _ => {}
            }
        }
        3 => {
            if let MetadataType::Boolean(visible) = metadata.metadata_type {
                let owned_ctx = crate::entity::OwnedNametagContext::for_session(session);
                entity.set_custom_name_visible(visible, &owned_ctx.as_context(session.scoreboard()));
            }
        }
        4 => {
            if let MetadataType::Boolean(silent) = metadata.metadata_type {
                entity.base().set_silent(silent);
                entity.base().set_flag(EntityFlag::Silent, silent);
            }
        }
        5 => {
            if let MetadataType::Boolean(no_gravity) = metadata.metadata_type {
                entity.base().set_flag(EntityFlag::HasGravity, !no_gravity);
            }
        }
        6 => {
            if let MetadataType::Pose(pose) = metadata.metadata_type {
                // Reset pose-related flags first
                entity.base().set_flag(EntityFlag::Sleeping, false);
                entity.base().set_flag(EntityFlag::Swimming, false);
                entity.base().set_flag(EntityFlag::Sneaking, false);
                entity.base().set_flag(EntityFlag::Gliding, false);

                match pose {
                    0 => {}
                    1 => entity.base().set_flag(EntityFlag::Gliding, true),
                    2 => entity.base().set_flag(EntityFlag::Sleeping, true),
                    3 => entity.base().set_flag(EntityFlag::Swimming, true),
                    5 => entity.base().set_flag(EntityFlag::Sneaking, true),
                    _ => {}
                }
            }
        }
        7 => {
            if let MetadataType::Int(ticks) = metadata.metadata_type {
                let strength = (ticks as f32 / 140.0).clamp(0.0, 1.0);
                entity.base().set_freezing_effect_strength(strength);
            }
        }
        _ => {}
    }
}

/// `LivingEntity.setCustomName` clears a spectated entity's own nametag so it
/// cannot float in front of the local first-person camera.
fn suppress_spectated_living_nametag(
    session: &GeyserSession,
    entity: &dyn crate::entity::Entity,
) {
    if entity.is_living_entity()
        && session
            .spectated_entity()
            .is_some_and(|spectated| spectated.entity_id() == entity.entity_id())
    {
        entity.base().set_nametag(String::new());
        entity.base().set_nametag_always_show(false);
    }
}

/// Same Java item-stack conversion used by the equipment translator, retained here because
/// `OminousItemSpawnerEntity` receives its item through metadata rather than equipment.
fn item_stack_from_metadata(
    item: &geyserite_protocol_java::packets::ItemStackJava,
) -> crate::inventory::GeyserItemStack {
    if item.is_empty() {
        crate::inventory::GeyserItemStack::EMPTY
    } else if item.data_components.is_empty() {
        crate::inventory::GeyserItemStack::new(item.item_id, item.count)
    } else {
        crate::inventory::GeyserItemStack::with_data_components(
            item.item_id,
            item.count,
            item.data_components.clone(),
        )
    }
}

/// Translate metadata for the session player entity
///
/// Similar to translate_metadata but works with SessionPlayerEntity directly.
fn translate_metadata_for_player(
    session: &GeyserSession,
    player: &crate::entity::SessionPlayerEntity,
    entity_type: crate::entity::JavaEntityType,
    metadata: &EntityMetadata,
) {
    use crate::entity::EntityFlag;

    // Handle session-dependent metadata for player
    handle_session_dependent_metadata_for_player(session, player, entity_type, metadata);

    // Common metadata (all entities) - same as translate_metadata_common
    match metadata.id {
        0 => {
            if let MetadataType::Byte(flags) = &metadata.metadata_type {
                player.base().set_from_java_flags(*flags);
            }
        }
        1 => {
            if let MetadataType::Int(air) = metadata.metadata_type {
                player.base().set_air_supply(air as i16);
            }
        }
        // 2 (CustomName) / 3 (CustomNameVisible): no-op. Ported from Java's
        // `AvatarEntity.setCustomName()`/`setCustomNameVisible()`: "Doesn't do anything for
        // players" - `this instanceof PlayerEntity` is always true for the session player
        // (`SessionPlayerEntity extends PlayerEntity`), and a player's nametag is never
        // rendered back to themselves by Bedrock regardless.
        2 | 3 => {}
        4 => {
            if let MetadataType::Boolean(silent) = metadata.metadata_type {
                player.base().set_silent(silent);
                player.base().set_flag(EntityFlag::Silent, silent);
            }
        }
        5 => {
            if let MetadataType::Boolean(no_gravity) = metadata.metadata_type {
                player.base().set_flag(EntityFlag::HasGravity, !no_gravity);
            }
        }
        6 => {
            if let MetadataType::Pose(pose) = metadata.metadata_type {
                // Reset pose-related flags first
                player.base().set_flag(EntityFlag::Sleeping, false);
                player.base().set_flag(EntityFlag::Swimming, false);
                player.base().set_flag(EntityFlag::Sneaking, false);
                player.base().set_flag(EntityFlag::Gliding, false);

                match pose {
                    0 => {}
                    1 => player.base().set_flag(EntityFlag::Gliding, true),
                    2 => player.base().set_flag(EntityFlag::Sleeping, true),
                    3 => player.base().set_flag(EntityFlag::Swimming, true),
                    5 => player.base().set_flag(EntityFlag::Sneaking, true),
                    _ => {}
                }
            }
        }
        7 => {
            if let MetadataType::Int(ticks) = metadata.metadata_type {
                let strength = (ticks as f32 / 140.0).clamp(0.0, 1.0);
                player.base().set_freezing_effect_strength(strength);
            }
        }
        8 => {
            if let MetadataType::Byte(flags) = metadata.metadata_type {
                let inventory = session.player_inventory().read();
                let active_item = if flags & 0x02 != 0 {
                    inventory.offhand().clone()
                } else {
                    inventory.item_in_hand().clone()
                };
                apply_living_hand_state(
                    session,
                    player,
                    flags,
                    inventory.item_in_hand().clone(),
                    inventory.offhand().clone(),
                );
                if session.world_cache().has_cooldown(session, &active_item) {
                    player.base().set_flag(EntityFlag::Blocking, false);
                }
            }
        }
        // Player metadata follows Entity(0-7), LivingEntity(8-14),
        // AvatarEntity(15-16), then PlayerEntity absorption/score (17-18).
        // The two optional unsigned ints at 19/20 are Java's shoulder parrots.
        19 | 20 => {
            if let MetadataType::OptionalUnsignedInt(variant) = metadata.metadata_type {
                update_shoulder_parrot(session, player, variant.map(|value| value as i32), metadata.id == 20);
            }
        }
        _ => {
            // Player-specific metadata could be handled here
            tracing::trace!(
                "Session player metadata ID {} not handled",
                metadata.id
            );
        }
    }
}

/// Spawns or removes the separate Bedrock parrot entity represented by Java
/// player shoulder metadata. Java stores only a variant integer; Bedrock needs
/// an actual linked entity.
fn update_shoulder_parrot(
    session: &GeyserSession,
    player: &crate::entity::SessionPlayerEntity,
    variant: Option<i32>,
    right: bool,
) {
    use std::sync::Arc;

    use bedrock_protocol_rs::{
        packet::{AddEntityPacket, EntityLinkData, EntityLinkType, EntityProperties, RemoveEntityPacket, SetEntityLinkPacket},
        types::{entity_data_id, EntityDataValue},
    };
    use geyserite_api::{EventBus, Identifier, ServerAttachParrotsEvent};

    if let Some(existing) = player.shoulder_parrot(right) {
        if variant.is_some() { return; }
        session.send_packet(&RemoveEntityPacket::new(existing as i64));
        player.set_shoulder_parrot(right, None);
        return;
    }
    let Some(variant) = variant else { return; };
    let definition = crate::geyser::Geyser::instance()
        .entity_definitions()
        .get(&Identifier::parse("minecraft:parrot").expect("valid parrot identifier"))
        .expect("vanilla parrot definition registered at startup");
    let mut event = ServerAttachParrotsEvent::new(
        player.entity_id(), player.geyser_id(), variant, right, definition,
    );
    crate::geyser::Geyser::instance().event_bus().fire(&mut event);
    if event.is_cancelled() { return; }
    let definition = event.definition().expect("non-cancelled parrot has definition").clone();
    let geyser_id = session.entity_cache().read().next_entity_id();
    let position = player.position();
    let parrot = Arc::new(crate::translator::protocol::java::add_entity::CachedEntityWithType::with_offset(
        -1, geyser_id, uuid::Uuid::new_v4(), definition.identifier().to_string(), position,
        crate::entity::Vec3f::zero(), player.base().yaw(), player.base().pitch(), player.base().head_yaw(),
        true, 0.0,
    ));
    parrot.set_bedrock_definition(definition.clone());
    parrot.base().register_entity_properties(definition.properties());
    parrot.base().set_entity_data(2, EntityDataValue::Int(variant));
    // Different position whether the parrot is on the left or right shoulder.
    // Ported from: `PlayerEntity.setParrot` - `isLeft ? 0.4f : -0.4f` (`right` here is `!isLeft`).
    let offset = if right { -0.4 } else { 0.4 };
    parrot
        .base()
        .set_entity_data(entity_data_id::SEAT_OFFSET, EntityDataValue::Vector3f(offset, -0.22, -0.1));
    parrot
        .base()
        .set_entity_data(entity_data_id::SEAT_LOCK_RIDER_ROTATION, EntityDataValue::Byte(1));
    parrot.base().set_valid(true);
    event.invoke_pre_spawn_consumers(parrot.as_ref());
    let (int_properties, float_properties) = parrot.base().drain_registered_entity_properties();
    let packet = AddEntityPacket {
        unique_entity_id: geyser_id as i64,
        runtime_entity_id: geyser_id,
        identifier: definition.identifier().to_string(),
        entity_type: 0,
        position: (position.x, position.y, position.z),
        motion: (0.0, 0.0, 0.0),
        rotation: (player.base().pitch(), player.base().yaw()),
        head_rotation: player.base().head_yaw(),
        body_rotation: player.base().yaw(),
        attributes: Vec::new(),
        metadata: parrot.base().build_entity_data(),
        properties: EntityProperties { int_properties, float_properties },
        entity_links: Vec::new(),
    };
    session.send_packet(&packet);
    let link_type = if right { EntityLinkType::Passenger } else { EntityLinkType::Rider };
    session.send_packet(&SetEntityLinkPacket::new(EntityLinkData::new(
        player.geyser_id() as i64, geyser_id as i64, link_type,
    )));
    player.set_shoulder_parrot(right, Some(geyser_id));
}

/// Handle session-dependent metadata for session player
fn handle_session_dependent_metadata_for_player(
    _session: &GeyserSession,
    _player: &crate::entity::SessionPlayerEntity,
    _entity_type: crate::entity::JavaEntityType,
    _metadata: &EntityMetadata,
) {
    // Player-specific session-dependent metadata could be handled here
    // Currently the player entity type doesn't have special sound effects like Enderman
}

/// Ported from `LivingEntity.setLivingEntityFlags` and
/// `SessionPlayerEntity.setLivingEntityFlags` at Geyser@fac896ef3.
fn apply_living_hand_state(
    session: &GeyserSession,
    entity: &dyn crate::entity::Entity,
    flags: i8,
    main_hand: crate::inventory::GeyserItemStack,
    off_hand: crate::inventory::GeyserItemStack,
) {
    use crate::entity::EntityFlag;
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

    let using_item = flags & 0x01 != 0;
    let using_offhand = flags & 0x02 != 0;
    let active_item = if using_offhand { &off_hand } else { &main_hand };
    let identifier = session
        .item_mappings()
        .get_mapping(active_item.java_id())
        .map(|mapping| mapping.java_identifier.as_str());
    let shield = identifier == Some("minecraft:shield");
    let ender_eye = identifier == Some("minecraft:ender_eye");

    let main_identifier = session
        .item_mappings()
        .get_mapping(main_hand.java_id())
        .map(|mapping| mapping.java_identifier.as_str());
    let charged_crossbow = main_identifier
        .and_then(|id| {
            main_hand.get_component(
                id,
                &session.component_cache().read(),
                DataComponentType::ChargedProjectiles,
            )
        })
        .is_some_and(|component| matches!(component, DataComponentValue::ItemStackList(stacks) if !stacks.is_empty()));

    entity.base().set_flag(
        EntityFlag::UsingItem,
        using_item && !shield && !ender_eye && !charged_crossbow,
    );
    entity
        .base()
        .set_flag(EntityFlag::Blocking, using_item && shield);
    entity
        .base()
        .set_flag(EntityFlag::DamageNearbyMobs, flags & 0x04 != 0);
    entity
        .base()
        .set_flag(EntityFlag::Emerging, using_item && using_offhand);
}

/// Handle metadata that requires session access for side effects
///
/// Some metadata translations need to send additional packets (e.g., sounds)
/// which require session access. These are handled here before the regular
/// metadata translation.
fn handle_session_dependent_metadata(
    session: &GeyserSession,
    entity: &dyn crate::entity::Entity,
    entity_type: crate::entity::JavaEntityType,
    metadata: &EntityMetadata,
) {
    use crate::entity::JavaEntityType;
    use bedrock_protocol_rs::packet::LevelSoundEventPacket;

    match (entity_type, metadata.id) {
        // ItemEntity.setItem
        (JavaEntityType::Item, 8) => {
            if let MetadataType::ItemStack(item) = &metadata.metadata_type {
                let item = item_stack_from_metadata(item);
                entity.set_dropped_item(
                    session,
                    crate::translator::item::ItemTranslator::translate_to_bedrock(session, &item),
                );
            }
        }
        // OminousItemSpawnerEntity.setItem: translate Java's ITEM_STACK metadata into
        // the DISPLAY_FIREWORK NBT compound Bedrock renders above the spawner.
        (JavaEntityType::OminousItemSpawner, 8) => {
            if let MetadataType::ItemStack(item) = &metadata.metadata_type {
                let item = item_stack_from_metadata(item);
                let translated = crate::translator::item::ItemTranslator::translate_to_bedrock(session, &item);
                let Some(mapping) = session.item_mappings().get_mapping(item.java_id()) else {
                    return;
                };
                let mut firework = std::collections::HashMap::new();
                firework.insert("Name".to_string(), nbtx::Value::String(mapping.bedrock_identifier.clone()));
                firework.insert("Count".to_string(), nbtx::Value::Byte(translated.count as i8));
                firework.insert("Damage".to_string(), nbtx::Value::Short(translated.damage));
                if let Some(nbt) = translated.nbt {
                    if let Ok(nbtx::Value::Compound(tag)) = nbtx::from_le_bytes(&mut nbt.as_slice()) {
                        firework.insert("tag".to_string(), nbtx::Value::Compound(tag));
                    }
                }
                if let Ok(nbt) = nbtx::to_le_bytes(&nbtx::Value::Compound(firework)) {
                    entity.base().set_entity_data(
                        bedrock_protocol_rs::types::entity_data_id::DISPLAY_FIREWORK,
                        bedrock_protocol_rs::types::EntityDataValue::Nbt(nbt),
                    );
                }
            }
        }
        // FireworkEntity.setFireworkItem: same DISPLAY_FIREWORK NBT construction as
        // OminousItemSpawner above, for the firework rocket entity itself. `entityBase` (8
        // translators: BYTE/INT/OPTIONAL_COMPONENT/BOOLEAN/BOOLEAN/BOOLEAN/POSE/INT, IDs 0-7)
        // plus FIREWORK_ROCKET's own `.addTranslator(MetadataTypes.ITEM_STACK, ...)` puts this
        // at metadata ID 8 too (`EntityDefinitions.java`'s `FIREWORK_ROCKET` builder).
        (JavaEntityType::FireworkRocket, 8) => {
            if let MetadataType::ItemStack(item) = &metadata.metadata_type {
                let item = item_stack_from_metadata(item);
                let translated = crate::translator::item::ItemTranslator::translate_to_bedrock(session, &item);
                let Some(mapping) = session.item_mappings().get_mapping(item.java_id()) else {
                    return;
                };
                let mut firework = std::collections::HashMap::new();
                firework.insert("Name".to_string(), nbtx::Value::String(mapping.bedrock_identifier.clone()));
                firework.insert("Count".to_string(), nbtx::Value::Byte(translated.count as i8));
                firework.insert("Damage".to_string(), nbtx::Value::Short(translated.damage));
                if let Some(nbt) = translated.nbt {
                    if let Ok(nbtx::Value::Compound(tag)) = nbtx::from_le_bytes(&mut nbt.as_slice()) {
                        firework.insert("tag".to_string(), nbtx::Value::Compound(tag));
                    }
                }
                if let Ok(nbt) = nbtx::to_le_bytes(&nbtx::Value::Compound(firework)) {
                    entity.base().set_entity_data(
                        bedrock_protocol_rs::types::entity_data_id::DISPLAY_FIREWORK,
                        bedrock_protocol_rs::types::EntityDataValue::Nbt(nbt),
                    );
                }
            }
        }
        // FireworkEntity.setPlayerGliding: OPTIONAL_UNSIGNED_INT immediately after ITEM_STACK
        // in FIREWORK_ROCKET's translator chain, so metadata ID 9. The gliding target is the
        // Java entity ID (not geyser ID) this rocket is boosting, if any.
        (JavaEntityType::FireworkRocket, 9) => {
            if let MetadataType::OptionalUnsignedInt(gliding_java_entity_id) = &metadata.metadata_type {
                entity.set_attached_to_entity(gliding_java_entity_id.is_some());
                session.set_firework_player_gliding(
                    entity.geyser_id(),
                    gliding_java_entity_id.map(|id| id as i32),
                );
            }
        }
        // FireworkEntity.setShotAtAngle: BOOLEAN immediately after OPTIONAL_UNSIGNED_INT in
        // FIREWORK_ROCKET's translator chain, so metadata ID 10 (Geyser@5da8f379b).
        (JavaEntityType::FireworkRocket, 10) => {
            if let MetadataType::Boolean(shot_at_angle) = &metadata.metadata_type {
                entity.set_shot_at_angle(*shot_at_angle);
            }
        }
        // PandaEntity.setEatingCounter: Panda extends AgeableEntity (ends at ID 16) directly, so
        // its own translators start at 17 - two `null` (unhappy/sneeze counters, non-Bedrock)
        // then setEatingCounter at ID 19. Needs session access for the item mapping lookup and
        // EntityEventPacket send, so it's handled here rather than the plain metadata registry.
        (JavaEntityType::Panda, 19) => {
            use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};
            use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

            if let MetadataType::Int(count) = &metadata.metadata_type {
                entity.base().set_flag(crate::entity::EntityFlag::Eating, *count > 0);
                entity
                    .base()
                    .set_entity_data(entity_data_id::EATING_COUNTER, EntityDataValue::Int(*count));
                if *count != 0 {
                    let main_hand = entity.equipment_item(crate::entity::EquipmentSlot::MainHand);
                    let runtime_id = session
                        .item_mappings()
                        .get_mapping(main_hand.java_id())
                        .map(|mapping| mapping.bedrock_runtime_id)
                        .unwrap_or(0);
                    let packet = EntityEventPacket::new(
                        entity.geyser_id(),
                        EntityEventType::EatingItem,
                        runtime_id << 16,
                    );
                    session.send_packet(&packet);
                }
            }
        }
        // WitherEntity.setTarget1/2/3: resolves a Java entity ID head-tracking target to the
        // Bedrock geyser ID of that entity (or 0 if unknown/not present), matching Java's
        // `setTargetId` helper. `mobEntityBase`'s own translators (`MobEntity::setMobFlags`)
        // end at ID 15 - confirmed empirically via two other direct `mobEntityBase` children
        // already registered in this port: `JavaEntityType::Bat`'s `setBatFlags` at ID 16
        // (metadata.rs) and `JavaEntityType::Creeper`'s `setState` at ID 16 (metadata.rs) - so
        // Wither's own translators (`VanillaEntities.WITHER`'s builder: setTarget1, setTarget2,
        // setTarget3, setInvulnerableTicks, in that order) start at 16.
        (JavaEntityType::Wither, target_id @ (16 | 17 | 18)) => {
            use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

            if let MetadataType::Int(java_entity_id) = &metadata.metadata_type {
                let bedrock_field = match target_id {
                    16 => entity_data_id::WITHER_TARGET_A,
                    17 => entity_data_id::WITHER_TARGET_B,
                    _ => entity_data_id::WITHER_TARGET_C,
                };
                let geyser_id = session
                    .get_entity_by_java_id(*java_entity_id)
                    .map(|target| target.geyser_id() as i64)
                    .unwrap_or(0);
                entity
                    .base()
                    .set_entity_data(bedrock_field, EntityDataValue::Long(geyser_id));
            }
        }
        // WitherEntity.setInvulnerableTicks: also toggles the aerial-attack shield visual while
        // the Wither is still invulnerable from spawning (>= 165 ticks remaining).
        (JavaEntityType::Wither, 19) => {
            use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

            if let MetadataType::Int(value) = &metadata.metadata_type {
                entity.base().set_entity_data(
                    entity_data_id::WITHER_INVULNERABLE_TICKS,
                    EntityDataValue::Int(*value),
                );
                entity.base().set_entity_data(
                    entity_data_id::WITHER_AERIAL_ATTACK,
                    EntityDataValue::Short(if *value >= 165 { 0 } else { 1 }),
                );
            }
        }
        // Enderman screaming (ID 17) - plays the STARE sound
        (JavaEntityType::Enderman, 17) => {
            if let MetadataType::Boolean(screaming) = &metadata.metadata_type {
                if *screaming {
                    use bedrock_protocol_rs::types::Vector3f;
                    let pos = entity.position();
                    let packet = LevelSoundEventPacket {
                        sound: 92, // STARE sound event
                        position: Vector3f::new(pos.x, pos.y, pos.z),
                        extra_data: -1,
                        identifier: "minecraft:enderman".to_string(),
                        baby_sound: false,
                        relative_volume_disabled: false,
                        entity_unique_id: entity.geyser_id() as i64,
                        fire_at_position: None,
                    };
                    session.send_packet(&packet);
                    tracing::trace!(
                        "Playing STARE sound for enderman {} at {:?}",
                        entity.entity_id(),
                        pos
                    );
                }
            }
        }

        // Data-driven entity variants (cat/frog/pig/cow/chicken/zombie-nautilus appearance
        // resolved from a Java registry ID - see `crate::entity::variant` for how Java's
        // `VariantHolder` mechanism works and why this needs `session` to resolve the
        // registry entry). Metadata IDs verified against `EntityDefinitions.java`'s
        // `addTranslator()` call order for each of these entity types (each field consumes
        // one index, including entries registered with a `null` translator, counting from
        // the shared Entity(0-7)/LivingEntity(8-14)/MobEntity(15)/AgeableEntity(16) base).
        //
        // Wire type is `MetadataType::Int` for all of these: Java registers CAT_VARIANT/
        // FROG_VARIANT/PIG_VARIANT/COW_VARIANT/CHICKEN_VARIANT/ZOMBIE_NAUTILUS_VARIANT as
        // plain `IntMetadataType`s (MCProtocolLib's `MetadataTypes.java`), and
        // `EntityMetadata::from_protocol` already collapses the decoded
        // `EntityMetadataValue::Variant(v)` down to `MetadataType::Int(v)`.

        // Cat variant (ID 19) - CatEntity implements VariantIntHolder: written directly to
        // Bedrock's VARIANT metadata field, not an entity property.
        (JavaEntityType::Cat, 19) => {
            if let MetadataType::Int(java_id) = metadata.metadata_type {
                crate::entity::variant::apply_cat_variant(session, entity, java_id);
            }
        }
        // Frog variant (ID 17) - also VariantIntHolder.
        (JavaEntityType::Frog, 17) => {
            if let MetadataType::Int(java_id) = metadata.metadata_type {
                crate::entity::variant::apply_frog_variant(session, entity, java_id);
            }
        }
        // Pig variant (ID 18, after boost at 17) - TemperatureVariantAnimal: entity property.
        (JavaEntityType::Pig, 18) => {
            if let MetadataType::Int(java_id) = metadata.metadata_type {
                crate::entity::variant::apply_temperature_variant(
                    session,
                    entity,
                    "minecraft:pig_variant",
                    java_id,
                );
            }
        }
        // Cow variant (ID 17) - TemperatureVariantAnimal: entity property.
        (JavaEntityType::Cow, 17) => {
            if let MetadataType::Int(java_id) = metadata.metadata_type {
                crate::entity::variant::apply_temperature_variant(
                    session,
                    entity,
                    "minecraft:cow_variant",
                    java_id,
                );
            }
        }
        // Chicken variant (ID 17) - TemperatureVariantAnimal: entity property.
        (JavaEntityType::Chicken, 17) => {
            if let MetadataType::Int(java_id) = metadata.metadata_type {
                crate::entity::variant::apply_temperature_variant(
                    session,
                    entity,
                    "minecraft:chicken_variant",
                    java_id,
                );
            }
        }
        // Zombie nautilus variant (ID 20, after tame flags=17, owner=18 (unregistered),
        // dashing=19) - its own `variant` entity property (not TemperatureVariantAnimal's).
        (JavaEntityType::ZombieNautilus, 20) => {
            if let MetadataType::Int(java_id) = metadata.metadata_type {
                crate::entity::variant::apply_zombie_nautilus_variant(session, entity, java_id);
            }
        }
        _ => {}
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
