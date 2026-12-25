//! Java add entity translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//!
//! Handles entity spawning from the Java server.
//! Converts Java spawn packets to Bedrock AddEntityPacket/AddItemEntityPacket packets.

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, AddItemEntityPacket, EntityLinkData, EntityLinkType, EntityProperties,
    SpawnExperienceOrbPacket,
};
use bedrock_protocol_rs::types::EntityDataMap;

use geyserite_protocol_java::packets::clientbound::{
    ClientboundAddEntityPacket, Direction, ObjectData,
};

use crate::entity::boat::{Boat, BoatVariant};
use crate::entity::vehicle::VehicleKind;
use crate::entity::{
    Entity, EntityBase, EntityFlag, JavaEntityType, PlayerEntity, Vec3f, ENTITY_DEFINITIONS,
};
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemData;
use crate::translator::PacketTranslator;
use geyserite_api::{EventBus, GeyserEntityDefinition, ServerSpawnEntityEvent};

/// A Panda's main/hidden gene, controlling its appearance.
///
/// Ported from: `PandaEntity.Gene`. Ordinal order and `is_recessive` match Java exactly -
/// `updateAppearance()`'s VARIANT computation depends on the exact ordinal values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PandaGene {
    Normal,
    Lazy,
    Worried,
    Playful,
    Brown,
    Weak,
    Aggressive,
}

impl PandaGene {
    /// Ported from: `PandaEntity.Gene.fromId(int)` - out-of-range IDs fall back to Normal.
    fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Normal,
            1 => Self::Lazy,
            2 => Self::Worried,
            3 => Self::Playful,
            4 => Self::Brown,
            5 => Self::Weak,
            6 => Self::Aggressive,
            _ => Self::Normal,
        }
    }

    fn ordinal(self) -> i32 {
        self as i32
    }

    /// Ported from: `PandaEntity.Gene`'s constructor argument - only BROWN/WEAK are recessive.
    fn is_recessive(self) -> bool {
        matches!(self, Self::Brown | Self::Weak)
    }
}

/// Translates Java AddEntity packets to Bedrock AddActor/AddItemActor packets
pub struct JavaAddEntityTranslator;

impl PacketTranslator<ClientboundAddEntityPacket> for JavaAddEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAddEntityPacket) {
        if session.player_entity().removed_player_vehicle_id() == Some(packet.entity_id) {
            session.player_entity().set_removed_player_vehicle_id(None);
        }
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
                tracing::info!(
                    "[ENTITY] Unknown Java entity type id={}",
                    packet.entity_type
                );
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

        let default_definition = crate::geyser::Geyser::instance()
            .entity_definitions()
            .get(
                &geyserite_api::Identifier::parse(definition.identifier)
                    .expect("static entity identifier is valid"),
            )
            .expect("all vanilla spawn definitions are registered before sessions start");
        let mut spawn_event = ServerSpawnEntityEvent::new(
            packet.entity_id,
            packet.uuid,
            packet.entity_type,
            default_definition,
        );
        crate::geyser::Geyser::instance()
            .event_bus()
            .fire(&mut spawn_event);
        if spawn_event.is_cancelled() {
            tracing::debug!(
                java_entity_id = packet.entity_id,
                "Entity spawn cancelled by ServerSpawnEntityEvent"
            );
            return;
        }
        let selected_definition = spawn_event
            .definition()
            .expect("non-cancelled spawn event has a definition");
        if !selected_definition.registered() {
            panic!(
                "ServerSpawnEntityEvent selected unregistered Bedrock definition: {}",
                selected_definition.identifier()
            );
        }
        let selected_identifier = selected_definition.identifier().as_string();
        let uses_default_definition = selected_identifier == definition.identifier;

        // Handle Experience Orbs - use SpawnExperienceOrbPacket
        if uses_default_definition && entity_type == JavaEntityType::ExperienceOrb {
            Self::spawn_experience_orb(session, &packet);
            return;
        }

        // Handle Items - use AddItemEntityPacket
        if uses_default_definition && entity_type == JavaEntityType::Item {
            Self::spawn_item(session, &packet);
            return;
        }

        // Handle FishingBobber - needs owner player linking
        if uses_default_definition && entity_type == JavaEntityType::FishingBobber {
            if !Self::spawn_fishing_bobber(session, &packet, definition, position, motion) {
                return;
            }
            return;
        }

        // Handle Item Frames - they're entities in Java but block entities in Bedrock
        if uses_default_definition
            && (entity_type == JavaEntityType::ItemFrame
                || entity_type == JavaEntityType::GlowItemFrame)
        {
            Self::spawn_item_frame(
                session,
                &packet,
                entity_type == JavaEntityType::GlowItemFrame,
            );
            return;
        }

        // Get next Geyser entity ID
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Create cached entity
        let entity = Arc::new(CachedEntityWithType::with_offset(
            packet.entity_id,
            geyser_id,
            packet.uuid,
            selected_identifier,
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
            entity_type.is_living(),
            definition.offset,
        ));
        entity.set_java_entity_type(entity_type);
        entity.set_bedrock_definition(selected_definition.clone());
        entity
            .base
            .register_entity_properties(selected_definition.properties());
        spawn_event.invoke_pre_spawn_consumers(entity.as_ref());

        // Seed this entity's Bedrock entity-property manager (e.g. the `climate_variant`
        // property for pigs/cows/chickens, `variant` for zombie nautiluses) with its default
        // value. No-op for entity types that register no properties.
        //
        // Ported from: the `this.propertyManager = ...` line in Java's `Entity()` constructor.
        crate::entity::variant::init_entity_properties(entity.as_ref(), entity_type);

        entity.base.set_bounding_box_width(definition.width);
        entity.base.set_bounding_box_height(definition.height);
        if let Some(variant) = BoatVariant::from_entity_type_id(packet.entity_type) {
            entity.mark_as_boat(variant);
        }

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

        // Arrows and tridents get client-side projectile physics simulation between
        // server position updates (motion decay via drag + gravity each tick).
        // Ported from: org/geysermc/geyser/entity/type/AbstractArrowEntity.java extending
        // ProjectileEntity (upstream commit 184fd1931, "Simulate arrow / trident entity
        // movement (#6249)").
        if matches!(
            entity_type,
            JavaEntityType::Arrow | JavaEntityType::SpectralArrow | JavaEntityType::Trident
        ) {
            entity.mark_as_projectile(entity_type);
        }

        // Cache the entity
        {
            let cache = session.entity_cache().write();
            if !cache.spawn_entity(entity.clone()) {
                tracing::debug!("Entity {} already exists in cache", packet.entity_id);
                return;
            }
        }
        session.waypoint_add_entity(entity.as_ref());

        // If this entity is already a member of a scoreboard team (e.g. a team referencing
        // its UUID was set up before it spawned), apply team-styled nametag now so the
        // initial AddEntityPacket already carries the right name (Team.onEntitySpawn in Java).
        crate::entity::apply_initial_team_nametag(session, entity.as_ref());

        // Build entity metadata
        let mut metadata = entity.base.build_entity_data();

        // For falling blocks, add block runtime ID to metadata
        if entity_type == JavaEntityType::FallingBlock {
            if let ObjectData::FallingBlock { block_state } = &packet.data {
                // VARIANT metadata (id=2) holds the block runtime ID
                use bedrock_protocol_rs::types::EntityDataValue;
                metadata
                    .entries
                    .insert(2, EntityDataValue::Int(*block_state));
            }
        }

        // Include this entity's default property values (e.g. `climate_variant` starting at
        // "temperate"), if it has any registered - matches Java's `Entity.spawnEntity()`
        // draining the just-constructed `propertyManager`'s defaults into the AddEntityPacket.
        let (initial_int_props, initial_float_props) =
            crate::entity::variant::take_initial_properties(entity.as_ref());
        let (registered_int_props, registered_float_props) =
            entity.base.drain_registered_entity_properties();
        let properties = EntityProperties {
            int_properties: initial_int_props
                .into_iter()
                .map(|p| bedrock_protocol_rs::packet::EntityIntProperty {
                    index: p.index as u32,
                    value: p.value,
                })
                .chain(registered_int_props)
                .collect(),
            float_properties: initial_float_props
                .into_iter()
                .map(|p| bedrock_protocol_rs::packet::EntityFloatProperty {
                    index: p.index as u32,
                    value: p.value,
                })
                .chain(registered_float_props)
                .collect(),
        };

        // Create and send Bedrock AddEntityPacket
        let spawn_position = crate::entity::base::spawn_position(
            session,
            Vec3f::new(
                packet.x as f32,
                packet.y as f32 + definition.offset,
                packet.z as f32,
            ),
        );
        let bedrock_packet = AddEntityPacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            identifier: selected_definition.identifier().to_string(),
            entity_type: 0, // Not used in v313+
            position: (spawn_position.x, spawn_position.y, spawn_position.z),
            motion: (
                packet.velocity_x as f32,
                packet.velocity_y as f32,
                packet.velocity_z as f32,
            ),
            rotation: (entity.base.pitch(), entity.base.yaw()),
            head_rotation: entity.base.head_yaw(),
            body_rotation: entity.base.yaw(),
            attributes: Vec::new(),
            metadata,
            properties,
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
    entity_type: String,
    /// The selected registered Bedrock definition, including custom definitions
    /// chosen by `ServerSpawnEntityEvent`.
    bedrock_definition: parking_lot::RwLock<Option<Arc<dyn GeyserEntityDefinition>>>,
    /// Whether this is a living entity (mob, animal, player, etc.)
    is_living: bool,
    /// Vertical (Y) offset applied when translating the stored Java-space
    /// position to the Bedrock position sent in packets. `self.base`
    /// always stores the raw Java-space position (matches Java's
    /// `Entity.position`/`bedrockPosition()` split from upstream
    /// GeyserMC/Geyser@cc7ae040f); this offset is added only when building
    /// outgoing packets. Comes from `EntityDefinition.offset` (e.g. 0.125
    /// for dropped items, 0.49 for TNT) - see `EntityDefinitions.java`.
    offset: f32,
    /// For hanging entities (item frames, paintings): direction they face
    hanging_direction: parking_lot::RwLock<Option<Direction>>,
    /// For falling blocks: block state ID
    block_state: parking_lot::RwLock<Option<i32>>,
    /// Equipment slots for living entities
    equipment: parking_lot::RwLock<
        std::collections::HashMap<crate::entity::EquipmentSlot, crate::inventory::GeyserItemStack>,
    >,
    /// Lerp target position for living entities
    lerp_position: parking_lot::RwLock<Vec3f>,
    /// Number of lerp steps remaining
    lerp_steps: parking_lot::RwLock<i32>,
    /// Dirty rotation flags for lerp
    dirty_yaw: parking_lot::RwLock<bool>,
    dirty_pitch: parking_lot::RwLock<bool>,
    dirty_head_yaw: parking_lot::RwLock<bool>,
    /// Health for living entities
    health: parking_lot::RwLock<f32>,
    max_health: parking_lot::RwLock<f32>,
    /// Java entity type used for arrow/trident client-side projectile physics
    /// dispatch (`is_projectile()`, `java_entity_type()`). `None` for every
    /// other entity constructed through this struct - only set via
    /// `mark_as_projectile()` for Arrow/SpectralArrow/Trident, so this does not
    /// change dispatch behavior for any other entity type.
    ///
    /// Ported from: upstream commit 184fd1931 ("Simulate arrow / trident entity
    /// movement (#6249)"), which made `AbstractArrowEntity` extend
    /// `ProjectileEntity` (renamed from `ThrowableEntity`).
    java_type: parking_lot::RwLock<Option<JavaEntityType>>,
    /// Whether an arrow/trident projectile has come to rest in a block. Pauses
    /// the projectile physics simulation in `tick()` while true.
    ///
    /// Ported from: `AbstractArrowEntity.inGround` (upstream commit 184fd1931).
    in_ground: std::sync::atomic::AtomicBool,
    /// Remaining fuse ticks (Sulfur Cube only, `-1` when unset). Counted down once per game
    /// tick in `tick()` below while positive.
    ///
    /// Ported from: `SulfurCubeEntity.fuseTickTime` (26.2 "Chaos Cubed" diamond merge).
    fuse_tick_time: std::sync::atomic::AtomicI32,
    /// The last `fuse_tick_time` value actually sent to the Bedrock client, used to detect
    /// changes in `tick()` (so `FUSE_TIME` is only resent when it actually moves).
    ///
    /// Ported from: `SulfurCubeEntity.previousFuseTickTime`.
    previous_fuse_tick_time: std::sync::atomic::AtomicI32,
    /// Firework rocket only: whether it was shot at an angle from a crossbow or dispenser, in
    /// which case it does not self-accelerate in `tick()`.
    ///
    /// Ported from: `FireworkEntity.shotAtAngle`.
    shot_at_angle: std::sync::atomic::AtomicBool,
    /// Firework rocket only: whether some entity's elytra-boost `OptionalInt` metadata is
    /// currently present (regardless of which entity it targets) - a rocket attached to any
    /// entity is moved by that entity instead of self-driving its own flight in `tick()`.
    ///
    /// Ported from: `FireworkEntity.attachedToEntity`.
    attached_to_entity: std::sync::atomic::AtomicBool,
    /// Panda only: main gene ordinal (`PandaGene`), defaults to Normal (0).
    ///
    /// Ported from: `PandaEntity.mainGene`.
    main_gene: std::sync::atomic::AtomicI32,
    /// Panda only: hidden (recessive-carrier) gene ordinal, defaults to Normal (0).
    ///
    /// Ported from: `PandaEntity.hiddenGene`.
    hidden_gene: std::sync::atomic::AtomicI32,
    /// Fishing hook only, `-1` when not applicable: the owner's Bedrock/Geyser id, so a respawn
    /// (after the client reels its own hook in without server confirmation) can rebuild the
    /// line-drawing link. Only set via `mark_as_fishing_hook()`, matching Java's `castByPlayer`
    /// gate - a hook not cast by the local session player never gets one.
    ///
    /// Ported from: `FishingHookEntity.bedrockOwnerId` (GeyserMC/Geyser@506f8b179, "Fix: Respawn
    /// the fishing bobber the Bedrock client reels in on its own", #6665).
    fishing_owner_geyser_id: std::sync::atomic::AtomicI64,
    /// Fishing hook only: set when the Bedrock client used its rod to reel this hook in on its
    /// own; cleared once the resulting respawn (on the next move) has happened.
    ///
    /// Ported from: `FishingHookEntity.retrievedByClient`.
    fishing_retrieved_by_client: std::sync::atomic::AtomicBool,
    /// Dropped items only: the stack shown on Bedrock, `None` until the server has said what
    /// the item is.
    ///
    /// Ported from: `ItemEntity.item`.
    dropped_item: parking_lot::RwLock<Option<BedrockItemData>>,
    boat: std::sync::OnceLock<Boat>,
}

impl CachedEntityWithType {
    pub fn new(
        java_id: i32,
        geyser_id: u64,
        uuid: uuid::Uuid,
        entity_type: impl Into<String>,
        position: Vec3f,
        motion: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        Self::with_living(
            java_id,
            geyser_id,
            uuid,
            entity_type,
            position,
            motion,
            yaw,
            pitch,
            head_yaw,
            false,
        )
    }

    pub fn with_living(
        java_id: i32,
        geyser_id: u64,
        uuid: uuid::Uuid,
        entity_type: impl Into<String>,
        position: Vec3f,
        motion: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        is_living: bool,
    ) -> Self {
        Self::with_offset(
            java_id,
            geyser_id,
            uuid,
            entity_type,
            position,
            motion,
            yaw,
            pitch,
            head_yaw,
            is_living,
            0.0,
        )
    }

    /// Same as [`Self::with_living`] but with an explicit Bedrock-space Y offset
    /// (`EntityDefinition.offset`), for entity types like dropped items (0.125)
    /// or TNT (0.49) whose Bedrock render position differs from their Java
    /// position. See the `offset` field docs.
    #[allow(clippy::too_many_arguments)]
    pub fn with_offset(
        java_id: i32,
        geyser_id: u64,
        uuid: uuid::Uuid,
        entity_type: impl Into<String>,
        position: Vec3f,
        motion: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        is_living: bool,
        offset: f32,
    ) -> Self {
        let base = EntityBase::with_position(geyser_id, position);
        base.set_entity_id(java_id);
        base.set_uuid(uuid);
        base.set_motion(motion);
        base.set_rotation(yaw, pitch, head_yaw);

        let pos = base.position();
        Self {
            base,
            entity_type: entity_type.into(),
            bedrock_definition: parking_lot::RwLock::new(None),
            is_living,
            offset,
            hanging_direction: parking_lot::RwLock::new(None),
            block_state: parking_lot::RwLock::new(None),
            equipment: parking_lot::RwLock::new(std::collections::HashMap::new()),
            lerp_position: parking_lot::RwLock::new(pos),
            lerp_steps: parking_lot::RwLock::new(0),
            dirty_yaw: parking_lot::RwLock::new(false),
            dirty_pitch: parking_lot::RwLock::new(false),
            dirty_head_yaw: parking_lot::RwLock::new(false),
            health: parking_lot::RwLock::new(20.0),
            max_health: parking_lot::RwLock::new(20.0),
            java_type: parking_lot::RwLock::new(None),
            in_ground: std::sync::atomic::AtomicBool::new(false),
            fuse_tick_time: std::sync::atomic::AtomicI32::new(-1),
            previous_fuse_tick_time: std::sync::atomic::AtomicI32::new(-1),
            shot_at_angle: std::sync::atomic::AtomicBool::new(false),
            attached_to_entity: std::sync::atomic::AtomicBool::new(false),
            main_gene: std::sync::atomic::AtomicI32::new(0),
            hidden_gene: std::sync::atomic::AtomicI32::new(0),
            fishing_owner_geyser_id: std::sync::atomic::AtomicI64::new(-1),
            fishing_retrieved_by_client: std::sync::atomic::AtomicBool::new(false),
            dropped_item: parking_lot::RwLock::new(None),
            boat: std::sync::OnceLock::new(),
        }
    }

    /// The Bedrock-space Y offset applied on top of the stored Java-space position.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn entity_type_name(&self) -> &str {
        &self.entity_type
    }

    pub fn set_bedrock_definition(&self, definition: Arc<dyn GeyserEntityDefinition>) {
        *self.bedrock_definition.write() = Some(definition);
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

    // ==================== Arrow/Trident Projectile Physics ====================
    //
    // Ported from: org/geysermc/geyser/entity/type/ProjectileEntity.java (renamed from
    // ThrowableEntity) and org/geysermc/geyser/entity/type/AbstractArrowEntity.java, as of
    // upstream commit 184fd1931 ("Simulate arrow / trident entity movement (#6249)"). Java
    // clients predict projectile flight between server position updates; Bedrock has no such
    // client-side prediction, so Geyser (and this port) must simulate it and push explicit
    // position updates every tick.

    /// Mark this entity as an arrow/trident so `tick()` runs client-side projectile
    /// physics instead of the (no-op, for non-living entities) lerp path below.
    /// Only called for Arrow/SpectralArrow/Trident from `JavaAddEntityTranslator` -
    /// every other entity constructed via this struct keeps `java_type == None` and
    /// is unaffected.
    pub fn mark_as_projectile(&self, java_type: JavaEntityType) {
        *self.java_type.write() = Some(java_type);
    }

    pub fn mark_as_boat(&self, variant: BoatVariant) {
        self.boat.get_or_init(|| Boat::new(self, variant));
    }

    /// We move the vehicle the player steers, or the client does
    fn lerps(&self, session: &GeyserSession) -> bool {
        self.is_living
            && !(self.java_entity_type().and_then(VehicleKind::from_java_type).is_some()
                && (session.should_simulate_vehicle(self.base.geyser_id())
                    || session.in_client_predicted_vehicle()))
    }

    /// Set the Java entity type retained for metadata dispatch.
    pub fn set_java_entity_type(&self, java_type: JavaEntityType) {
        *self.java_type.write() = Some(java_type);
    }

    /// Marks this entity as a fishing hook cast by the local session player, recording the
    /// owner's Bedrock/Geyser id for later respawn use. Only called for a hook where
    /// `cast_by_session_player` is true - every other fishing hook (other players' bobbers)
    /// keeps this at `-1` and is unaffected, matching Java's `castByPlayer` gate.
    ///
    /// Ported from: `FishingHookEntity`'s constructor storing `bedrockOwnerId`
    /// (GeyserMC/Geyser@506f8b179, #6665).
    pub fn mark_as_fishing_hook(&self, owner_geyser_id: u64) {
        self.fishing_owner_geyser_id
            .store(owner_geyser_id as i64, std::sync::atomic::Ordering::Release);
    }

    /// Called when the Bedrock client uses its rod while this hook is out. The client removes
    /// its own hook right away and assumes the retrieve succeeds. When the Java server never
    /// confirms it (e.g. a plugin cancels the retrieve), the hook is respawned on the next move
    /// Java sends for it - see [`Self::respawn_if_retrieved_by_client`].
    ///
    /// Ported from: `FishingHookEntity#markRetrievedByClient`. No-op for a hook not cast by the
    /// local session player (`fishing_owner_geyser_id == -1`).
    pub fn mark_retrieved_by_client(&self) {
        if self.fishing_owner_geyser_id.load(std::sync::atomic::Ordering::Acquire) >= 0 {
            self.fishing_retrieved_by_client.store(true, std::sync::atomic::Ordering::Release);
        }
    }

    /// Spawns this hook again under a fresh Bedrock id, at the position the move that triggered
    /// this call just applied. The client treats the id it reeled in as gone and only links its
    /// rod and line to a hook it sees spawn.
    ///
    /// Ported from: `FishingHookEntity#respawnIfRetrievedByClient`. Height/owner/hooked-target
    /// metadata restoration is not needed here: this port's fishing hook spawn never baked those
    /// into the `AddEntityPacket` metadata to begin with (see `spawn_fishing_bobber`), and hook
    /// target tracking (`setHookedEntity`) isn't ported at all - both are pre-existing gaps this
    /// fix doesn't need to touch.
    fn respawn_if_retrieved_by_client(&self, session: &GeyserSession) {
        if !self.fishing_retrieved_by_client.swap(false, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        let owner_geyser_id = self.fishing_owner_geyser_id.load(std::sync::atomic::Ordering::Acquire);
        if owner_geyser_id < 0 {
            return;
        }

        let old_geyser_id = self.base.geyser_id();
        let Some(entity_arc) = session
            .entity_cache()
            .read()
            .get_entity_by_geyser_id(old_geyser_id)
        else {
            return;
        };
        let new_geyser_id = session
            .entity_cache()
            .read()
            .reassign_geyser_id(&entity_arc);

        let position = self.base.position();
        let link = EntityLinkData::new(
            new_geyser_id as i64,
            owner_geyser_id,
            EntityLinkType::Rider,
        );
        let bedrock_packet = AddEntityPacket {
            unique_entity_id: new_geyser_id as i64,
            runtime_entity_id: new_geyser_id,
            identifier: self.entity_type.clone(),
            entity_type: 0,
            position: (position.x, position.y + self.offset, position.z),
            motion: (0.0, 0.0, 0.0),
            rotation: (self.base.pitch(), self.base.yaw()),
            head_rotation: self.base.head_yaw(),
            body_rotation: self.base.yaw(),
            attributes: Vec::new(),
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            entity_links: vec![link],
        };
        session.send_packet(&bedrock_packet);

        tracing::debug!(
            "Respawned fishing bobber under new geyser id {} (was {})",
            new_geyser_id,
            old_geyser_id
        );
    }

    /// Whether this entity is an arrow/trident using `ProjectileEntity`/
    /// `AbstractArrowEntity`'s client-side physics simulation.
    fn is_projectile(&self) -> bool {
        matches!(
            *self.java_type.read(),
            Some(JavaEntityType::Arrow | JavaEntityType::SpectralArrow | JavaEntityType::Trident)
        )
    }

    /// Client-side gravity applied to arrow/trident motion each tick.
    ///
    /// Ported from: `AbstractArrowEntity.getGravity()` - unlike the generic
    /// `ProjectileEntity.getGravity()` (which varies by entity type: potions,
    /// ender pearls, etc.), arrows/tridents use a single flat value whenever the
    /// Bedrock HAS_GRAVITY flag is set (i.e. the Java "no gravity" metadata is
    /// false), and 0 otherwise.
    fn projectile_gravity(&self) -> f32 {
        Self::projectile_gravity_for(self.base.get_flag(EntityFlag::HasGravity))
    }

    /// Pure gravity lookup, split out from [`Self::projectile_gravity`] so the exact
    /// constant can be unit tested without a `GeyserSession`.
    fn projectile_gravity_for(has_gravity: bool) -> f32 {
        if has_gravity {
            0.05
        } else {
            0.0
        }
    }

    /// Client-side drag multiplier applied to arrow/trident motion each tick.
    ///
    /// Ported from: `AbstractArrowEntity.getDrag()`.
    fn projectile_drag(&self, session: &GeyserSession) -> f32 {
        Self::projectile_drag_for(self.is_in_water(session))
    }

    /// Pure drag lookup, split out from [`Self::projectile_drag`] so the exact
    /// constant can be unit tested without a `GeyserSession`.
    fn projectile_drag_for(in_water: bool) -> f32 {
        if in_water {
            0.6
        } else {
            0.99
        }
    }

    /// Checks the block at the entity's current position for water.
    ///
    /// Ported from: `ProjectileEntity.isInWater()`.
    fn is_in_water(&self, session: &GeyserSession) -> bool {
        use crate::level::block::get_water_level;

        let pos = self.base.position();
        let block_state = session.chunk_cache().read().get_block_at(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        );
        get_water_level(block_state) != -1
    }

    /// Single physics step: advances position by the current motion, then decays
    /// motion by `drag` (all axes) and subtracts `gravity` (Y axis only).
    ///
    /// Pure function (no session/entity access) so the exact tick-over-tick math
    /// can be unit tested directly.
    ///
    /// Ported from: `ProjectileEntity.tick()`:
    /// ```java
    /// moveAbsoluteImmediate(position.add(motion), ...);
    /// float drag = getDrag();
    /// float gravity = getGravity();
    /// setMotion(motion.mul(drag).down(gravity));
    /// ```
    fn projectile_physics_step(
        position: Vec3f,
        motion: Vec3f,
        drag: f32,
        gravity: f32,
    ) -> (Vec3f, Vec3f) {
        let new_position = position.add(motion);
        let new_motion = Vec3f::new(motion.x * drag, motion.y * drag - gravity, motion.z * drag);
        (new_position, new_motion)
    }

    /// Recomputes and applies this Panda's VARIANT entity data from its stored main/hidden genes.
    ///
    /// Ported from: `PandaEntity.updateAppearance()`.
    fn update_panda_appearance(&self) {
        use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

        let variant = Self::panda_variant_for_genes(
            PandaGene::from_id(self.main_gene()),
            PandaGene::from_id(self.hidden_gene()),
        );
        self.base
            .set_entity_data(entity_data_id::VARIANT, EntityDataValue::Int(variant));
    }

    /// Pure Panda gene-to-VARIANT computation, split out so it can be unit tested directly.
    ///
    /// Ported from: `PandaEntity.updateAppearance()`:
    /// ```java
    /// if (mainGene.isRecessive) {
    ///     if (mainGene == hiddenGene) {
    ///         metadata.put(EntityDataTypes.VARIANT, mainGene.ordinal());
    ///     } else {
    ///         metadata.put(EntityDataTypes.VARIANT, Gene.NORMAL.ordinal());
    ///     }
    /// } else {
    ///     metadata.put(EntityDataTypes.VARIANT, mainGene.ordinal());
    /// }
    /// ```
    fn panda_variant_for_genes(main_gene: PandaGene, hidden_gene: PandaGene) -> i32 {
        if main_gene.is_recessive() {
            if main_gene == hidden_gene {
                main_gene.ordinal()
            } else {
                PandaGene::Normal.ordinal()
            }
        } else {
            main_gene.ordinal()
        }
    }

    /// Pure firework-rocket physics computation, split out so it can be unit tested directly.
    ///
    /// Ported from: `FireworkEntity.tick()`:
    /// ```java
    /// if (!shotAtAngle) {
    ///     setMotion(motion.mul(1.15f, 1.0f, 1.15f).add(0.0f, 0.04f, 0.0f));
    /// }
    /// float horizontalDistance = Vector2f.from(motion.getX(), motion.getZ()).length();
    /// float yaw = (float) Math.toDegrees(Math.atan2(motion.getX(), motion.getZ()));
    /// float pitch = (float) Math.toDegrees(Math.atan2(motion.getY(), horizontalDistance));
    /// ```
    /// Returns the (possibly accelerated) motion, yaw, and pitch in degrees.
    fn firework_physics_step(motion: Vec3f, shot_at_angle: bool) -> (Vec3f, f32, f32) {
        let motion = if shot_at_angle {
            motion
        } else {
            Vec3f::new(motion.x * 1.15, motion.y + 0.04, motion.z * 1.15)
        };

        let horizontal_distance = (motion.x * motion.x + motion.z * motion.z).sqrt();
        let yaw = motion.x.atan2(motion.z).to_degrees();
        let pitch = motion.y.atan2(horizontal_distance).to_degrees();
        (motion, yaw, pitch)
    }

    /// Sends the dropped item to the client.
    ///
    /// Ported from: `ItemEntity.spawnEntity()`.
    fn spawn_dropped_item(&self, session: &GeyserSession, item: &BedrockItemData) {
        let geyser_id = self.base.geyser_id();
        let position = self.base.position();
        let position = crate::entity::base::spawn_position(
            session,
            Vec3f::new(position.x, position.y + self.offset, position.z),
        );
        let motion = self.base.motion();
        session.send_packet(&AddItemEntityPacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            item_in_hand: item.to_item_data(),
            position: (position.x, position.y, position.z),
            motion: (motion.x, motion.y, motion.z),
            metadata: self.base.build_dirty_entity_data(),
            from_fishing: false,
        });
    }

    /// Removes the entity if it has fallen 64 blocks below the world minimum Y.
    ///
    /// Ported from: `ProjectileEntity.removedInVoid()`.
    fn removed_in_void(&self, session: &GeyserSession) -> bool {
        let min_y = session.dimension_min_y();
        if self.base.position().y < (min_y as f32 - 64.0) {
            session.waypoint_remove_entity(self);
            session
                .entity_cache()
                .write()
                .remove_entity_by_geyser_id(self.base.geyser_id());

            use bedrock_protocol_rs::packet::RemoveEntityPacket;
            session.send_packet(&RemoveEntityPacket::new(self.base.geyser_id() as i64));

            tracing::trace!(
                "Projectile entity {} removed in void",
                self.base.geyser_id()
            );
            true
        } else {
            false
        }
    }

    /// Sends a `MoveEntityDeltaPacket` for the new projectile position.
    ///
    /// Rotation is left unchanged here: Java's `AbstractArrowEntity` derives
    /// yaw/pitch/head_yaw from the motion vector instead of using server-sent
    /// rotation (`setYaw`/`setPitch`/`setHeadYaw` are no-ops there), but that
    /// motion-based rotation override predates upstream commit 184fd1931 and is
    /// not yet ported here - see CLAUDE.md "Current Debug Status" follow-up notes.
    /// Position simulation (this commit's actual scope) is independent of it.
    ///
    /// Ported from: `ProjectileEntity.moveAbsoluteImmediate()`.
    fn move_projectile_immediate(&self, session: &GeyserSession, position: Vec3f) {
        use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

        let mut packet = MoveEntityDeltaPacket::new(self.base.geyser_id());

        let on_ground = self.base.is_on_ground();
        if on_ground {
            packet.set_flag(MoveEntityDeltaFlag::OnGround, true);
        }

        let current = self.base.position();
        if current.x != position.x {
            packet.set_flag(MoveEntityDeltaFlag::HasX, true);
            packet.x = position.x + self.offset;
        }
        if current.y != position.y {
            packet.set_flag(MoveEntityDeltaFlag::HasY, true);
            packet.y = position.y + self.offset;
        }
        if current.z != position.z {
            packet.set_flag(MoveEntityDeltaFlag::HasZ, true);
            packet.z = position.z + self.offset;
        }

        self.base.set_position(position);

        if packet.flags != 0 {
            session.queue_packet_immediately(&packet);
        }
    }

    /// Sends a `MoveEntityDeltaPacket` for a firework rocket's new self-propelled position and
    /// rotation - unlike [`Self::move_projectile_immediate`], rotation is included since Java's
    /// `FireworkEntity.tick()` explicitly derives yaw/pitch from the motion vector every tick.
    ///
    /// Ported from: `ProjectileEntity.moveAbsoluteImmediate()`, called from
    /// `FireworkEntity.tick()` with `isOnGround=false, teleported=false`.
    fn move_firework_immediate(&self, session: &GeyserSession, position: Vec3f, yaw: f32, pitch: f32) {
        use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

        let mut packet = MoveEntityDeltaPacket::new(self.base.geyser_id());

        let current = self.base.position();
        if current.x != position.x {
            packet.set_flag(MoveEntityDeltaFlag::HasX, true);
            packet.x = position.x + self.offset;
        }
        if current.y != position.y {
            packet.set_flag(MoveEntityDeltaFlag::HasY, true);
            packet.y = position.y + self.offset;
        }
        if current.z != position.z {
            packet.set_flag(MoveEntityDeltaFlag::HasZ, true);
            packet.z = position.z + self.offset;
        }
        self.base.set_position(position);

        if self.base.yaw() != yaw {
            packet.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            self.base.set_yaw(yaw);
            packet.yaw = yaw;
        }
        if self.base.pitch() != pitch {
            packet.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            self.base.set_pitch(pitch);
            packet.pitch = pitch;
        }
        // Java passes `yaw` for `headYaw` too.
        if self.base.head_yaw() != yaw {
            packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            self.base.set_head_yaw(yaw);
            packet.head_yaw = yaw;
        }

        if packet.flags != 0 {
            session.queue_packet_immediately(&packet);
        }
    }

    /// Client-side simulation of arrow/trident flight for a single tick.
    ///
    /// Ported from: `ProjectileEntity.tick()` + `AbstractArrowEntity`'s
    /// `getGravity()`/`getDrag()` overrides (upstream commit 184fd1931).
    fn tick_projectile(&self, session: &GeyserSession) {
        use std::sync::atomic::Ordering;

        // In-ground arrows/tridents stay put until the Java server removes them or
        // sends a new position - matches `AbstractArrowEntity.tick()`'s early return.
        if self.in_ground.load(Ordering::Relaxed) {
            return;
        }

        // Matches `ProjectileEntity.tick()`'s `removedInVoid()` guard. (Arrows/tridents
        // are never entity vehicles/passengers in this port, so the Java `vehicle != null`
        // half of that guard has no equivalent here.)
        if self.removed_in_void(session) {
            return;
        }

        let position = self.base.position();
        let motion = self.base.motion();
        let gravity = self.projectile_gravity();
        let drag = self.projectile_drag(session);

        let (new_position, new_motion) =
            Self::projectile_physics_step(position, motion, drag, gravity);

        self.move_projectile_immediate(session, new_position);
        self.base.set_motion(new_motion);
    }
}

impl Entity for CachedEntityWithType {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &str {
        &self.entity_type
    }

    fn selected_bedrock_definition(
        &self,
    ) -> Option<Arc<dyn geyserite_api::GeyserEntityDefinition>> {
        self.bedrock_definition.read().clone()
    }

    fn mark_retrieved_by_client(&self) {
        CachedEntityWithType::mark_retrieved_by_client(self);
    }

    fn bedrock_offset(&self) -> f32 {
        self.offset
    }

    fn is_living_entity(&self) -> bool {
        self.is_living
    }

    fn is_alive(&self) -> bool {
        self.base.is_valid() && (!self.is_living || *self.health.read() > 0.0)
    }

    fn java_entity_type(&self) -> Option<JavaEntityType> {
        *self.java_type.read()
    }

    fn handles_interaction_results(&self) -> bool {
        self.java_entity_type() == Some(JavaEntityType::Mooshroom)
    }

    fn set_projectile_in_ground(&self, in_ground: bool) {
        self.in_ground
            .store(in_ground, std::sync::atomic::Ordering::Relaxed);
    }

    fn fuse_tick_time(&self) -> i32 {
        self.fuse_tick_time
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    fn set_fuse_tick_time(&self, fuse_tick_time: i32) {
        self.fuse_tick_time
            .store(fuse_tick_time, std::sync::atomic::Ordering::Relaxed);
    }

    fn set_dropped_item(&self, session: &GeyserSession, item: BedrockItemData) {
        use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType, RemoveEntityPacket};

        let geyser_id = self.base.geyser_id();
        let previous = self.dropped_item.write().replace(item.clone());
        match previous {
            None => self.spawn_dropped_item(session, &item),
            Some(previous) if previous.is_same_item(&item) => {
                if previous.count != item.count {
                    session.send_packet(&EntityEventPacket {
                        runtime_entity_id: geyser_id,
                        event_type: EntityEventType::UpdateItemStackSize,
                        data: i32::from(item.count),
                        fire_at_position: None,
                    });
                }
            }
            Some(_) => {
                session.send_packet(&RemoveEntityPacket::new(geyser_id as i64));
                self.spawn_dropped_item(session, &item);
            }
        }
    }

    fn is_awaiting_spawn(&self) -> bool {
        self.java_entity_type() == Some(JavaEntityType::Item) && self.dropped_item.read().is_none()
    }

    fn boat(&self) -> Option<&Boat> {
        self.boat.get()
    }

    fn set_shot_at_angle(&self, shot_at_angle: bool) {
        self.shot_at_angle
            .store(shot_at_angle, std::sync::atomic::Ordering::Relaxed);
    }

    fn set_attached_to_entity(&self, attached_to_entity: bool) {
        self.attached_to_entity
            .store(attached_to_entity, std::sync::atomic::Ordering::Relaxed);
    }

    fn main_gene(&self) -> i32 {
        self.main_gene.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn set_main_gene(&self, main_gene: i32) {
        self.main_gene
            .store(main_gene, std::sync::atomic::Ordering::Relaxed);
        self.update_panda_appearance();
    }

    fn hidden_gene(&self) -> i32 {
        self.hidden_gene.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn set_hidden_gene(&self, hidden_gene: i32) {
        self.hidden_gene
            .store(hidden_gene, std::sync::atomic::Ordering::Relaxed);
        self.update_panda_appearance();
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

    fn equipment_item(
        &self,
        slot: crate::entity::EquipmentSlot,
    ) -> crate::inventory::GeyserItemStack {
        self.equipment
            .read()
            .get(&slot)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY)
    }

    fn update_main_hand(&self, session: &GeyserSession) {
        if !self.is_living {
            return;
        }
        let item = self
            .equipment
            .read()
            .get(&crate::entity::EquipmentSlot::MainHand)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        use crate::entity::living::item_to_item_data_with_session;
        use bedrock_protocol_rs::packet::MobEquipmentPacket;
        let packet = MobEquipmentPacket::new(
            self.base.geyser_id(),
            item_to_item_data_with_session(session, &item),
        )
        .with_inventory_slot(0)
        .with_hotbar_slot(0)
        .with_container_id(0);
        session.send_packet(&packet);
    }

    fn update_off_hand(&self, session: &GeyserSession) {
        if !self.is_living {
            return;
        }
        let item = self
            .equipment
            .read()
            .get(&crate::entity::EquipmentSlot::OffHand)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        use crate::entity::living::item_to_item_data_with_session;
        use bedrock_protocol_rs::packet::MobEquipmentPacket;
        let packet = MobEquipmentPacket::new(
            self.base.geyser_id(),
            item_to_item_data_with_session(session, &item),
        )
        .with_inventory_slot(0)
        .with_hotbar_slot(0)
        .with_container_id(119);
        session.send_packet(&packet);
    }

    fn update_armor(&self, session: &GeyserSession) {
        if !self.is_living {
            return;
        }

        let equipment = self.equipment.read();
        let mut helmet = equipment
            .get(&crate::entity::EquipmentSlot::Helmet)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        let mut chestplate = equipment
            .get(&crate::entity::EquipmentSlot::Chestplate)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        let leggings = equipment
            .get(&crate::entity::EquipmentSlot::Leggings)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        let boots = equipment
            .get(&crate::entity::EquipmentSlot::Boots)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        let body = equipment
            .get(&crate::entity::EquipmentSlot::Body)
            .cloned()
            .unwrap_or(crate::inventory::GeyserItemStack::EMPTY);
        drop(equipment);

        // Matches LivingEntity.updateArmor (Geyser Java): an entity with a banner in the
        // Java helmet slot renders it in the Bedrock chestplate slot instead.
        let helmet_is_banner = session.tag_cache().is_banner(helmet.java_id());
        let chestplate_is_banner = session.tag_cache().is_banner(chestplate.java_id());

        if chestplate.is_empty() && helmet_is_banner {
            chestplate = helmet;
            helmet = crate::inventory::GeyserItemStack::EMPTY;
        } else if chestplate_is_banner {
            chestplate = crate::inventory::GeyserItemStack::EMPTY;
        }

        crate::entity::living::send_mob_armor_equipment(
            session,
            self.base.geyser_id(),
            &helmet,
            &chestplate,
            &leggings,
            &boots,
            &body,
        );
    }

    fn health(&self) -> f32 {
        *self.health.read()
    }

    fn max_health(&self) -> f32 {
        *self.max_health.read()
    }

    fn set_max_health(&self, max_health: f32) {
        *self.max_health.write() = max_health;
    }

    fn set_health(&self, health: f32) -> bool {
        let health = health.max(0.0);
        let mut h = self.health.write();
        if (*h - health).abs() < f32::EPSILON {
            return false;
        }
        *h = health;
        // If health exceeds max, bump max
        let mut mh = self.max_health.write();
        if health > *mh {
            *mh = health;
        }
        true
    }

    fn is_tickable(&self) -> bool {
        // Matches LivingEntity::is_tickable (entity/living.rs) - lerp_steps starts at 0
        // and tick() below already no-ops until a position sync sets it, so it's safe
        // (and necessary, now that the lerp system exists) to always register for ticks.
        true
    }

    fn tick(&self, session: &GeyserSession) {
        // Arrow/trident client-side projectile physics simulation takes priority over
        // (and is mutually exclusive with) the living-entity lerp path below - arrows and
        // tridents are never living entities. See "Arrow/Trident Projectile Physics" above.
        if self.is_projectile() {
            self.tick_projectile(session);
            return;
        }
        if let Some(boat) = self.boat() {
            boat.tick(session, self);
            return;
        }

        // Firework rocket self-propelling flight physics.
        //
        // Ported from: `FireworkEntity.tick()` (Geyser@5da8f379b, "Simulate firework rocket
        // movement to smooth out their flight on Bedrock"). Gated on the Bedrock identifier (not
        // `java_entity_type()`, same reasoning as the Sulfur Cube case below) since Firework
        // rockets don't set `java_type` either.
        if self.entity_type == "minecraft:fireworks_rocket" {
            use std::sync::atomic::Ordering;

            // A rocket attached to an entity is moved by that entity instead.
            if self.removed_in_void(session)
                || self.base.vehicle().is_some()
                || self.attached_to_entity.load(Ordering::Relaxed)
            {
                return;
            }

            let shot_at_angle = self.shot_at_angle.load(Ordering::Relaxed);
            let (new_motion, yaw, pitch) =
                Self::firework_physics_step(self.base.motion(), shot_at_angle);
            self.base.set_motion(new_motion);

            let new_position = self.base.position().add(new_motion);
            self.move_firework_immediate(session, new_position, yaw, pitch);
            return;
        }

        // Sulfur Cube fuse countdown (26.2 "Chaos Cubed" diamond merge).
        //
        // Ported from: `SulfurCubeEntity.tick()`. Gated on the Bedrock identifier (not
        // `java_entity_type()`, which this struct only populates for arrow/trident projectile
        // dispatch - see the `java_type` field docs) since every other entity type's
        // `fuse_tick_time` stays at its default `-1` forever and this block is then a no-op
        // for them anyway; the explicit check just avoids the per-tick atomic load/compare for
        // entities that can never have it set.
        if self.entity_type == "minecraft:sulfur_cube" {
            use std::sync::atomic::Ordering;

            let current = self.fuse_tick_time.load(Ordering::Relaxed);
            let new_value = if current > 0 { current - 1 } else { current };
            if new_value != current {
                self.fuse_tick_time.store(new_value, Ordering::Relaxed);
            }

            let previous = self.previous_fuse_tick_time.load(Ordering::Relaxed);
            if previous != new_value {
                use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
                self.base
                    .set_entity_data(entity_data_id::FUSE_TIME, EntityDataValue::Int(new_value));
                crate::entity::send_dirty_entity_data(session, self);
                self.previous_fuse_tick_time
                    .store(new_value, Ordering::Relaxed);
            }
        }

        let lerp_steps = *self.lerp_steps.read();
        if lerp_steps <= 0 {
            return;
        }

        use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

        let time = 1.0 / lerp_steps as f32;
        let current_pos = self.base.position();
        let target_pos = *self.lerp_position.read();

        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let lerp_x = lerp(current_pos.x, target_pos.x, time);
        let lerp_y = lerp(current_pos.y, target_pos.y, time);
        let lerp_z = lerp(current_pos.z, target_pos.z, time);

        let mut flags: u16 = 0;
        if lerp_x != current_pos.x {
            flags |= MoveEntityDeltaFlag::HasX.bit();
        }
        if lerp_y != current_pos.y {
            flags |= MoveEntityDeltaFlag::HasY.bit();
        }
        if lerp_z != current_pos.z {
            flags |= MoveEntityDeltaFlag::HasZ.bit();
        }
        if *self.dirty_yaw.read() {
            flags |= MoveEntityDeltaFlag::HasYaw.bit();
        }
        if *self.dirty_head_yaw.read() {
            flags |= MoveEntityDeltaFlag::HasHeadYaw.bit();
        }
        if *self.dirty_pitch.read() {
            flags |= MoveEntityDeltaFlag::HasPitch.bit();
        }
        if self.base.is_on_ground() {
            flags |= MoveEntityDeltaFlag::OnGround.bit();
        }
        flags |= MoveEntityDeltaFlag::Teleporting.bit();

        let packet = MoveEntityDeltaPacket {
            runtime_entity_id: self.base.geyser_id(),
            flags,
            delta_x: 0,
            delta_y: 0,
            delta_z: 0,
            x: lerp_x,
            y: lerp_y,
            z: lerp_z,
            pitch: self.base.pitch(),
            yaw: self.base.yaw(),
            head_yaw: self.base.head_yaw(),
        };

        // Clear dirty rotation flags
        *self.dirty_yaw.write() = false;
        *self.dirty_pitch.write() = false;
        *self.dirty_head_yaw.write() = false;

        session.queue_packet_immediately(&packet);

        self.base.set_position(Vec3f::new(lerp_x, lerp_y, lerp_z));
        *self.lerp_steps.write() = lerp_steps - 1;
    }

    fn move_relative(
        &self,
        delta_x: f64,
        delta_y: f64,
        delta_z: f64,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        session: &GeyserSession,
    ) {
        use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

        let rel_x = delta_x / 4096.0;
        let rel_y = delta_y / 4096.0;
        let rel_z = delta_z / 4096.0;

        let geyser_id = self.base.geyser_id();
        if session.should_simulate_vehicle(geyser_id) {
            return;
        }
        let (pitch, head_yaw) = if self.boat().is_some() { (0.0, yaw) } else { (pitch, head_yaw) };
        let moved = Vec3f::new(rel_x as f32, rel_y as f32, rel_z as f32);
        session.sync_client_vehicle_position(geyser_id, self.base.position().add(moved));

        let has_movement = rel_x != 0.0 || rel_y != 0.0 || rel_z != 0.0;

        // Lerp path: living entities near the player get 3 interpolated packets
        // matching Java's LivingEntity.moveRelative → tick() producing 3 MoveEntityDelta
        if self.lerps(session) && has_movement {
            let current_pos = self.base.position();
            let player_pos = session.player_entity().position();
            let dx = current_pos.x - player_pos.x;
            let dy = current_pos.y - player_pos.y;
            let dz = current_pos.z - player_pos.z;
            let distance_sq = dx * dx + dy * dy + dz * dz;

            if distance_sq < 4096.0 {
                let dirty_pitch = pitch != self.base.pitch();
                let dirty_yaw = yaw != self.base.yaw();
                let dirty_head_yaw = head_yaw != self.base.head_yaw();

                self.base.set_yaw(yaw);
                self.base.set_pitch(pitch);
                self.base.set_head_yaw(head_yaw);
                self.base.set_on_ground(on_ground);

                // Calculate lerp target (accumulate on existing lerp if steps remain)
                let lerp_steps = *self.lerp_steps.read();
                let base_pos = if lerp_steps == 0 {
                    current_pos
                } else {
                    *self.lerp_position.read()
                };
                let target = Vec3f::new(
                    base_pos.x + rel_x as f32,
                    base_pos.y + rel_y as f32,
                    base_pos.z + rel_z as f32,
                );
                *self.lerp_position.write() = target;
                *self.lerp_steps.write() = 3;

                // Immediately produce 3 interpolated packets (simulating 3 tick() calls)
                // Java: time = 1/lerpSteps; pos = lerp(pos, target, time); lerpSteps--
                let mut pos = current_pos;
                for steps_remaining in (1..=3).rev() {
                    let t = 1.0 / steps_remaining as f32;
                    let lerp_x = pos.x + (target.x - pos.x) * t;
                    let lerp_y = pos.y + (target.y - pos.y) * t;
                    let lerp_z = pos.z + (target.z - pos.z) * t;

                    let mut flags: u16 = 0;
                    if lerp_x != pos.x {
                        flags |= MoveEntityDeltaFlag::HasX.bit();
                    }
                    if lerp_y != pos.y {
                        flags |= MoveEntityDeltaFlag::HasY.bit();
                    }
                    if lerp_z != pos.z {
                        flags |= MoveEntityDeltaFlag::HasZ.bit();
                    }
                    if dirty_yaw {
                        flags |= MoveEntityDeltaFlag::HasYaw.bit();
                    }
                    if dirty_head_yaw {
                        flags |= MoveEntityDeltaFlag::HasHeadYaw.bit();
                    }
                    if dirty_pitch {
                        flags |= MoveEntityDeltaFlag::HasPitch.bit();
                    }
                    if on_ground {
                        flags |= MoveEntityDeltaFlag::OnGround.bit();
                    }
                    flags |= MoveEntityDeltaFlag::Teleporting.bit();

                    let packet = MoveEntityDeltaPacket {
                        runtime_entity_id: self.base.geyser_id(),
                        flags,
                        delta_x: 0,
                        delta_y: 0,
                        delta_z: 0,
                        x: lerp_x,
                        y: lerp_y + self.offset,
                        z: lerp_z,
                        pitch: self.base.pitch(),
                        yaw: self.base.yaw(),
                        head_yaw: self.base.head_yaw(),
                    };
                    session.send_packet(&packet);

                    pos = Vec3f::new(lerp_x, lerp_y, lerp_z);
                }

                self.base.set_position(pos);
                *self.lerp_steps.write() = 0;
                return;
            }
        }

        // Direct path: non-living entities, rotation-only, or far from player
        let old_pitch = self.base.pitch();
        let old_yaw = self.base.yaw();
        let old_head_yaw = self.base.head_yaw();

        let pos = self.base.position();
        let new_pos = Vec3f::new(
            pos.x + rel_x as f32,
            pos.y + rel_y as f32,
            pos.z + rel_z as f32,
        );

        // Bedrock-space position: add the entity definition's Y offset (e.g. 0.125 for
        // dropped items, 0.49 for TNT) on top of the stored Java-space position. Matches
        // Java's `Entity.bedrockPosition()` (GeyserMC/Geyser@cc7ae040f) - `self.base`
        // always stores the raw Java-space position, offset applied at packet-build time.
        let mut pkt = MoveEntityDeltaPacket::new(self.base.geyser_id());
        if rel_x != 0.0 {
            pkt.set_flag(MoveEntityDeltaFlag::HasX, true);
            pkt.x = new_pos.x;
        }
        if rel_y != 0.0 {
            pkt.set_flag(MoveEntityDeltaFlag::HasY, true);
            pkt.y = new_pos.y + self.offset;
        }
        if rel_z != 0.0 {
            pkt.set_flag(MoveEntityDeltaFlag::HasZ, true);
            pkt.z = new_pos.z;
        }
        if pitch != old_pitch {
            pkt.set_flag(MoveEntityDeltaFlag::HasPitch, true);
            pkt.pitch = pitch;
        }
        if yaw != old_yaw {
            pkt.set_flag(MoveEntityDeltaFlag::HasYaw, true);
            pkt.yaw = yaw;
        }
        if head_yaw != old_head_yaw {
            pkt.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true);
            pkt.head_yaw = head_yaw;
        }
        if on_ground {
            pkt.set_flag(MoveEntityDeltaFlag::OnGround, true);
        }
        session.send_packet(&pkt);

        self.base.set_position(new_pos);
        self.base.set_rotation(yaw, pitch, head_yaw);
        self.base.set_on_ground(on_ground);

        self.respawn_if_retrieved_by_client(session);
    }

    fn move_absolute(
        &self,
        position: Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
        session: &GeyserSession,
    ) {
        use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

        // Lerp path for living entities with small movements near player
        // Java: LivingEntity.moveAbsolute - lerps if pos distance < 64 blocks AND player distance < 64 blocks
        if self.lerps(session) {
            let current_pos = self.base.position();
            let player_pos = session.player_entity().position();
            let pos_dx = position.x - current_pos.x;
            let pos_dy = position.y - current_pos.y;
            let pos_dz = position.z - current_pos.z;
            let pos_dist_sq = pos_dx * pos_dx + pos_dy * pos_dy + pos_dz * pos_dz;
            let pdx = position.x - player_pos.x;
            let pdy = position.y - player_pos.y;
            let pdz = position.z - player_pos.z;
            let player_dist_sq = pdx * pdx + pdy * pdy + pdz * pdz;

            if pos_dist_sq < 4096.0 && player_dist_sq < 4096.0 {
                self.base.set_yaw(yaw);
                self.base.set_pitch(pitch);
                self.base.set_head_yaw(head_yaw);
                self.base.set_on_ground(on_ground);

                let target = position;
                // Immediately produce 3 interpolated packets
                let mut pos = current_pos;
                for steps_remaining in (1..=3).rev() {
                    let t = 1.0 / steps_remaining as f32;
                    let lerp_x = pos.x + (target.x - pos.x) * t;
                    let lerp_y = pos.y + (target.y - pos.y) * t;
                    let lerp_z = pos.z + (target.z - pos.z) * t;

                    let mut flags: u16 = 0;
                    if lerp_x != pos.x {
                        flags |= MoveEntityDeltaFlag::HasX.bit();
                    }
                    if lerp_y != pos.y {
                        flags |= MoveEntityDeltaFlag::HasY.bit();
                    }
                    if lerp_z != pos.z {
                        flags |= MoveEntityDeltaFlag::HasZ.bit();
                    }
                    // moveAbsolute always marks all rotations dirty
                    flags |= MoveEntityDeltaFlag::HasYaw.bit();
                    flags |= MoveEntityDeltaFlag::HasHeadYaw.bit();
                    flags |= MoveEntityDeltaFlag::HasPitch.bit();
                    if on_ground {
                        flags |= MoveEntityDeltaFlag::OnGround.bit();
                    }
                    flags |= MoveEntityDeltaFlag::Teleporting.bit();

                    let packet = MoveEntityDeltaPacket {
                        runtime_entity_id: self.base.geyser_id(),
                        flags,
                        delta_x: 0,
                        delta_y: 0,
                        delta_z: 0,
                        x: lerp_x,
                        y: lerp_y + self.offset,
                        z: lerp_z,
                        pitch: self.base.pitch(),
                        yaw: self.base.yaw(),
                        head_yaw: self.base.head_yaw(),
                    };
                    session.send_packet(&packet);
                    pos = Vec3f::new(lerp_x, lerp_y, lerp_z);
                }

                self.base.set_position(pos);
                return;
            }
        }

        // Direct path: non-living entities or far movement. Bedrock-space position adds
        // the entity definition's Y offset on top of the stored Java-space position -
        // matches Java's `Entity.bedrockPosition()` (GeyserMC/Geyser@cc7ae040f).
        use bedrock_protocol_rs::packet::MoveEntityAbsolutePacket;
        use bedrock_protocol_rs::types::Vector3f;

        let (yaw, pitch, head_yaw) = if self.boat().is_some() {
            (yaw + 90.0, self.base.pitch(), yaw + 90.0)
        } else {
            (yaw, pitch, head_yaw)
        };
        let packet = MoveEntityAbsolutePacket {
            runtime_entity_id: self.base.geyser_id(),
            position: Vector3f::new(position.x, position.y + self.offset, position.z),
            rotation: Vector3f::new(pitch, yaw, head_yaw),
            on_ground,
            teleported,
            force_move: false,
            force_completion: false,
        };
        session.send_packet(&packet);

        self.base.set_position(position);
        self.base.set_rotation(yaw, pitch, head_yaw);
        self.base.set_on_ground(on_ground);

        self.respawn_if_retrieved_by_client(session);
    }
}

impl geyserite_api::GeyserEntity for CachedEntityWithType {
    fn java_id(&self) -> i32 {
        self.base.entity_id()
    }

    fn geyser_id(&self) -> u64 {
        self.base.geyser_id()
    }

    fn uuid(&self) -> uuid::Uuid {
        self.base.uuid()
    }

    fn definition(&self) -> Arc<dyn GeyserEntityDefinition> {
        self.bedrock_definition
            .read()
            .clone()
            .expect("GeyserEntity is exposed only after its definition is selected")
    }

    fn position(&self) -> geyserite_api::Vector3f {
        let position = self.base.position();
        geyserite_api::Vector3f::new(position.x, position.y, position.z)
    }

    fn update_property(
        &self,
        identifier: &geyserite_api::Identifier,
        value: Option<geyserite_api::EntityPropertyValue>,
    ) -> Result<(), String> {
        self.base
            .update_entity_property(identifier, value)
            .map_err(|error| error.to_string())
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
        let player = session
            .entity_cache()
            .read()
            .get_player_entity(&packet.uuid);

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
                crate::privacy::runtime_detail(&packet.uuid)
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

        // Bedrock renders dropped items above their Java position (0.125 by default -
        // see EntityDefinitions.ITEM in Java). Matches Java's
        // `itemPacket.setPosition(position.add(0d, this.definition.offset(), 0d))`
        // (ItemEntity.java, both before and after GeyserMC/Geyser@cc7ae040f).
        let offset = ENTITY_DEFINITIONS
            .get(JavaEntityType::Item)
            .map(|def| def.offset)
            .unwrap_or(0.0);

        // Nothing is sent yet: what the item is arrives with the entity metadata, and
        // `set_dropped_item` spawns it then. The cached position
        // stays Java-space (no offset baked in) - `offset` is applied at packet-build time
        // for this spawn packet and for subsequent moves (see `CachedEntityWithType::offset`).
        let position = Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
        let motion = Vec3f::new(
            packet.velocity_x as f32,
            packet.velocity_y as f32,
            packet.velocity_z as f32,
        );

        let entity = Arc::new(CachedEntityWithType::with_offset(
            packet.entity_id,
            geyser_id,
            packet.uuid,
            "minecraft:item",
            position,
            motion,
            packet.yaw,
            packet.pitch,
            packet.head_yaw,
            false,
            offset,
        ));
        entity.set_java_entity_type(JavaEntityType::Item);

        let spawned = {
            let cache = session.entity_cache().write();
            cache.spawn_entity(entity.clone())
        };
        if spawned {
            session.waypoint_add_entity(entity.as_ref());
        }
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
        let cast_by_session_player = owner_id == session.player_entity().entity_id();

        // Get next Geyser entity ID
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Create cached entity
        let entity = Arc::new(CachedEntityWithType::with_offset(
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
            definition.offset,
        ));

        // Cache the entity
        {
            let cache = session.entity_cache().write();
            if !cache.spawn_entity(entity.clone()) {
                tracing::debug!("Entity {} already exists in cache", packet.entity_id);
                return false;
            }
        }
        if cast_by_session_player {
            session.add_local_fishing_hook(packet.entity_id);
            entity.mark_as_fishing_hook(owner_geyser_id);
        }
        session.waypoint_add_entity(entity.as_ref());

        // Create entity link to owner (fishing line)
        let link = EntityLinkData::new(
            geyser_id as i64,
            owner_geyser_id as i64,
            EntityLinkType::Rider,
        );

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

#[cfg(test)]
mod offset_tests {
    //! Covers the Bedrock-space Y offset on `CachedEntityWithType`, added to fix dropped
    //! items spawning 0.125 blocks too low (missing `EntityDefinitions.ITEM.offset()`,
    //! which Java's `ItemEntity.spawnEntity()` has always applied - see
    //! `upstream/GeyserMC/Geyser/core/.../entity/type/ItemEntity.java`). The stored
    //! `EntityBase` position always stays Java-space; the offset is applied only when
    //! building outgoing Bedrock packets - matching the `Entity.position()` /
    //! `Entity.bedrockPosition()` split introduced in GeyserMC/Geyser@cc7ae040f.

    use super::*;
    use crate::entity::JavaEntityType;

    #[test]
    fn item_definition_has_nonzero_offset() {
        // Guards the assumption `spawn_item` relies on: if this ever regresses to 0.0,
        // dropped items would silently lose their spawn-height fix again.
        let def = ENTITY_DEFINITIONS
            .get(JavaEntityType::Item)
            .expect("item entity definition must exist");
        assert!((def.offset - 0.125).abs() < f32::EPSILON);
    }

    #[test]
    fn with_offset_stores_offset_and_keeps_java_space_position() {
        let java_pos = Vec3f::new(1.0, 64.0, -3.0);
        let entity = CachedEntityWithType::with_offset(
            42,
            100,
            uuid::Uuid::nil(),
            "minecraft:item",
            java_pos,
            Vec3f::zero(),
            0.0,
            0.0,
            0.0,
            false,
            0.125,
        );

        assert_eq!(entity.offset(), 0.125);
        // The stored position must remain the raw Java-space position (no offset baked
        // in) - offset is applied only at packet-build time in move_relative/move_absolute.
        let stored = entity.base().position();
        assert_eq!(stored.x, java_pos.x);
        assert_eq!(stored.y, java_pos.y);
        assert_eq!(stored.z, java_pos.z);
    }

    #[test]
    fn with_living_defaults_offset_to_zero() {
        let entity = CachedEntityWithType::with_living(
            1,
            2,
            uuid::Uuid::nil(),
            "minecraft:zombie",
            Vec3f::new(0.0, 0.0, 0.0),
            Vec3f::zero(),
            0.0,
            0.0,
            0.0,
            true,
        );
        assert_eq!(entity.offset(), 0.0);
    }

    #[test]
    fn new_defaults_offset_to_zero() {
        let entity = CachedEntityWithType::new(
            1,
            2,
            uuid::Uuid::nil(),
            "minecraft:egg",
            Vec3f::new(0.0, 0.0, 0.0),
            Vec3f::zero(),
            0.0,
            0.0,
            0.0,
        );
        assert_eq!(entity.offset(), 0.0);
    }
}

#[cfg(test)]
mod projectile_physics_tests {
    //! Covers the arrow/trident client-side projectile physics simulation ported from
    //! upstream commit 184fd1931 ("Simulate arrow / trident entity movement (#6249)"):
    //! `ProjectileEntity.tick()`'s position/motion update, and
    //! `AbstractArrowEntity.getGravity()`/`getDrag()`'s exact constants.

    use super::*;

    fn arrow(position: Vec3f, motion: Vec3f) -> CachedEntityWithType {
        let entity = CachedEntityWithType::new(
            1,
            100,
            uuid::Uuid::nil(),
            "minecraft:arrow",
            position,
            motion,
            0.0,
            0.0,
            0.0,
        );
        entity.mark_as_projectile(JavaEntityType::Arrow);
        entity
    }

    #[test]
    fn gravity_matches_java_abstract_arrow_entity() {
        // AbstractArrowEntity.getGravity(): 0.05 if HAS_GRAVITY, else 0.
        assert!((CachedEntityWithType::projectile_gravity_for(true) - 0.05).abs() < f32::EPSILON);
        assert_eq!(CachedEntityWithType::projectile_gravity_for(false), 0.0);
    }

    #[test]
    fn drag_matches_java_abstract_arrow_entity() {
        // AbstractArrowEntity.getDrag(): 0.6 in water, else 0.99 (arrows/tridents use a
        // flat drag, unlike the generic ProjectileEntity.getDrag() which varies by type).
        assert!((CachedEntityWithType::projectile_drag_for(true) - 0.6).abs() < f32::EPSILON);
        assert!((CachedEntityWithType::projectile_drag_for(false) - 0.99).abs() < f32::EPSILON);
    }

    #[test]
    fn projectile_gravity_follows_has_gravity_flag() {
        let entity = arrow(Vec3f::zero(), Vec3f::zero());
        // EntityBase defaults HAS_GRAVITY to true.
        assert!((entity.projectile_gravity() - 0.05).abs() < f32::EPSILON);

        entity.base.set_flag(EntityFlag::HasGravity, false);
        assert_eq!(entity.projectile_gravity(), 0.0);
    }

    #[test]
    fn single_tick_physics_step_matches_hand_computed_values() {
        // Ported from: ProjectileEntity.tick() -
        //   moveAbsoluteImmediate(position.add(motion), ...);
        //   motion = motion.mul(drag).down(gravity);
        let position = Vec3f::new(0.0, 100.0, 0.0);
        let motion = Vec3f::new(1.0, 0.5, 2.0);
        let drag = 0.99;
        let gravity = 0.05;

        let (new_position, new_motion) =
            CachedEntityWithType::projectile_physics_step(position, motion, drag, gravity);

        // Position advances by the *pre-tick* motion (drag/gravity apply after).
        assert!((new_position.x - 1.0).abs() < 1e-6);
        assert!((new_position.y - 100.5).abs() < 1e-6);
        assert!((new_position.z - 2.0).abs() < 1e-6);

        // Motion decays by drag on all axes, gravity subtracts from Y only.
        assert!((new_motion.x - (1.0 * 0.99)).abs() < 1e-6);
        assert!((new_motion.y - (0.5 * 0.99 - 0.05)).abs() < 1e-6);
        assert!((new_motion.z - (2.0 * 0.99)).abs() < 1e-6);
    }

    fn firework(position: Vec3f, motion: Vec3f) -> CachedEntityWithType {
        CachedEntityWithType::new(
            1,
            100,
            uuid::Uuid::nil(),
            "minecraft:fireworks_rocket",
            position,
            motion,
            0.0,
            0.0,
            0.0,
        )
    }

    #[test]
    fn firework_shot_at_angle_and_attached_to_entity_accessors_round_trip() {
        let entity = firework(Vec3f::zero(), Vec3f::zero());
        assert!(!entity.shot_at_angle.load(std::sync::atomic::Ordering::Relaxed));
        assert!(!entity.attached_to_entity.load(std::sync::atomic::Ordering::Relaxed));

        crate::entity::Entity::set_shot_at_angle(&entity, true);
        crate::entity::Entity::set_attached_to_entity(&entity, true);
        assert!(entity.shot_at_angle.load(std::sync::atomic::Ordering::Relaxed));
        assert!(entity.attached_to_entity.load(std::sync::atomic::Ordering::Relaxed));

        crate::entity::Entity::set_shot_at_angle(&entity, false);
        crate::entity::Entity::set_attached_to_entity(&entity, false);
        assert!(!entity.shot_at_angle.load(std::sync::atomic::Ordering::Relaxed));
        assert!(!entity.attached_to_entity.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn panda_variant_uses_main_gene_when_dominant() {
        // Ported from: PandaEntity.updateAppearance() - dominant genes always show through.
        let variant = CachedEntityWithType::panda_variant_for_genes(PandaGene::Playful, PandaGene::Brown);
        assert_eq!(variant, PandaGene::Playful.ordinal());
    }

    #[test]
    fn panda_variant_shows_recessive_gene_only_when_both_genes_match() {
        // Ported from: PandaEntity.updateAppearance() -
        //   if (mainGene.isRecessive) { if (mainGene == hiddenGene) { ... } else { NORMAL } }
        let matching = CachedEntityWithType::panda_variant_for_genes(PandaGene::Brown, PandaGene::Brown);
        assert_eq!(matching, PandaGene::Brown.ordinal());

        let mismatched = CachedEntityWithType::panda_variant_for_genes(PandaGene::Weak, PandaGene::Normal);
        assert_eq!(mismatched, PandaGene::Normal.ordinal());
    }

    #[test]
    fn panda_gene_from_id_matches_java_ordinals_and_falls_back_to_normal() {
        assert_eq!(PandaGene::from_id(0), PandaGene::Normal);
        assert_eq!(PandaGene::from_id(4), PandaGene::Brown);
        assert_eq!(PandaGene::from_id(6), PandaGene::Aggressive);
        // Out-of-range falls back to Normal, matching Java's Gene.fromId().
        assert_eq!(PandaGene::from_id(-1), PandaGene::Normal);
        assert_eq!(PandaGene::from_id(99), PandaGene::Normal);
    }

    #[test]
    fn panda_main_and_hidden_gene_accessors_round_trip_and_update_variant() {
        let entity = firework(Vec3f::zero(), Vec3f::zero()); // any CachedEntityWithType works
        crate::entity::Entity::set_main_gene(&entity, PandaGene::Brown.ordinal());
        crate::entity::Entity::set_hidden_gene(&entity, PandaGene::Brown.ordinal());
        assert_eq!(entity.main_gene.load(std::sync::atomic::Ordering::Relaxed), PandaGene::Brown.ordinal());
        assert_eq!(entity.hidden_gene.load(std::sync::atomic::Ordering::Relaxed), PandaGene::Brown.ordinal());
    }

    #[test]
    fn firework_physics_step_accelerates_and_derives_rotation_when_not_shot_at_angle() {
        // Ported from: FireworkEntity.tick() -
        //   setMotion(motion.mul(1.15f, 1.0f, 1.15f).add(0.0f, 0.04f, 0.0f));
        //   yaw = atan2(motion.x, motion.z), pitch = atan2(motion.y, horizontalDistance)
        let motion = Vec3f::new(1.0, 0.5, 2.0);
        let (new_motion, yaw, pitch) = CachedEntityWithType::firework_physics_step(motion, false);

        assert!((new_motion.x - 1.15).abs() < 1e-6);
        assert!((new_motion.y - 0.54).abs() < 1e-6);
        assert!((new_motion.z - 2.30).abs() < 1e-6);

        let expected_horizontal = (new_motion.x * new_motion.x + new_motion.z * new_motion.z).sqrt();
        let expected_yaw = new_motion.x.atan2(new_motion.z).to_degrees();
        let expected_pitch = new_motion.y.atan2(expected_horizontal).to_degrees();
        assert!((yaw - expected_yaw).abs() < 1e-6);
        assert!((pitch - expected_pitch).abs() < 1e-6);
    }

    #[test]
    fn firework_physics_step_does_not_accelerate_when_shot_at_angle() {
        let motion = Vec3f::new(1.0, 0.5, 2.0);
        let (new_motion, yaw, pitch) = CachedEntityWithType::firework_physics_step(motion, true);

        // Motion is untouched...
        assert_eq!(new_motion.x, motion.x);
        assert_eq!(new_motion.y, motion.y);
        assert_eq!(new_motion.z, motion.z);

        // ...but rotation is still derived from it every tick.
        let expected_horizontal = (motion.x * motion.x + motion.z * motion.z).sqrt();
        assert!((yaw - motion.x.atan2(motion.z).to_degrees()).abs() < 1e-6);
        assert!((pitch - motion.y.atan2(expected_horizontal).to_degrees()).abs() < 1e-6);
    }

    #[test]
    fn multi_tick_simulation_matches_independently_computed_trajectory() {
        // Simulates a trident thrown horizontally (no initial vertical speed) with gravity
        // and air drag, and cross-checks the position after 5 ticks against a trajectory
        // computed independently (not by calling the code under test) via the same
        // per-tick formula from ProjectileEntity.tick()/AbstractArrowEntity, applied by
        // hand in this test.
        let drag = 0.99_f32; // in air
        let gravity = 0.05_f32; // HAS_GRAVITY true

        let mut position = Vec3f::new(0.0, 100.0, 0.0);
        let mut motion = Vec3f::new(0.0, 0.0, 2.0);

        // Independently-computed expectation.
        let mut expected_position = position;
        let mut expected_motion = motion;
        for _ in 0..5 {
            expected_position = Vec3f::new(
                expected_position.x + expected_motion.x,
                expected_position.y + expected_motion.y,
                expected_position.z + expected_motion.z,
            );
            expected_motion = Vec3f::new(
                expected_motion.x * drag,
                expected_motion.y * drag - gravity,
                expected_motion.z * drag,
            );
        }

        for _ in 0..5 {
            let (new_position, new_motion) =
                CachedEntityWithType::projectile_physics_step(position, motion, drag, gravity);
            position = new_position;
            motion = new_motion;
        }

        assert!((position.x - expected_position.x).abs() < 1e-4);
        assert!((position.y - expected_position.y).abs() < 1e-4);
        assert!((position.z - expected_position.z).abs() < 1e-4);

        // Sanity: after 5 ticks under gravity, the trident should have dropped below its
        // spawn height and still be moving forward (not stuck / not reversed).
        assert!(position.y < 100.0);
        assert!(position.z > 0.0);
    }

    #[test]
    fn mark_as_projectile_enables_java_entity_type_dispatch() {
        let entity = CachedEntityWithType::new(
            1,
            2,
            uuid::Uuid::nil(),
            "minecraft:arrow",
            Vec3f::zero(),
            Vec3f::zero(),
            0.0,
            0.0,
            0.0,
        );
        // Not marked yet: dispatch stays None, matching every other non-projectile entity.
        assert_eq!(entity.java_entity_type(), None);
        assert!(!entity.is_projectile());

        entity.mark_as_projectile(JavaEntityType::Trident);
        assert_eq!(entity.java_entity_type(), Some(JavaEntityType::Trident));
        assert!(entity.is_projectile());
    }

    #[test]
    fn mark_as_fishing_hook_records_owner_and_gates_retrieval() {
        let entity = CachedEntityWithType::new(
            1,
            2,
            uuid::Uuid::nil(),
            "minecraft:fishing_hook",
            Vec3f::zero(),
            Vec3f::zero(),
            0.0,
            0.0,
            0.0,
        );

        // A hook not cast by the local session player (owner never set): marking retrieval
        // must be a no-op, matching Java's `castByPlayer` gate.
        entity.mark_retrieved_by_client();
        assert!(!entity
            .fishing_retrieved_by_client
            .load(std::sync::atomic::Ordering::Acquire));

        entity.mark_as_fishing_hook(42);
        entity.mark_retrieved_by_client();
        assert!(entity
            .fishing_retrieved_by_client
            .load(std::sync::atomic::Ordering::Acquire));
    }

    #[test]
    fn set_projectile_in_ground_toggles_state() {
        let entity = arrow(Vec3f::zero(), Vec3f::zero());
        assert!(!entity.in_ground.load(std::sync::atomic::Ordering::Relaxed));

        Entity::set_projectile_in_ground(&entity, true);
        assert!(entity.in_ground.load(std::sync::atomic::Ordering::Relaxed));

        Entity::set_projectile_in_ground(&entity, false);
        assert!(!entity.in_ground.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn non_projectile_entity_is_not_affected_by_projectile_state() {
        // A regular (non-arrow) entity built via the same struct must never be treated as
        // a projectile, even though it shares in_ground/java_type storage.
        let entity = CachedEntityWithType::new(
            1,
            2,
            uuid::Uuid::nil(),
            "minecraft:zombie",
            Vec3f::zero(),
            Vec3f::zero(),
            0.0,
            0.0,
            0.0,
        );
        assert!(!entity.is_projectile());
        assert_eq!(entity.java_entity_type(), None);
    }
}
