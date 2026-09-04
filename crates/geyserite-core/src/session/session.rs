//! Geyser session - represents a connected Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! This is one of the largest files in Geyser (~3000 lines). The Rust version
//! uses composition and splits functionality across multiple modules.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::Connection;
use parking_lot::RwLock;
use std::sync::Weak;
use tokio::task::AbortHandle;
use uuid::Uuid;

use geyserite_api::{EventBus, GeyserConnection};
use geyserite_protocol_java::packets::serverbound::HashedStack;

use super::cache::{
    AdvancementsCache, BlockBreakHandler, BlockEntityCache, BookEditCache, BossBarCache,
    BundleCache, ChunkCache, ComponentCache, DialogManager, EntityCache, EntityEffectCache,
    FormCache, ItemFrameCache, LodestoneCache, PistonCache, PreferencesCache, RegistryCache,
    Scoreboard, SkullCache, StructureBlockCache, TagCache, WaypointCache, WorldBorder, WorldCache,
};
use crate::entity::spectate::SpectateMode;
use crate::entity::{Entity, EntityFlag, SessionPlayerEntity};
use crate::entity::vehicle::{ClientVehicle, VehicleAttribute, VehicleController, VehicleEffect, VehicleKind};
use crate::inventory::{Inventory, InventoryHolder, PlayerInventory, RecipeCache};
use crate::network::{DownstreamSession, UpstreamSession};
use crate::translator::inventory::{InventoryTranslator, InventoryTranslatorRegistry};
use crate::translator::protocol::java::ServerLink;
use crate::util::statistics::StatisticCategory;

/// Tracks a pending teleport from the Java server that hasn't been confirmed by the Bedrock client.
///
/// Ported from: org/geysermc/geyser/session/cache/TeleportCache.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/TeleportCache.java
///
/// When the Java server sends a position/teleport packet, we immediately accept it (send
/// AcceptTeleportation to Java), but then track it here until the Bedrock client confirms
/// by sending a movement packet from the target position. All client movement is BLOCKED
/// until the teleport is confirmed, matching Java Geyser's behavior.
#[derive(Debug, Clone)]
pub struct TeleportCache {
    /// Original Java target position at feet level.
    pub position: (f32, f32, f32),
    /// Collision-adjusted Bedrock target position at eye level.
    pub adjusted_position: (f32, f32, f32),
    /// Original f64 position from the Java server (feet level) for exact echo back
    pub java_position: (f64, f64, f64),
    /// Velocity to restore after Bedrock processes a teleport.
    pub velocity: (f32, f32, f32),
    /// Target pitch
    pub pitch: f32,
    /// Target yaw
    pub yaw: f32,
    /// Java teleport ID
    pub teleport_confirm_id: i32,
    /// Whether velocity must be restored after the teleport.
    pub teleport_type: TeleportType,
    /// Number of movement packets received without confirmation
    pub unconfirmed_for: u32,
}

/// How a pending Java teleport should handle player velocity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeleportType {
    Normal,
    KeepVelocity,
}

/// Matches Java's `Double.parseDouble(Float.toString(value))` conversion.
fn decimal_f32_as_f64(value: f32) -> f64 {
    value
        .to_string()
        .parse()
        .expect("every f32 decimal representation must parse as f64")
}

fn can_send_cached_forms(closing_inventory: bool, upstream_initialized: bool) -> bool {
    !closing_inventory && upstream_initialized
}

/// Matches Java's `GeyserSession.sendForm()`: the config-stage prepare step (and the
/// `dialogManager.close()` beside it, applied separately) only runs for the non-dialog path -
/// `sendDialogForm()` calls `doSendForm()` directly, skipping both.
fn should_prepare_configuration_form(dialog_form: bool, is_configuration_phase: bool) -> bool {
    !dialog_form && is_configuration_phase
}

/// Matches Java's `GeyserSession.disconnect()`: `authData != null && clientData != null` -
/// firing `SessionDisconnectEvent` for a connection that never completed Bedrock auth (can
/// occur if the player disconnects before Bedrock auth finishes) would misrepresent a
/// connection that never had a real player identity.
fn should_fire_disconnect_event(has_auth_chain_data: bool, has_client_data: bool) -> bool {
    has_auth_chain_data && has_client_data
}

impl TeleportCache {
    const ERROR_X_AND_Z: f32 = 0.1;
    const ERROR_Y: f32 = 0.1;
    const RESEND_THRESHOLD: u32 = 20; // ~1 second at 20 packets/sec

    pub fn new(
        session: &GeyserSession,
        position: crate::entity::Vec3f,
        java_position: (f64, f64, f64),
        velocity: crate::entity::Vec3f,
        pitch: f32,
        yaw: f32,
        teleport_confirm_id: i32,
        teleport_type: TeleportType,
    ) -> Self {
        let adjusted =
            crate::level::physics::CollisionManager::adjust_position_for_bedrock(session, position);
        let player_offset = crate::entity::player::PLAYER_OFFSET;
        Self {
            position: (position.x, position.y, position.z),
            adjusted_position: (adjusted.x, adjusted.y + player_offset, adjusted.z),
            java_position,
            velocity: (velocity.x, velocity.y, velocity.z),
            pitch,
            yaw,
            teleport_confirm_id,
            teleport_type,
            unconfirmed_for: 0,
        }
    }

    /// Check if the given Bedrock client position is close enough to confirm the teleport
    pub fn can_confirm(&self, position: (f32, f32, f32)) -> bool {
        let dx = (self.adjusted_position.0 - position.0).abs();
        let dy = (self.adjusted_position.1 - position.1).abs();
        let dz = (self.adjusted_position.2 - position.2).abs();
        dx < Self::ERROR_X_AND_Z && dy < Self::ERROR_Y && dz < Self::ERROR_X_AND_Z
    }

    /// Increment the counter and return true if we should resend the teleport
    pub fn increment_and_should_resend(&mut self) -> bool {
        self.unconfirmed_for += 1;
        if self.unconfirmed_for >= Self::RESEND_THRESHOLD {
            self.unconfirmed_for = 0;
            true
        } else {
            false
        }
    }
}

/// Counter for generating unique Geyser session IDs
static GEYSER_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Reference to an entity - either the session player or a cached entity
///
/// This enum is returned by `GeyserSession::get_entity_by_java_id()` to handle
/// the session player specially. The session player is not stored in the entity
/// cache, so we need to check for it separately.
///
/// Ported from: EntityCache.getEntityByJavaId() special handling
/// Reference: upstream/GeyserMC/Geyser/.../EntityCache.java lines 131-136
pub enum EntityRef<'a> {
    /// Reference to the session player entity (the local player)
    SessionPlayer(&'a SessionPlayerEntity),
    /// Reference to a cached entity (other players, mobs, etc.)
    Cached(std::sync::Arc<dyn crate::entity::Entity>),
}

impl<'a> EntityRef<'a> {
    /// Get the entity's Geyser runtime ID
    pub fn geyser_id(&self) -> u64 {
        match self {
            EntityRef::SessionPlayer(p) => p.geyser_id(),
            EntityRef::Cached(e) => e.geyser_id(),
        }
    }

    /// Get the entity's Java entity ID
    pub fn entity_id(&self) -> i32 {
        match self {
            EntityRef::SessionPlayer(p) => p.entity_id(),
            EntityRef::Cached(e) => e.entity_id(),
        }
    }

    /// Get the entity's base data
    pub fn base(&self) -> &crate::entity::EntityBase {
        match self {
            EntityRef::SessionPlayer(p) => p.base(),
            EntityRef::Cached(e) => e.base(),
        }
    }

    /// Get the entity's position
    pub fn position(&self) -> crate::entity::Vec3f {
        match self {
            EntityRef::SessionPlayer(p) => p.position(),
            EntityRef::Cached(e) => e.position(),
        }
    }

    /// Get the entity's yaw rotation
    pub fn yaw(&self) -> f32 {
        match self {
            EntityRef::SessionPlayer(p) => p.base().yaw(),
            EntityRef::Cached(e) => e.yaw(),
        }
    }

    /// Get the entity's pitch rotation
    pub fn pitch(&self) -> f32 {
        match self {
            EntityRef::SessionPlayer(p) => p.base().pitch(),
            EntityRef::Cached(e) => e.pitch(),
        }
    }

    /// Get the entity's head yaw rotation
    pub fn head_yaw(&self) -> f32 {
        match self {
            EntityRef::SessionPlayer(p) => p.base().head_yaw(),
            EntityRef::Cached(e) => e.head_yaw(),
        }
    }

    /// Get the entity's motion/velocity
    pub fn motion(&self) -> crate::entity::Vec3f {
        match self {
            EntityRef::SessionPlayer(p) => p.base().motion(),
            EntityRef::Cached(e) => e.motion(),
        }
    }

    /// Set the entity's motion/velocity
    pub fn set_motion(&self, motion: crate::entity::Vec3f) {
        match self {
            EntityRef::SessionPlayer(p) => p.base().set_motion(motion),
            EntityRef::Cached(e) => e.set_motion(motion),
        }
    }

    /// Check if this is the session player
    pub fn is_session_player(&self) -> bool {
        matches!(self, EntityRef::SessionPlayer(_))
    }

    /// Get as session player if this is the session player
    pub fn as_session_player(&self) -> Option<&'a SessionPlayerEntity> {
        match self {
            EntityRef::SessionPlayer(p) => Some(p),
            EntityRef::Cached(_) => None,
        }
    }

    /// Get as cached entity Arc if this is a cached entity
    pub fn as_cached(&self) -> Option<&std::sync::Arc<dyn crate::entity::Entity>> {
        match self {
            EntityRef::SessionPlayer(_) => None,
            EntityRef::Cached(e) => Some(e),
        }
    }

    /// Get the Java entity type (if known)
    pub fn java_entity_type(&self) -> Option<crate::entity::JavaEntityType> {
        match self {
            // Session player is always a player
            EntityRef::SessionPlayer(_) => Some(crate::entity::JavaEntityType::Player),
            EntityRef::Cached(e) => e.java_entity_type(),
        }
    }

    /// Get the Bedrock entity type identifier
    pub fn bedrock_entity_type(&self) -> &str {
        match self {
            EntityRef::SessionPlayer(_) => "minecraft:player",
            EntityRef::Cached(e) => e.bedrock_entity_type(),
        }
    }

    /// Resolves the definition represented by this session or cached entity.
    pub fn definition(&self) -> Option<std::sync::Arc<dyn geyserite_api::GeyserEntityDefinition>> {
        match self {
            EntityRef::SessionPlayer(player) => player.selected_bedrock_definition(),
            EntityRef::Cached(entity) => entity.selected_bedrock_definition(),
        }
    }

    /// Check if on ground
    pub fn is_on_ground(&self) -> bool {
        match self {
            EntityRef::SessionPlayer(p) => p.base().is_on_ground(),
            EntityRef::Cached(e) => e.is_on_ground(),
        }
    }

    /// Check if this is a living entity
    pub fn is_living_entity(&self) -> bool {
        match self {
            EntityRef::SessionPlayer(_) => true, // Player is always a living entity
            EntityRef::Cached(e) => e.is_living_entity(),
        }
    }

    /// Set equipment slot on the entity
    pub fn set_equipment_slot(
        &self,
        slot: crate::entity::EquipmentSlot,
        item: crate::inventory::GeyserItemStack,
    ) -> bool {
        match self {
            EntityRef::SessionPlayer(_) => {
                // Session player equipment is handled through inventory system
                tracing::trace!(
                    "set_equipment_slot called on session player - use inventory instead"
                );
                false
            }
            EntityRef::Cached(e) => e.set_equipment_slot(slot, item),
        }
    }

    /// Update armor equipment (send to Bedrock client)
    pub fn update_armor(&self, session: &GeyserSession) {
        match self {
            EntityRef::SessionPlayer(_) => {
                // Session player armor is handled through inventory system
            }
            EntityRef::Cached(e) => e.update_armor(session),
        }
    }

    /// Update main hand equipment (send to Bedrock client)
    pub fn update_main_hand(&self, session: &GeyserSession) {
        match self {
            EntityRef::SessionPlayer(_) => {
                // Session player equipment is handled through inventory system
            }
            EntityRef::Cached(e) => e.update_main_hand(session),
        }
    }

    /// Move the entity relative to its current position (with lerp for living entities)
    pub fn move_relative(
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
        match self {
            EntityRef::SessionPlayer(_) => {
                // Session player movement is handled differently
            }
            EntityRef::Cached(e) => e.move_relative(
                delta_x, delta_y, delta_z, yaw, pitch, head_yaw, on_ground, session,
            ),
        }
    }

    /// Move the entity to an absolute position (with lerp for living entities)
    pub fn move_absolute(
        &self,
        position: crate::entity::Vec3f,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
        on_ground: bool,
        teleported: bool,
        session: &GeyserSession,
    ) {
        match self {
            EntityRef::SessionPlayer(_) => {
                // Session player movement is handled differently
            }
            EntityRef::Cached(e) => e.move_absolute(
                position, yaw, pitch, head_yaw, on_ground, teleported, session,
            ),
        }
    }

    /// Update off hand equipment (send to Bedrock client)
    pub fn update_off_hand(&self, session: &GeyserSession) {
        match self {
            EntityRef::SessionPlayer(_) => {
                // Session player equipment is handled through inventory system
            }
            EntityRef::Cached(e) => e.update_off_hand(session),
        }
    }

    /// Set max health on the entity
    pub fn set_max_health(&self, max_health: f32) {
        match self {
            EntityRef::SessionPlayer(p) => p.set_max_health(max_health),
            EntityRef::Cached(e) => e.set_max_health(max_health),
        }
    }

    /// Get current health
    pub fn health(&self) -> f32 {
        match self {
            EntityRef::SessionPlayer(p) => p.health(),
            EntityRef::Cached(e) => e.health(),
        }
    }

    /// Teleport entity to a new position
    pub fn teleport(
        &self,
        session: &GeyserSession,
        position: vek::Vec3<f32>,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) {
        match self {
            EntityRef::SessionPlayer(p) => {
                // Update session player position and rotation
                p.base().set_position(crate::entity::Vec3f::new(
                    position.x, position.y, position.z,
                ));
                p.base().set_rotation(yaw, pitch, yaw);
                p.base().set_on_ground(on_ground);
                // Send move packet for session player is handled elsewhere
            }
            EntityRef::Cached(e) => e.teleport(session, position, yaw, pitch, on_ground),
        }
    }

    /// Update rotation (for rotation-only updates)
    pub fn update_rotation(&self, yaw: f32, pitch: f32, on_ground: bool) {
        match self {
            EntityRef::SessionPlayer(p) => {
                p.base().set_rotation(yaw, pitch, yaw);
                p.base().set_on_ground(on_ground);
            }
            EntityRef::Cached(e) => e.update_rotation(yaw, pitch, on_ground),
        }
    }

    /// Update position and rotation
    pub fn update_position_and_rotation(
        &self,
        dx: f64,
        dy: f64,
        dz: f64,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) -> crate::entity::Vec3f {
        match self {
            EntityRef::SessionPlayer(p) => {
                let base = p.base();
                let current = base.position();
                let new_pos = crate::entity::Vec3f::new(
                    current.x + dx as f32,
                    current.y + dy as f32,
                    current.z + dz as f32,
                );
                base.set_position(new_pos);
                base.set_rotation(yaw, pitch, yaw);
                base.set_on_ground(on_ground);
                new_pos
            }
            EntityRef::Cached(e) => {
                e.update_position_and_rotation(dx, dy, dz, yaw, pitch, on_ground)
            }
        }
    }

    /// Update position with deltas (for relative movement packets)
    pub fn update_position(
        &self,
        dx: f64,
        dy: f64,
        dz: f64,
        on_ground: bool,
    ) -> crate::entity::Vec3f {
        match self {
            EntityRef::SessionPlayer(p) => {
                let base = p.base();
                let current = base.position();
                let new_pos = crate::entity::Vec3f::new(
                    current.x + dx as f32,
                    current.y + dy as f32,
                    current.z + dz as f32,
                );
                base.set_position(new_pos);
                base.set_on_ground(on_ground);
                new_pos
            }
            EntityRef::Cached(e) => e.update_position(dx, dy, dz, on_ground),
        }
    }
}

/// Reference to an inventory (either player or container)
///
/// This enum is used to return references from get_inventory() since we need
/// to differentiate between the player inventory and open container inventory.
pub enum InventoryHolderRef<'a> {
    /// Reference to the player inventory (write guard for mutation)
    Player(parking_lot::RwLockWriteGuard<'a, PlayerInventory>),
    /// Reference to the open container inventory
    Container(parking_lot::RwLockReadGuard<'a, Option<InventoryHolder>>),
}

impl<'a> InventoryHolderRef<'a> {
    /// Get the size of the inventory
    pub fn size(&self) -> usize {
        match self {
            InventoryHolderRef::Player(inv) => inv.size(),
            InventoryHolderRef::Container(guard) => guard.as_ref().map(|h| h.size()).unwrap_or(0),
        }
    }

    /// Set an item in the inventory
    pub fn set_item(
        &mut self,
        session: &GeyserSession,
        slot: usize,
        item: crate::inventory::GeyserItemStack,
    ) {
        match self {
            InventoryHolderRef::Player(inv) => {
                session.handle_player_inventory_item_update(slot, inv.held_item_slot(), &item);
                inv.set_item(slot, item);
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.set_item(slot, item);
                }
            }
        }
    }

    /// Update a single slot (sends packet to client)
    pub fn update_slot(&self, session: &GeyserSession, slot: usize) {
        match self {
            InventoryHolderRef::Player(inv) => {
                // Send player inventory slot update using the translator's logic
                use crate::translator::item::ItemTranslator;
                use bedrock_protocol_rs::packet::InventorySlotPacket;

                let item = inv.get_item(slot);
                let bedrock_item = ItemTranslator::translate_to_bedrock(session, &item);
                let bedrock_item_data = bedrock_item.to_item_data();

                if !item.is_empty() {
                    tracing::debug!(
                        "[SLOT UPDATE] java_slot={} java_id={} amount={} -> bedrock_rid={} count={} net_id={} is_air={}",
                        slot, item.java_id(), item.amount(),
                        bedrock_item_data.runtime_id, bedrock_item_data.count,
                        bedrock_item_data.net_id, bedrock_item_data.is_air()
                    );
                }

                // Determine container ID and bedrock slot based on Java slot
                let (container_id, bedrock_slot) = match slot {
                    // Armor slots (Java 5-8 -> Bedrock container 120, slots 0-3)
                    5..=8 => (120u32, (slot - 5) as u32),
                    // Main inventory + hotbar (Java 9-44 -> Bedrock container 0, slots 0-35)
                    9..=44 => (0u32, (slot - 9) as u32),
                    // Offhand (Java 45 -> Bedrock container 119, slot 0)
                    45 => (119u32, 0u32),
                    // Crafting output/input (Java 0-4 -> container 0, mapped to slot directly)
                    _ => (0u32, slot as u32),
                };

                let packet =
                    InventorySlotPacket::new(container_id, bedrock_slot, bedrock_item_data);
                session.send_packet(&packet);
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.update_slot(session, slot);
                }
            }
        }
    }

    /// Update the entire inventory
    pub fn update_inventory(&self, session: &GeyserSession) {
        match self {
            InventoryHolderRef::Player(inv) => {
                // Send full player inventory update using the translator's logic
                // Ported from: PlayerInventoryTranslator.updateInventory() + updateCraftingGrid()
                use crate::translator::item::ItemTranslator;
                use bedrock_protocol_rs::packet::{
                    InventoryContentPacket, InventorySlotPacket, ItemData as BedrockItemData,
                };

                // First: send crafting grid slots as InventorySlotPackets (container=124/UI, slots 28-31)
                // Java slots 1-4 map to Bedrock UI container slots 28-31
                for i in 0..4u32 {
                    let java_slot = (i + 1) as usize; // Java crafting grid: slots 1-4
                    let item = inv.get_item(java_slot);
                    let bedrock_item = ItemTranslator::translate_to_bedrock(session, &item);
                    let slot_packet = InventorySlotPacket {
                        container_id: 124, // ContainerId::UI
                        slot: i + 28,      // Bedrock crafting grid offset
                        item: bedrock_item.to_item_data(),
                        container_name_data: None,
                        dynamic_container_size: 0,
                        storage_item: None,
                    };
                    session.send_packet(&slot_packet);
                }

                // Send the main inventory (hotbar + main inventory)
                // Player inventory layout in Java: slots 0=output, 1-4=crafting, 5-8=armor, 9-44=main+hotbar, 45=offhand
                let mut main_contents: Vec<BedrockItemData> = Vec::with_capacity(36);
                for i in 9..45 {
                    let item = inv.get_item(i);
                    let bedrock_item = ItemTranslator::translate_to_bedrock(session, &item);
                    main_contents.push(bedrock_item.to_item_data());
                }

                let main_packet = InventoryContentPacket::with_contents(0, main_contents);
                session.send_packet(&main_packet);

                // Send armor (container 120, slots 5-8)
                let mut armor_contents: Vec<BedrockItemData> = Vec::with_capacity(4);
                for i in 5..9 {
                    let item = inv.get_item(i);
                    let bedrock_item = ItemTranslator::translate_to_bedrock(session, &item);
                    armor_contents.push(bedrock_item.to_item_data());
                }

                let armor_packet = InventoryContentPacket::with_contents(120, armor_contents);
                session.send_packet(&armor_packet);

                // Send offhand (container 119)
                let offhand_item = inv.get_item(45);
                let offhand_bedrock = ItemTranslator::translate_to_bedrock(session, &offhand_item);
                let offhand_packet = InventoryContentPacket::with_contents(
                    119,
                    vec![offhand_bedrock.to_item_data()],
                );
                session.send_packet(&offhand_packet);

                tracing::trace!("Sent full player inventory update");
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.update_inventory(session);
                }
            }
        }
    }

    /// Set the state ID
    pub fn set_state_id(&self, state_id: i32) {
        match self {
            InventoryHolderRef::Player(_inv) => {
                // Player inventory doesn't use state ID in the same way
                tracing::debug!("set_state_id on player inventory: {}", state_id);
            }
            InventoryHolderRef::Container(guard) => {
                if let Some(holder) = guard.as_ref() {
                    holder.set_state_id(state_id);
                }
            }
        }
    }

    /// Get the item currently in a slot (empty if out of bounds).
    pub fn get_item(&self, slot: usize) -> crate::inventory::GeyserItemStack {
        match self {
            InventoryHolderRef::Player(inv) => inv.get_item(slot).clone(),
            InventoryHolderRef::Container(guard) => guard
                .as_ref()
                .map(|holder| holder.get_item(slot))
                .unwrap_or(crate::inventory::GeyserItemStack::EMPTY),
        }
    }

    /// The crafting grid size for this inventory (-1 if it has no crafting grid).
    ///
    /// Ported from: `InventoryTranslator.getGridSize()` (via `holder.translator().grid_size()`
    /// for containers; the player inventory always has a 2x2 grid, matching
    /// `PlayerInventoryTranslator.getGridSize() = 4`).
    pub fn grid_size(&self) -> i32 {
        match self {
            InventoryHolderRef::Player(_) => {
                crate::translator::inventory::player::PlayerInventoryTranslator::grid_size() as i32
            }
            InventoryHolderRef::Container(guard) => guard
                .as_ref()
                .map(|holder| holder.translator().grid_size())
                .unwrap_or(-1),
        }
    }

    /// Whether this inventory is a smithing table (1.20+ template smithing).
    ///
    /// Ported from Java's `holder.translator() instanceof SmithingInventoryTranslator` check in
    /// `JavaContainerSetSlotTranslator.translate` - see
    /// `InventoryTranslator::is_smithing`'s doc comment for why this is a marker method rather
    /// than a downcast.
    pub fn is_smithing(&self) -> bool {
        match self {
            InventoryHolderRef::Player(_) => false,
            InventoryHolderRef::Container(guard) => guard
                .as_ref()
                .map(|holder| holder.translator().is_smithing())
                .unwrap_or(false),
        }
    }

    /// Convert a Java slot index to the raw Bedrock slot number this inventory's translator
    /// uses (see `InventoryTranslator::java_slot_to_bedrock`).
    ///
    /// The player inventory is never a smithing table, so this is only meaningfully called on
    /// the `Container` variant in practice (see `is_smithing`'s callers); the `Player` arm just
    /// passes the slot through unchanged rather than requiring callers to match on the enum.
    pub fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        match self {
            InventoryHolderRef::Player(_) => java_slot,
            InventoryHolderRef::Container(guard) => guard
                .as_ref()
                .map(|holder| holder.translator().java_slot_to_bedrock(java_slot))
                .unwrap_or(java_slot),
        }
    }
}

/// Button for a simple form
///
/// Based on Bedrock form button format with optional image.
#[derive(Debug, Clone)]
pub struct FormButton {
    /// Button text (can include Minecraft formatting codes)
    pub text: String,
    /// Optional button image
    pub image: Option<FormButtonImage>,
}

impl FormButton {
    /// Create a new button with just text
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            image: None,
        }
    }

    /// Create a new button with a resource path image
    pub fn with_path_image(text: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            image: Some(FormButtonImage {
                image_type: "path".to_string(),
                data: path.into(),
            }),
        }
    }

    /// Create a new button with a URL image
    pub fn with_url_image(text: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            image: Some(FormButtonImage {
                image_type: "url".to_string(),
                data: url.into(),
            }),
        }
    }
}

/// Image for a form button
#[derive(Debug, Clone)]
pub struct FormButtonImage {
    /// Image type: "path" or "url"
    pub image_type: String,
    /// Path or URL to the image
    pub data: String,
}

/// Element for a custom form
#[derive(Debug, Clone)]
pub enum CustomFormElement {
    /// A label (read-only text)
    Label { text: String },
    /// A toggle (boolean checkbox)
    Toggle { text: String, default: bool },
    /// A text input field
    Input {
        text: String,
        placeholder: String,
        default: String,
    },
    /// A slider (numeric range)
    Slider {
        text: String,
        min: f32,
        max: f32,
        step: f32,
        default: f32,
    },
    /// A dropdown (select one from options)
    Dropdown {
        text: String,
        options: Vec<String>,
        default: usize,
    },
}

impl CustomFormElement {
    /// Create a label element
    pub fn label(text: impl Into<String>) -> Self {
        Self::Label { text: text.into() }
    }

    /// Create a toggle element
    pub fn toggle(text: impl Into<String>, default: bool) -> Self {
        Self::Toggle {
            text: text.into(),
            default,
        }
    }

    /// Create a text input element
    pub fn input(
        text: impl Into<String>,
        placeholder: impl Into<String>,
        default: impl Into<String>,
    ) -> Self {
        Self::Input {
            text: text.into(),
            placeholder: placeholder.into(),
            default: default.into(),
        }
    }

    /// Create a slider element
    pub fn slider(text: impl Into<String>, min: f32, max: f32, step: f32, default: f32) -> Self {
        Self::Slider {
            text: text.into(),
            min,
            max,
            step,
            default,
        }
    }

    /// Create a dropdown element
    pub fn dropdown(text: impl Into<String>, options: Vec<String>, default: usize) -> Self {
        Self::Dropdown {
            text: text.into(),
            options,
            default,
        }
    }
}

/// Escape a string for use in JSON
fn escape_json(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            c if c.is_control() => {
                result.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => result.push(c),
        }
    }
    result
}

/// Fallback default clock for a dimension that doesn't declare its own `default_clock`.
///
/// Ported from: `JavaDimension.COMMON_CLOCKS` (GeyserMC/Geyser@44550dadc's range). Only the
/// overworld and the end have a sensible implicit clock this way - a dimension with no explicit
/// `default_clock` and no match here (including the nether) simply has no clock, matching Java.
///
/// Java's current version also resolves this for custom (non-`minecraft`-namespace) dimensions
/// via their `skybox` field's resemblance (e.g. a custom end-like dimension falls back to the
/// end's clock). This port's live dimension-registry parser (`registry_data.rs`'s
/// `DimensionType`) doesn't carry a skybox/resemblance field to key that resolution on - a
/// separate, deeper gap (see `crate::level::java_dimension` for the newer, currently-unwired
/// Java dimension model that does have it) - so only the unambiguous vanilla-identifier case is
/// handled here for now.
fn common_clock_fallback(dimension_id: &str) -> Option<String> {
    match dimension_id {
        "minecraft:overworld" | "minecraft:the_end" => Some(dimension_id.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod common_clock_fallback_tests {
    use super::common_clock_fallback;

    #[test]
    fn test_overworld_falls_back_to_itself() {
        assert_eq!(
            common_clock_fallback("minecraft:overworld"),
            Some("minecraft:overworld".to_string())
        );
    }

    #[test]
    fn test_the_end_falls_back_to_itself() {
        assert_eq!(
            common_clock_fallback("minecraft:the_end"),
            Some("minecraft:the_end".to_string())
        );
    }

    #[test]
    fn test_the_nether_has_no_fallback() {
        // Matches Java: COMMON_CLOCKS only contains overworld and the_end.
        assert_eq!(common_clock_fallback("minecraft:the_nether"), None);
    }

    #[test]
    fn test_custom_dimension_has_no_fallback() {
        assert_eq!(common_clock_fallback("custom:mydim"), None);
    }
}

/// Represents a connected Bedrock client
///
/// This is the main bridge between the Bedrock client and Java server.
/// Each field that needs interior mutability uses fine-grained locking
/// to maximize concurrency.
///
/// Based on Java's GeyserSession which has:
/// - upstream: UpstreamSession (Bedrock client connection)
/// - downstream: DownstreamSession (Java server connection, to be added)
/// - Various caches for entities, chunks, inventory, etc.
pub struct GeyserSession {
    /// Unique ID for this Geyser session (not the player UUID)
    geyser_id: u64,
    /// Weak reference to self for use in scheduled tasks
    ///
    /// This is set after the Arc<GeyserSession> is created and allows
    /// scheduled tasks to obtain a strong reference when needed.
    self_ref: RwLock<Option<Weak<GeyserSession>>>,
    /// The player's UUID (assigned after Java login)
    uuid: RwLock<Option<Uuid>>,
    /// The player's Xbox UID
    xuid: RwLock<Option<String>>,
    /// The player's username
    username: RwLock<String>,
    /// Authentication chain data from login (identity, Xbox auth status)
    auth_chain_data: RwLock<Option<crate::auth::AuthChainData>>,
    /// Client data from login (device info, skin data)
    client_data: RwLock<Option<crate::auth::ClientData>>,

    /// The upstream connection to the Bedrock client
    /// Based on Java's `private final UpstreamSession upstream;`
    upstream: RwLock<UpstreamSession>,

    // Connection state
    /// Whether the session is closed
    closed: AtomicBool,
    /// Whether the player has spawned in the world
    spawned: AtomicBool,
    /// Whether the player is logged into the Java server
    logged_in: AtomicBool,
    /// Whether the session is currently logging in
    logging_in: AtomicBool,
    /// Whether resource-pack negotiation permits Bedrock vibrant visuals.
    allow_vibrant_visuals: AtomicBool,

    /// The downstream connection to the Java server
    /// Based on Java's `private DownstreamSession downstream;`
    /// Set to Some after connecting to the Java server
    downstream: RwLock<Option<DownstreamSession>>,

    /// Client render distance (chunk radius)
    client_render_distance: AtomicI32,
    /// Server render distance
    server_render_distance: AtomicI32,

    // Player abilities (from Java's ClientboundPlayerAbilitiesPacket)
    /// Whether the player can fly
    can_fly: AtomicBool,
    /// Whether the player is currently flying
    flying: AtomicBool,
    /// Whether in creative mode (instant break)
    instabuild: AtomicBool,
    /// Flying speed (default 0.05)
    fly_speed: RwLock<f32>,
    /// Walking speed (default 0.1)
    walk_speed: RwLock<f32>,
    /// Game mode (0=survival, 1=creative, 2=adventure, 3=spectator)
    game_mode: AtomicU32,
    /// OP permission level (0-4)
    op_permission_level: AtomicI32,
    /// Whether we've sent the StartGame packet to the Bedrock client
    /// Based on Java's `sentSpawnPacket`
    sent_spawn_packet: AtomicBool,
    /// Reduced debug info mode (from Java server)
    reduced_debug_info: AtomicBool,

    // Ticking state (from Java's tick-related fields)
    /// Tick rate (default 20.0 ticks per second)
    tick_rate: RwLock<f32>,
    /// Whether the world tick is frozen
    ticking_frozen: AtomicBool,
    /// Step ticks - number of ticks to proceed when frozen
    step_ticks: AtomicI32,

    // Animation timing (from Java's BedrockAnimateTranslator requirements)
    /// Current server tick count
    ticks: AtomicU64,
    /// The number of ticks that have elapsed since the start of this session according to the
    /// Bedrock client itself (`PlayerAuthInputPacket.tick`), distinct from [`Self::ticks`] (this
    /// port's own server-side tick counter).
    ///
    /// Ported from: `GeyserSession.clientTicks`.
    client_ticks: AtomicU64,
    /// Tick when player last hit air (missed swing)
    last_air_hit_tick: AtomicU64,
    /// Arm animation ticks remaining (0 = no animation)
    arm_animation_ticks: AtomicU32,

    // Combat state (for cooldown display)
    /// Attack speed from player attributes (default 4.0)
    /// Based on Java's `private double attackSpeed`
    attack_speed: RwLock<f64>,
    /// Timestamp when the player last hit something (for cooldown tracking)
    /// Based on Java's `private long lastHitTime`
    last_hit_time: AtomicI64,
    /// Whether the attack cooldown indicator currently needs a `CLEAR`/`non` reset sent once
    /// the cooldown finishes, so `tick_cooldown` only clears it once instead of every tick.
    /// Based on Java's `private boolean needAttackCooldownClear`.
    need_attack_cooldown_clear: AtomicBool,
    /// Whether Geyser's integrated resource pack is active for this session, so the cooldown
    /// (and other integrated-pack-aware UI) renders via `send_json_ui_data` instead of title
    /// packets. Set once during resource pack negotiation.
    /// Based on Java's `@Setter @Accessors(fluent = true) private boolean integratedPackActive`.
    integrated_pack_active: AtomicBool,
    /// Last time a projectile finished charging in the held crossbow.
    ///
    /// Ported from Geyser's `lastChargedProjectilesTime` at `fac896ef3`.
    last_charged_projectiles_time: AtomicI64,
    /// Whether the player's own fishing bobber is currently in the world.
    /// Ported from Java `GeyserSession.hasFishingRodCast`; custom item predicates query it.
    has_fishing_rod_cast: AtomicBool,
    /// Java IDs of fishing hooks owned by the local player. A server can remove another
    /// player's hook while ours remains cast, so a bare boolean is insufficient for despawn.
    local_fishing_hook_ids: RwLock<HashSet<i32>>,

    // Block interaction state
    /// Sequence number for block break actions (ServerboundPlayerActionPacket)
    block_break_sequence: AtomicI32,

    // Inventory state
    /// Currently selected hotbar slot (0-8)
    /// Based on Java's PlayerInventory.heldItemSlot
    held_item_slot: AtomicI32,
    /// Currently open container's Bedrock window ID (-1 if none)
    open_container_id: AtomicI32,

    // Player entity
    /// The player entity for this session (Geyser ID 1)
    /// Based on Java's `private final SessionPlayerEntity playerEntity;`
    player_entity: SessionPlayerEntity,

    /// The entity currently being spectated via a server-sent `ClientboundSetCameraPacket`
    /// (`None` when not spectating). Based on Java's `GeyserSession.spectatedEntity`
    /// (`@Nullable Entity`).
    ///
    /// Ported from: GeyserMC/Geyser@15559c6ad ("Add support for spectating entities on
    /// Bedrock"). See `crate::entity::spectate::EntitySpectateHelper`.
    spectated_entity: RwLock<Option<Arc<dyn Entity>>>,

    /// Which Bedrock camera view (first-person / third-person back / third-person front) is
    /// currently applied while spectating `spectated_entity`. Meaningless when
    /// `spectated_entity` is `None`; reset to `FirstPerson` whenever spectating starts or stops.
    /// Based on Java's `GeyserSession.spectateMode` (`EntitySpectateHelper.SpectateMode`).
    spectate_mode: RwLock<SpectateMode>,

    /// Last chunk position (chunk coordinates, not block coordinates)
    /// Used for sending NetworkChunkPublisherUpdatePacket
    last_chunk_position: RwLock<Option<(i32, i32)>>,

    // Caches - each with its own lock for fine-grained concurrency
    /// Chunk cache
    chunk_cache: RwLock<ChunkCache>,
    /// Entity cache
    entity_cache: RwLock<EntityCache>,
    /// Entity effect cache (potion effects on the player)
    /// Based on Java's `private final EntityEffectCache effectCache = new EntityEffectCache();`
    effect_cache: RwLock<EntityEffectCache>,
    /// World cache (title times, difficulty, etc.)
    world_cache: WorldCache,
    /// Block break handler - tracks the position/state of the block currently being broken.
    ///
    /// Ported from Java's `private final BlockBreakHandler blockBreakHandler;`. Now wired to
    /// real Bedrock `PlayerAuthInputPacket` data: `network/handler.rs`'s
    /// `handle_player_auth_input` calls `handle_player_auth_input_packet` on every packet
    /// (matching `BedrockPlayerAuthInputTranslator.translate()`'s exact call site/ordering), so
    /// `current_block_pos()` reflects a real in-progress break whenever one exists - it is only
    /// `None` when the player genuinely isn't breaking a block, matching Java. See
    /// `crate::session::cache::block_break` for the full `handleBlockBreakActions` port.
    block_break_handler: BlockBreakHandler,
    /// World border cache
    world_border: WorldBorder,
    /// Tag cache (block/item tags from server)
    tag_cache: TagCache,
    /// Boss bar cache
    boss_bar_cache: RwLock<BossBarCache>,
    /// Scoreboard cache
    scoreboard: Scoreboard,
    /// Advancements cache
    advancements_cache: AdvancementsCache,
    /// Gamerule settings-menu request/response state. Ported from: `GameRuleHandler.state`.
    game_rule_state: RwLock<crate::level::game_rule::GameRuleRequestState>,
    /// Structure block cache
    structure_block_cache: RwLock<StructureBlockCache>,
    /// Book edit cache for rate-limiting book updates
    book_edit_cache: RwLock<BookEditCache>,
    /// Preferences cache for client settings
    preferences_cache: RwLock<PreferencesCache>,
    /// Registry cache for server-sent registries (dimensions, biomes, etc.)
    registry_cache: RwLock<RegistryCache>,
    /// Resolved default item data components cache (Java 26.2's `ResolvableComponent` system)
    component_cache: RwLock<ComponentCache>,
    /// Skull cache for custom player head entities
    skull_cache: RwLock<SkullCache>,
    /// Bundle cache for managing bundle item contents
    bundle_cache: RwLock<BundleCache>,
    /// Piston cache for managing piston animations and player collisions
    piston_cache: RwLock<PistonCache>,
    /// Item frame cache for tracking item frame entities by position
    item_frame_cache: RwLock<ItemFrameCache>,
    /// Lodestone cache for compass tracking
    lodestone_cache: RwLock<LodestoneCache>,
    /// Block entity cache for decorated pots, signs, etc.
    block_entity_cache: RwLock<BlockEntityCache>,
    /// Form cache for managing forms and their response handlers
    form_cache: FormCache,
    /// Recipe cache for storing Java→Bedrock recipe mappings
    /// Based on Java's recipe management across GeyserSession
    recipe_cache: RecipeCache,
    /// Known command names from the server (lowercase)
    /// Stored for command autocomplete, validation, etc.
    known_commands: RwLock<Vec<String>>,
    /// Restricted command names from the server (require permission)
    /// Based on Java's `private List<String> restrictedCommands;`
    restricted_commands: RwLock<Vec<String>>,

    // ==================== Inventory System ====================
    /// Player inventory (always present)
    /// Based on Java's `private final PlayerInventory playerInventory;`
    player_inventory: RwLock<PlayerInventory>,
    /// Currently open container inventory (None if only player inventory is open)
    /// Based on Java's `private Inventory openInventory;`
    open_inventory: RwLock<Option<InventoryHolder>>,
    /// Whether we're in the process of closing an inventory (waiting for client ack)
    /// Based on Java's `private boolean closingInventory;`
    closing_inventory: AtomicBool,
    /// The pending/current Bedrock inventory ID
    /// Based on Java's `private int pendingOrCurrentBedrockInventoryId = -1;`
    pending_bedrock_inventory_id: AtomicI32,
    /// Number of container open attempts for virtual inventories
    container_open_attempts: AtomicI32,
    /// Inventory translator registry (shared across all sessions)
    inventory_translator_registry: Arc<InventoryTranslatorRegistry>,

    /// Server links (URLs provided by the Java server)
    server_links: RwLock<Vec<ServerLink>>,

    /// Geyser IDs of firework rocket entities currently boosting the local player via elytra
    /// gliding.
    ///
    /// Ported from: `GeyserSession.attachedFireworkRockets` (a `CopyOnWriteArrayList<Long>` in
    /// Java). In practice this only ever holds 0 or 1 entries - see
    /// [`Self::set_firework_player_gliding`]'s doc comment.
    attached_firework_rockets: RwLock<Vec<u64>>,

    /// Player statistics
    statistics: RwLock<HashMap<(StatisticCategory, i32), i32>>,
    /// Whether the player is waiting for statistics (stats menu open)
    waiting_for_statistics: AtomicBool,
    /// Whether the player has accepted the code of conduct
    accepted_code_of_conduct: AtomicBool,

    /// Current ping (latency) in milliseconds to the Bedrock client
    /// Updated from NetworkStackLatencyPacket responses
    ping: AtomicI64,

    // ==================== Recipe System ====================
    /// Last recipe network ID (incremented for each recipe sent)
    last_recipe_net_id: AtomicI32,
    /// Next Bedrock item network ID. Java starts this counter at 2 and uses it for dynamic
    /// item-like UI entries such as enchanting options.
    item_net_id: AtomicI32,
    /// Whether using old smithing table (pre-1.20 style, no templates)
    old_smithing_table: AtomicBool,
    /// Generation counter used to "cancel" a previously-scheduled container-output recipe check.
    ///
    /// Ported from the effect of Java's `session.getContainerOutputFuture()` field, which
    /// `JavaContainerSetSlotTranslator.updateCraftingGrid`/`updateSmithingTableOutput` cancel
    /// (`future.cancel(false)`) before scheduling a new delayed check, so only the most recent
    /// slot update's check actually runs. `GeyserSession::schedule_in_event_loop` has no
    /// cancelable handle (`tokio::spawn`'s `JoinHandle` isn't tracked), so instead each new
    /// check increments this counter and captures the resulting value; when the check's delay
    /// elapses, it only runs its effect if the counter still matches - i.e. no newer check has
    /// superseded it. See [`GeyserSession::schedule_container_output_check`].
    container_output_generation: AtomicU64,

    // ==================== Experimental Features ====================
    /// Whether the server is using experimental minecart logic
    /// Based on Java's minecart_improvements feature flag
    using_experimental_minecart_logic: AtomicBool,

    // ==================== Cookie System ====================
    /// Cookie storage (key -> payload)
    /// Based on Java's `private final Map<String, byte[]> cookies = new HashMap<>();`
    cookies: RwLock<HashMap<String, Vec<u8>>>,

    // ==================== Dialog System ====================
    /// Dialog manager for server-side dialogs
    /// Based on Java's `private final DialogManager dialogManager = new DialogManager(this);`
    dialog_manager: RwLock<DialogManager>,

    // ==================== Latency Ping Cache ====================
    /// A cache of callbacks from ClientboundKeepAlivePackets or ClientboundPingPackets
    /// that have been sent to the Bedrock client, but haven't been returned to the server.
    /// Based on Java's `private final Queue<Runnable> latencyPingCache = new ConcurrentLinkedQueue<>();`
    /// (Changed from Queue<Long> to Queue<Runnable> in upstream commit 531221321)
    /// Only used if forward_player_ping config is enabled.
    latency_ping_cache: RwLock<std::collections::VecDeque<Box<dyn FnOnce() + Send + Sync>>>,

    // ==================== Queued Immediately Packets ====================
    /// Queued packets to be sent immediately at the end of each tick.
    /// Based on Java's `private final List<BedrockPacket> queuedImmediatelyPackets = new ArrayList<>();`
    /// Added in upstream commit 192c7551f for entity lerping.
    /// Packets are stored as serialized bytes ready to send.
    queued_immediately_packets: RwLock<Vec<bytes::Bytes>>,

    // ==================== Waypoint System ====================
    /// Waypoint cache for tracked waypoint markers
    /// Based on Java's `private final WaypointCache waypointCache = new WaypointCache(this);`
    waypoint_cache: RwLock<WaypointCache>,

    // ==================== Dimension/World State ====================
    /// Current Java dimension name (e.g., "minecraft:overworld")
    /// Based on Java's `private JavaDimension dimensionType;`
    dimension: RwLock<String>,
    /// Current world name (unique identifier for the world)
    /// Based on Java's `private String worldName;`
    world_name: RwLock<String>,
    /// Current Bedrock dimension ID (0=overworld, 1=nether, 2=end)
    bedrock_dimension: AtomicI32,

    // ==================== Item Mappings ====================
    /// Item mappings for translating between Java and Bedrock items, keyed by
    /// the negotiated Bedrock protocol.
    item_mappings: HashMap<i32, crate::translator::item::ItemMappings>,

    // ==================== Player State ====================
    /// Whether the player is sneaking
    /// Based on Java's `private boolean sneaking;`
    sneaking: AtomicBool,
    /// Whether the player is sprinting
    /// Based on Java's `private boolean sprinting;`
    sprinting: AtomicBool,
    /// Whether steering left (boat/horse)
    steering_left: AtomicBool,
    /// Whether steering right (boat/horse)
    steering_right: AtomicBool,
    /// Whether the player is in a client-predicted vehicle (boat, horse, etc.)
    ///
    /// Ported from: Java's GeyserSession.isInClientPredictedVehicle()
    /// When true, the client handles movement/steering locally and sends updates to server.
    in_client_predicted_vehicle: AtomicBool,
    /// The live equivalent of Java entities' `VehicleComponent` fields. Rust
    /// spawns generic cached entities, so the mounted component belongs to the
    /// session rather than a deleted per-species entity subclass.
    mounted_vehicle: RwLock<Option<VehicleController>>,
    /// Whether we should send sneak packet to dismount
    should_send_sneak: AtomicBool,
    /// Abort handle for the scheduled vehicle remount check
    ///
    /// When the player tries to dismount, we schedule a check after 1 second
    /// to see if the server acknowledged the dismount. If not, we re-mount.
    mount_vehicle_abort: RwLock<Option<AbortHandle>>,
    /// Currently mouseover entity (Geyser ID of entity being looked at)
    mouseover_entity: RwLock<Option<u64>>,
    /// Form ID counter for server settings forms
    form_id_counter: AtomicU32,
    /// Currently open form ID (if any)
    current_form_id: RwLock<Option<u32>>,
    /// Floodgate form ID bytes - stores (form_id, id_byte1, id_byte2)
    /// Used to send responses back to the Java server with the correct ID format
    floodgate_form_id: RwLock<Option<(u32, u8, u8)>>,

    // ==================== Block Interaction State ====================
    /// Position of the last block the player tried to place
    /// Based on Java's `private Vector3i lastBlockPlacePosition;`
    last_block_place_position: RwLock<Option<(i32, i32, i32)>>,
    /// Java item ID of the last block placed
    /// Based on Java's `private BlockItem lastBlockPlaced;`
    last_block_placed_item_id: RwLock<Option<i32>>,
    /// Whether the player is currently interacting with a block
    /// Based on Java's `private boolean interacting;`
    interacting: AtomicBool,
    /// Position of the last block the player interacted with
    /// Based on Java's `private Vector3i lastInteractionBlockPosition = Vector3i.ZERO;`
    last_interaction_block_position: RwLock<(i32, i32, i32)>,
    /// Face of the last interacted block, or -1 before the first interaction.
    last_interaction_block_face: AtomicI32,
    /// Position of the player when they last interacted
    /// Based on Java's `private Vector3f lastInteractionPlayerPosition = Vector3f.ZERO;`
    last_interaction_player_position: RwLock<(f32, f32, f32)>,
    /// Time of the last interaction (used to fix right-click spam bug)
    /// Based on Java's `private long lastInteractionTime;`
    last_interaction_time: AtomicU64,
    /// Whether the player intended to place a bucket
    /// Based on Java's `private boolean placedBucket;`
    placed_bucket: AtomicBool,
    /// Whether the player is dropping a book from a lectern
    /// Set when the player clicks on a lectern with a book in creative mode
    /// to take the book out. Cleared after the action is processed.
    /// Based on Java's `private boolean droppingLecternBook;`
    dropping_lectern_book: AtomicBool,
    /// Position of the last lower door block that was manually updated
    /// Used to prevent double updates when the upper door half triggers
    /// a manual update of the lower half (Bedrock client workaround).
    /// Based on Java's `private Vector3i lastLowerDoorPosition;`
    last_lower_door_position: RwLock<Option<(i32, i32, i32)>>,

    // ==================== Teleport Confirmation ====================
    /// Pending teleport from the Java server, waiting for Bedrock client confirmation.
    /// While this is Some, all client movement is blocked (not forwarded to Java).
    /// Ported from: Java's `private TeleportCache unconfirmedTeleport;`
    unconfirmed_teleport: RwLock<Option<TeleportCache>>,

    /// Whether the periodic tick sender background task is running.
    /// Ported from: Java Geyser sends ClientTickEnd on every BedrockPlayerAuthInput (~20/sec).
    /// Without periodic tick ends, the Java server's tick synchronization breaks and it
    /// rejects all subsequent movement packets with silent teleport-backs.
    tick_sender_running: AtomicBool,

    /// Counter for position reminder rate-limiting (matches Java Geyser's shouldSendPositionReminder).
    /// Incremented each tick; when it reaches 20, a position echo is sent and the counter resets.
    position_reminder_counter: AtomicU32,

    // ==================== Debug/Capture ====================
    /// Packet recorder for debugging (optional, feature-gated)
    #[cfg(feature = "packet-capture")]
    packet_recorder: RwLock<Option<Arc<geyserite_debug::PacketRecorder>>>,
}

impl GeyserSession {
    /// Create a new session for a connecting Bedrock client
    ///
    /// Based on GeyserSession constructor in Java:
    /// `this.upstream = new UpstreamSession(bedrockServerSession);`
    pub fn new(
        connection: Connection,
        protocol_version: i32,
        inventory_translator_registry: Arc<InventoryTranslatorRegistry>,
    ) -> Self {
        Self {
            geyser_id: GEYSER_ID_COUNTER.fetch_add(1, Ordering::Relaxed),
            self_ref: RwLock::new(None),
            uuid: RwLock::new(None),
            xuid: RwLock::new(None),
            username: RwLock::new(String::new()),
            auth_chain_data: RwLock::new(None),
            client_data: RwLock::new(None),
            upstream: RwLock::new(UpstreamSession::new(connection, protocol_version)),
            downstream: RwLock::new(None),
            closed: AtomicBool::new(false),
            spawned: AtomicBool::new(false),
            logged_in: AtomicBool::new(false),
            logging_in: AtomicBool::new(false),
            allow_vibrant_visuals: AtomicBool::new(true),
            // Default to 10 chunks - will be updated when Bedrock client sends RequestChunkRadius
            // IMPORTANT: Must not be 0 or Java server won't send chunks!
            client_render_distance: AtomicI32::new(10),
            server_render_distance: AtomicI32::new(0),
            can_fly: AtomicBool::new(false),
            flying: AtomicBool::new(false),
            instabuild: AtomicBool::new(false),
            fly_speed: RwLock::new(0.05),
            walk_speed: RwLock::new(0.1),
            game_mode: AtomicU32::new(0), // Survival
            op_permission_level: AtomicI32::new(0),
            sent_spawn_packet: AtomicBool::new(false),
            reduced_debug_info: AtomicBool::new(false),
            tick_rate: RwLock::new(20.0),
            ticking_frozen: AtomicBool::new(false),
            step_ticks: AtomicI32::new(0),
            ticks: AtomicU64::new(0),
            client_ticks: AtomicU64::new(0),
            last_air_hit_tick: AtomicU64::new(0),
            arm_animation_ticks: AtomicU32::new(1), // Start at 1 to allow initial swing
            attack_speed: RwLock::new(4.0),         // Default attack speed
            last_hit_time: AtomicI64::new(0),
            need_attack_cooldown_clear: AtomicBool::new(false),
            integrated_pack_active: AtomicBool::new(false),
            last_charged_projectiles_time: AtomicI64::new(0),
            has_fishing_rod_cast: AtomicBool::new(false),
            local_fishing_hook_ids: RwLock::new(HashSet::new()),
            block_break_sequence: AtomicI32::new(0),
            held_item_slot: AtomicI32::new(0),
            open_container_id: AtomicI32::new(-1),
            player_entity: SessionPlayerEntity::new_default(),
            spectated_entity: RwLock::new(None),
            spectate_mode: RwLock::new(SpectateMode::FirstPerson),
            last_chunk_position: RwLock::new(None),
            chunk_cache: RwLock::new(ChunkCache::new()),
            entity_cache: RwLock::new(EntityCache::new()),
            effect_cache: RwLock::new(EntityEffectCache::new()),
            world_cache: WorldCache::new(),
            block_break_handler: BlockBreakHandler::new(),
            world_border: WorldBorder::new(),
            tag_cache: TagCache::new(),
            boss_bar_cache: RwLock::new(BossBarCache::new()),
            scoreboard: Scoreboard::new(),
            advancements_cache: AdvancementsCache::new(),
            game_rule_state: RwLock::new(crate::level::game_rule::GameRuleRequestState::default()),
            structure_block_cache: RwLock::new(StructureBlockCache::new()),
            book_edit_cache: RwLock::new(BookEditCache::new()),
            preferences_cache: RwLock::new(PreferencesCache::new()),
            registry_cache: RwLock::new(RegistryCache::new()),
            component_cache: RwLock::new(ComponentCache::new()),
            skull_cache: RwLock::new(SkullCache::default()),
            bundle_cache: RwLock::new(BundleCache::new()),
            piston_cache: RwLock::new(PistonCache::new()),
            item_frame_cache: RwLock::new(ItemFrameCache::new()),
            lodestone_cache: RwLock::new(LodestoneCache::new()),
            block_entity_cache: RwLock::new(BlockEntityCache::new()),
            form_cache: FormCache::new(),
            recipe_cache: RecipeCache::new(),
            known_commands: RwLock::new(Vec::new()),
            restricted_commands: RwLock::new(Vec::new()),
            player_inventory: RwLock::new(PlayerInventory::new()),
            open_inventory: RwLock::new(None),
            closing_inventory: AtomicBool::new(false),
            pending_bedrock_inventory_id: AtomicI32::new(-1),
            container_open_attempts: AtomicI32::new(0),
            inventory_translator_registry,
            server_links: RwLock::new(Vec::new()),
            attached_firework_rockets: RwLock::new(Vec::new()),
            statistics: RwLock::new(HashMap::new()),
            waiting_for_statistics: AtomicBool::new(false),
            accepted_code_of_conduct: AtomicBool::new(false),
            ping: AtomicI64::new(0),
            // Java: `new AtomicInteger(InventoryUtils.LAST_RECIPE_NET_ID + 1)`. Net IDs 1-4 are
            // reserved for the fixed `CARTOGRAPHY_RECIPES` set (see
            // `translator/protocol/java/finish_configuration.rs`), so per-session dynamic
            // recipes start numbering from 5.
            last_recipe_net_id: AtomicI32::new(5),
            item_net_id: AtomicI32::new(2),
            old_smithing_table: AtomicBool::new(false),
            container_output_generation: AtomicU64::new(0),
            using_experimental_minecart_logic: AtomicBool::new(false),
            cookies: RwLock::new(HashMap::new()),
            dialog_manager: RwLock::new(DialogManager::new()),
            latency_ping_cache: RwLock::new(std::collections::VecDeque::new()),
            queued_immediately_packets: RwLock::new(Vec::new()),
            waypoint_cache: RwLock::new(WaypointCache::new()),
            dimension: RwLock::new("minecraft:overworld".to_string()),
            world_name: RwLock::new(String::new()),
            bedrock_dimension: AtomicI32::new(0),
            item_mappings: {
                let mut mappings: HashMap<_, _> = crate::network::protocol::SUPPORTED_PROTOCOLS
                    .iter()
                    .filter_map(|protocol| {
                        crate::registry::ItemRegistries::get_mappings(protocol.protocol)
                            .map(|mappings| (protocol.protocol, mappings))
                    })
                    .collect();
                if mappings.is_empty() {
                    tracing::warn!("Item mappings not yet populated, using empty mappings");
                    mappings.insert(
                        crate::registry::DEFAULT_BEDROCK_PROTOCOL,
                        crate::translator::item::ItemMappings::new(),
                    );
                }
                mappings
            },
            sneaking: AtomicBool::new(false),
            sprinting: AtomicBool::new(false),
            steering_left: AtomicBool::new(false),
            steering_right: AtomicBool::new(false),
            in_client_predicted_vehicle: AtomicBool::new(false),
            mounted_vehicle: RwLock::new(None),
            should_send_sneak: AtomicBool::new(false),
            mount_vehicle_abort: RwLock::new(None),
            mouseover_entity: RwLock::new(None),
            form_id_counter: AtomicU32::new(1), // Start at 1
            current_form_id: RwLock::new(None),
            floodgate_form_id: RwLock::new(None),
            // Block interaction state
            last_block_place_position: RwLock::new(None),
            last_block_placed_item_id: RwLock::new(None),
            interacting: AtomicBool::new(false),
            last_interaction_block_position: RwLock::new((0, 0, 0)),
            last_interaction_block_face: AtomicI32::new(-1),
            last_interaction_player_position: RwLock::new((0.0, 0.0, 0.0)),
            last_interaction_time: AtomicU64::new(0),
            placed_bucket: AtomicBool::new(false),
            dropping_lectern_book: AtomicBool::new(false),
            last_lower_door_position: RwLock::new(None),
            unconfirmed_teleport: RwLock::new(None),
            tick_sender_running: AtomicBool::new(false),
            position_reminder_counter: AtomicU32::new(0),
            #[cfg(feature = "packet-capture")]
            packet_recorder: RwLock::new(None),
        }
    }

    /// Get the Geyser session ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }

    /// Set the weak self reference
    ///
    /// This should be called after creating the Arc<GeyserSession> to enable
    /// scheduled tasks to obtain a strong reference when needed.
    pub fn set_self_ref(&self, arc: &Arc<GeyserSession>) {
        *self.self_ref.write() = Some(Arc::downgrade(arc));
    }

    /// Get a strong reference to self if available
    ///
    /// Returns None if the self reference hasn't been set or if the session
    /// has already been dropped (shouldn't happen in normal usage).
    pub fn get_arc(&self) -> Option<Arc<GeyserSession>> {
        self.self_ref
            .read()
            .as_ref()
            .and_then(|weak| weak.upgrade())
    }

    /// Get the protocol version
    pub fn protocol_version(&self) -> i32 {
        self.upstream.read().protocol_version()
    }

    /// Set the player UUID after Java login
    pub fn set_uuid(&self, uuid: Uuid) {
        *self.uuid.write() = Some(uuid);
    }

    /// Set the Xbox UID
    pub fn set_xuid(&self, xuid: String) {
        *self.xuid.write() = Some(xuid);
    }

    /// Set the username
    pub fn set_username(&self, username: String) {
        *self.username.write() = username;
    }

    /// Get the username
    pub fn username(&self) -> String {
        self.username.read().clone()
    }

    /// Set auth chain data from login
    pub fn set_auth_chain_data(&self, data: crate::auth::AuthChainData) {
        // Also update the shorthand fields
        if !data.identity.xuid.is_empty() {
            *self.xuid.write() = Some(data.identity.xuid.clone());
        }
        if !data.identity.display_name.is_empty() {
            *self.username.write() = data.identity.display_name.clone();
        }
        if !data.identity.uuid.is_nil() {
            *self.uuid.write() = Some(data.identity.uuid);
        }
        *self.auth_chain_data.write() = Some(data);
    }

    /// Get auth chain data
    pub fn auth_chain_data(&self) -> Option<crate::auth::AuthChainData> {
        self.auth_chain_data.read().clone()
    }

    /// Check if the player is Xbox authenticated
    pub fn is_xbox_authenticated(&self) -> bool {
        self.auth_chain_data
            .read()
            .as_ref()
            .map(|d| d.xbox_authed)
            .unwrap_or(false)
    }

    /// Set client data from login
    pub fn set_client_data(&self, data: crate::auth::ClientData) {
        *self.client_data.write() = Some(data);
    }

    /// Get client data
    pub fn client_data(&self) -> Option<crate::auth::ClientData> {
        self.client_data.read().clone()
    }

    /// Sets whether the client may enable Bedrock vibrant visuals during resource-pack loading.
    pub fn set_allow_vibrant_visuals(&self, allowed: bool) {
        self.allow_vibrant_visuals.store(allowed, Ordering::Release);
    }

    /// Returns the resource-pack event's vibrant-visuals policy for this session.
    pub fn allow_vibrant_visuals(&self) -> bool {
        self.allow_vibrant_visuals.load(Ordering::Acquire)
    }

    /// Get the device OS from client data
    pub fn device_os(&self) -> crate::auth::DeviceOS {
        self.client_data
            .read()
            .as_ref()
            .map(|d| d.device_os)
            .unwrap_or_default()
    }

    /// Get the input mode from client data
    pub fn input_mode(&self) -> crate::auth::InputMode {
        self.client_data
            .read()
            .as_ref()
            .map(|d| d.current_input_mode)
            .unwrap_or_default()
    }

    /// Set the server links
    pub fn set_server_links(&self, links: Vec<ServerLink>) {
        *self.server_links.write() = links;
    }

    /// Get the server links
    pub fn server_links(&self) -> Vec<ServerLink> {
        self.server_links.read().clone()
    }

    /// Update player statistics
    pub fn update_statistics(&self, stats: HashMap<(StatisticCategory, i32), i32>) {
        let mut statistics = self.statistics.write();
        for (key, value) in stats {
            statistics.insert(key, value);
        }
    }

    /// Get a statistic value
    pub fn get_statistic(&self, category: StatisticCategory, stat_id: i32) -> i32 {
        self.statistics
            .read()
            .get(&(category, stat_id))
            .copied()
            .unwrap_or(0)
    }

    /// Get all statistics
    pub fn get_all_statistics(&self) -> HashMap<(StatisticCategory, i32), i32> {
        self.statistics.read().clone()
    }

    /// Check if waiting for statistics
    pub fn is_waiting_for_statistics(&self) -> bool {
        self.waiting_for_statistics.load(Ordering::Acquire)
    }

    /// Set whether waiting for statistics
    pub fn set_waiting_for_statistics(&self, waiting: bool) {
        self.waiting_for_statistics
            .store(waiting, Ordering::Release);
    }

    /// Check if player has accepted the code of conduct
    pub fn has_accepted_code_of_conduct(&self) -> bool {
        self.accepted_code_of_conduct.load(Ordering::Acquire)
    }

    /// Accept the code of conduct
    ///
    /// Ported from: GeyserSession.acceptCodeOfConduct() in Java
    ///
    /// Sets the accepted flag and sends the acknowledgement packet to the Java server.
    /// This is used during configuration phase when the server requires code of conduct acceptance.
    pub fn accept_code_of_conduct(&self) {
        if self.accepted_code_of_conduct.load(Ordering::Acquire) {
            return; // Already accepted
        }
        self.accepted_code_of_conduct.store(true, Ordering::Release);

        // Send acknowledgement packet to Java server
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundAcceptCodeOfConductPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut buf = BytesMut::new();
                    ServerboundAcceptCodeOfConductPacket::INSTANCE.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundAcceptCodeOfConductPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send code of conduct acceptance: {}", e);
                    }
                }
            });
        }
    }

    /// Set code of conduct acceptance state
    pub fn set_accepted_code_of_conduct(&self, accepted: bool) {
        self.accepted_code_of_conduct
            .store(accepted, Ordering::Release);
    }

    /// Get the player's locale
    ///
    /// Based on Java's `getLocale()` method.
    /// Returns the player's language/locale setting from the Bedrock client.
    /// Falls back to "en_US" if client data is not available.
    pub fn locale(&self) -> String {
        // Get locale from client data if available (set during login)
        self.client_data
            .read()
            .as_ref()
            .map(|data| data.language_code.clone())
            .filter(|code| !code.is_empty())
            .unwrap_or_else(|| "en_US".to_string())
    }

    /// Get the Xbox UID
    pub fn xuid(&self) -> Option<String> {
        self.xuid.read().clone()
    }

    /// Get the Bedrock player's username (display name from auth chain)
    ///
    /// Based on Java's GeyserSession.bedrockUsername(). Falls back to a descriptive placeholder
    /// (rather than an empty string) when called before login completes (`authData == null` in
    /// Java) - matches commit 009098b92 ("Handle pre-login packet errors (#6317)"), which added
    /// this fallback after a pre-login packet handling error tried to log the username before
    /// authentication had set it.
    pub fn bedrock_username(&self) -> String {
        self.auth_chain_data
            .read()
            .as_ref()
            .map(|data| data.identity.display_name.clone())
            .unwrap_or_else(|| "unknown (pre-login)".to_string())
    }

    /// Get the player's name used on the Java server
    ///
    /// This may differ from the Bedrock username if using Floodgate or a different auth mode.
    /// Based on Java's GeyserSession.playerName()
    pub fn player_name(&self) -> String {
        // For now, use the username. In full implementation, this would consider:
        // - Floodgate prefix
        // - Auth mode configuration
        // - Java server authentication results
        self.username()
    }

    /// Check if the session is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Check if the player has spawned
    pub fn is_spawned(&self) -> bool {
        self.spawned.load(Ordering::Acquire)
    }

    /// Mark the player as spawned
    pub fn set_spawned(&self, spawned: bool) {
        self.spawned.store(spawned, Ordering::Release);
        if spawned {
            self.start_tick_sender();
        }
    }

    /// Start the periodic tick sender background task.
    ///
    /// Ported from: Java Geyser's BedrockPlayerAuthInputTranslator which sends
    /// ServerboundClientTickEndPacket after every PlayerAuthInput (~20/sec).
    /// Additionally, shouldSendPositionReminder() sends a position echo every ~1 second.
    ///
    /// Without this, the Java server's tick synchronization breaks during idle periods
    /// (e.g., while digging) and it rejects all subsequent movement packets.
    fn start_tick_sender(&self) {
        if self.tick_sender_running.swap(true, Ordering::AcqRel) {
            return; // Already running
        }

        let Some(session_arc) = self.get_arc() else {
            tracing::warn!("Cannot start tick sender — no self reference");
            self.tick_sender_running.store(false, Ordering::Release);
            return;
        };

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(50)); // 20 tps
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

            loop {
                interval.tick().await;

                if session_arc.is_closed() || !session_arc.is_spawned() {
                    break;
                }

                // Check if downstream (Java server) is connected
                let has_downstream = session_arc.downstream.read().is_some();
                if !has_downstream {
                    break;
                }

                // Send position reminder every ~1 second (20 ticks)
                // Ported from: Java Geyser's InputCache.shouldSendPositionReminder()
                let counter = session_arc
                    .position_reminder_counter
                    .fetch_add(1, Ordering::Relaxed);
                // Position reminders are NOT sent here. Position is only forwarded
                // when the Bedrock client actually sends a MovePlayer packet, paired
                // with a ClientTickEnd in the movement handler. This tick sender only
                // provides idle-tick ClientTickEnd to keep the server's tick counter going.
                let _ = counter; // suppress unused warning

                // Always send ClientTickEnd — this is critical for Java server tick synchronization
                session_arc.send_client_tick_end();
            }

            session_arc
                .tick_sender_running
                .store(false, Ordering::Release);
            tracing::debug!("Tick sender stopped");
        });
    }

    /// Check if logged into Java server
    pub fn is_logged_in(&self) -> bool {
        self.logged_in.load(Ordering::Acquire)
    }

    /// Mark as logged into Java server
    pub fn set_logged_in(&self, logged_in: bool) {
        self.logged_in.store(logged_in, Ordering::Release);
    }

    /// Check if currently logging in
    pub fn is_logging_in(&self) -> bool {
        self.logging_in.load(Ordering::Acquire)
    }

    /// Coarse session-phase label for packet-capture debug output.
    ///
    /// Java Geyser's Bedrock-side session state is a proper enum
    /// (`BedrockPeer`/`GeyserSessionState`-shaped: login handshake -> resource pack negotiation
    /// / configuration -> in game); this port has no equivalent state machine on
    /// `GeyserSession`, only the individual `logging_in`/`logged_in`/`spawned` flags already
    /// used for real control flow elsewhere. This derives the closest 3-phase approximation
    /// from those flags rather than hardcoding a single value, so captured packet JSONL (see
    /// `record_bedrock_egress` call sites in [`Self::send_packet`]/[`Self::send_packet_async`])
    /// carries a phase-accurate `state` field instead of always claiming `"InGame"`.
    ///
    /// Only used for the `packet-capture` debug/test feature - `comparator.rs` in
    /// `geyserite-test-harness` does not compare this field, so it has no effect on
    /// equivalence-test pass/fail, only on how readable the captured JSONL is.
    #[cfg(feature = "packet-capture")]
    fn debug_session_state_label(&self) -> &'static str {
        session_state_label(self.is_spawned(), self.is_logged_in(), self.is_logging_in())
    }

    /// Mark as logging in
    pub fn set_logging_in(&self, logging_in: bool) {
        self.logging_in.store(logging_in, Ordering::Release);
    }

    /// Get client render distance (chunk radius)
    pub fn client_render_distance(&self) -> i32 {
        self.client_render_distance.load(Ordering::Acquire)
    }

    /// Set client render distance (chunk radius)
    ///
    /// Ported from: GeyserSession.setClientRenderDistance()
    ///
    /// When the client render distance changes relative to server render distance,
    /// we may need to recalculate and send a new ChunkRadiusUpdatedPacket.
    pub fn set_client_render_distance(&self, distance: i32) {
        let server_distance = self.server_render_distance.load(Ordering::Acquire);
        let old_client_distance = self.client_render_distance.load(Ordering::Acquire);

        // Check if square-to-circle conversion behavior changed
        let old_square_to_circle = old_client_distance < server_distance;
        let new_square_to_circle = distance < server_distance;

        self.client_render_distance
            .store(distance, Ordering::Release);
        tracing::debug!("Client render distance set to {}", distance);

        // If server render distance is set and the square-to-circle behavior changed,
        // recalculate the Bedrock render distance
        if server_distance != -1 && old_square_to_circle != new_square_to_circle {
            self.recalculate_bedrock_render_distance();
        }
    }

    /// Get server render distance
    pub fn server_render_distance(&self) -> i32 {
        self.server_render_distance.load(Ordering::Acquire)
    }

    /// Set server render distance
    ///
    /// Ported from: GeyserSession.setServerRenderDistance()
    ///
    /// Caps at 96 (max for mobile clients), stores the value, and sends
    /// ChunkRadiusUpdatedPacket to the client.
    pub fn set_server_render_distance(&self, distance: i32) {
        // Cap at 96 - larger values crash mobile clients
        let capped_distance = distance.min(96);
        self.server_render_distance
            .store(capped_distance, Ordering::Release);
        tracing::debug!("Server render distance set to {}", capped_distance);

        // Send ChunkRadiusUpdatedPacket to client
        self.recalculate_bedrock_render_distance();
    }

    /// Sends ChunkRadiusUpdatedPacket with the correct render distance
    ///
    /// Ported from: GeyserSession.recalculateBedrockRenderDistance()
    ///
    /// Converts Java render distance (square) to Bedrock (circular) using
    /// the formula: ceil((renderDistance + 1) * sqrt(2))
    fn recalculate_bedrock_render_distance(&self) {
        use bedrock_protocol_rs::packet::ChunkRadiusUpdatedPacket;

        let server_distance = self.server_render_distance.load(Ordering::Acquire);

        // Convert Java square render distance to Bedrock circular
        // Formula from ChunkUtils.squareToCircle: ceil((renderDistance + 1) * sqrt(2))
        const SQRT_OF_TWO: f64 = std::f64::consts::SQRT_2;
        let render_distance = ((server_distance + 1) as f64 * SQRT_OF_TWO).ceil() as i32;

        let packet = ChunkRadiusUpdatedPacket::new(render_distance);
        self.send_packet(&packet);
        tracing::info!("Sent ChunkRadiusUpdated with radius: {}", render_distance);
    }

    /// Get last chunk position (chunk coordinates)
    pub fn last_chunk_position(&self) -> Option<(i32, i32)> {
        *self.last_chunk_position.read()
    }

    /// Set last chunk position (chunk coordinates)
    pub fn set_last_chunk_position(&self, position: Option<(i32, i32)>) {
        *self.last_chunk_position.write() = position;
    }

    // ==================== Player Abilities ====================

    /// Get can fly state
    pub fn can_fly(&self) -> bool {
        self.can_fly.load(Ordering::Acquire)
    }

    /// Set can fly state
    pub fn set_can_fly(&self, can_fly: bool) {
        self.can_fly.store(can_fly, Ordering::Release);
    }

    /// Get flying state
    pub fn flying(&self) -> bool {
        self.flying.load(Ordering::Acquire)
    }

    /// Set flying state
    pub fn set_flying(&self, flying: bool) {
        self.flying.store(flying, Ordering::Release);
    }

    /// Get instabuild (creative instant break) state
    pub fn instabuild(&self) -> bool {
        self.instabuild.load(Ordering::Acquire)
    }

    /// Set instabuild state
    pub fn set_instabuild(&self, instabuild: bool) {
        self.instabuild.store(instabuild, Ordering::Release);
    }

    /// Get fly speed
    pub fn fly_speed(&self) -> f32 {
        *self.fly_speed.read()
    }

    /// Set fly speed
    pub fn set_fly_speed(&self, speed: f32) {
        *self.fly_speed.write() = speed;
    }

    /// Get walk speed
    pub fn walk_speed(&self) -> f32 {
        *self.walk_speed.read()
    }

    /// Set walk speed
    pub fn set_walk_speed(&self, speed: f32) {
        *self.walk_speed.write() = speed;
    }

    /// Get game mode
    pub fn game_mode(&self) -> u32 {
        self.game_mode.load(Ordering::Acquire)
    }

    /// Set game mode (0=survival, 1=creative, 2=adventure, 3=spectator)
    pub fn set_game_mode(&self, mode: u32) {
        self.game_mode.store(mode, Ordering::Release);
    }

    /// Get OP permission level
    pub fn op_permission_level(&self) -> i32 {
        self.op_permission_level.load(Ordering::Acquire)
    }

    /// Set OP permission level
    pub fn set_op_permission_level(&self, level: i32) {
        self.op_permission_level.store(level, Ordering::Release);
    }

    /// Check if player has a permission
    ///
    /// For standalone mode, this uses op level as the permission source.
    /// Platform-specific builds (Spigot, Velocity, etc.) would override this
    /// to check their native permission systems.
    ///
    // Permission parameter unused in standalone mode: all permissions use op level >= 2.
    // Platform integrations (Spigot, Velocity, etc.) would implement proper permission node checking.
    pub fn has_permission(&self, _: &str) -> bool {
        // Standalone mode: op level >= 2 has all permissions
        // This matches Java Geyser's StandaloneCloudCommandManager fallback behavior
        self.op_permission_level() >= 2
    }

    /// Check if cooldown display is enabled (from config)
    ///
    /// Returns true if cooldown type is not disabled
    pub fn cooldown_enabled(&self) -> bool {
        use super::cache::CooldownType;
        // Check the session's preference - if it's not disabled, cooldown is enabled
        self.preferences_cache().read().cooldown_preference() != CooldownType::Disabled
    }

    /// Get max custom skulls from config
    ///
    /// Returns 0 if custom skulls are disabled
    pub fn max_custom_skulls(&self) -> i32 {
        self.preferences_cache().read().max_custom_skulls()
    }

    /// Update the coordinate display based on preferences
    ///
    /// Sends the appropriate game rule packet to show/hide coordinates
    pub fn update_show_coordinates(&self) {
        use bedrock_protocol_rs::packet::{GameRuleData, GameRulesChangedPacket};

        let prefs = self.preferences_cache().read();
        let show = prefs.allow_show_coordinates() && prefs.prefers_show_coordinates();

        // Send game rule update to client
        let packet = GameRulesChangedPacket {
            game_rules: vec![GameRuleData::bool_rule("showcoordinates", show)],
        };
        self.send_packet(&packet);
    }

    /// Send a game rule update to the Bedrock client
    ///
    /// This sends a single game rule change to the Bedrock client.
    /// Based on Java's `session.sendGameRule(String, boolean)` method.
    pub fn send_bedrock_game_rule(&self, name: &str, value: bool) {
        use bedrock_protocol_rs::packet::{GameRuleData, GameRulesChangedPacket};

        let packet = GameRulesChangedPacket {
            game_rules: vec![GameRuleData::bool_rule(name, value)],
        };
        self.send_packet(&packet);
    }

    /// Set a boolean game rule on the Java server
    ///
    /// Sends a command to the Java server to update the game rule
    pub fn set_game_rule(&self, java_id: &str, value: bool) {
        // Update local cache
        self.world_cache().set_game_rule_by_id(java_id, value);

        // Send command to Java server
        let command = format!("gamerule {} {}", java_id, value);
        self.send_command(&command);
    }

    /// Set an integer game rule on the Java server
    ///
    /// Sends a command to the Java server to update the game rule
    pub fn set_game_rule_int(&self, java_id: &str, value: i32) {
        // Update local cache
        self.world_cache().set_game_rule_int_by_id(java_id, value);

        // Send command to Java server
        let command = format!("gamerule {} {}", java_id, value);
        self.send_command(&command);
    }

    /// Check if we've sent the StartGame packet
    ///
    /// Based on Java's `isSentSpawnPacket()`
    pub fn sent_spawn_packet(&self) -> bool {
        self.sent_spawn_packet.load(Ordering::Acquire)
    }

    /// Mark that we've sent the StartGame packet
    pub fn set_sent_spawn_packet(&self, sent: bool) {
        self.sent_spawn_packet.store(sent, Ordering::Release);
    }

    /// Get reduced debug info setting
    pub fn reduced_debug_info(&self) -> bool {
        self.reduced_debug_info.load(Ordering::Acquire)
    }

    /// Set reduced debug info setting
    /// Ported from: GeyserSession.setReducedDebugInfo() which also calls
    /// preferencesCache.updateShowCoordinates()
    pub fn set_reduced_debug_info(&self, reduced: bool) {
        self.reduced_debug_info.store(reduced, Ordering::Release);
        self.update_show_coordinates();
    }

    // ==================== Player Movement State ====================

    /// Check if player is sneaking
    pub fn sneaking(&self) -> bool {
        self.sneaking.load(Ordering::Acquire)
    }

    /// Set player sneaking state
    pub fn set_sneaking(&self, sneaking: bool) {
        self.sneaking.store(sneaking, Ordering::Release);
    }

    /// Start sneaking, activating an available shield when no swing animation is active.
    pub fn start_sneaking(&self, update_metadata: bool) {
        if self.arm_animation_ticks() >= 3 {
            self.attempt_to_block();
        }
        self.set_sneaking_state(true, update_metadata);
    }

    /// Stop sneaking and release an active shield block.
    pub fn stop_sneaking(&self, update_metadata: bool) {
        self.disable_blocking();
        self.set_sneaking_state(false, update_metadata);
    }

    fn set_sneaking_state(&self, sneaking: bool, update_metadata: bool) {
        self.set_sneaking(sneaking);
        self.player_entity
            .base()
            .set_flag(EntityFlag::Sneaking, sneaking);
        if update_metadata {
            self.player_entity.update_bedrock_metadata(self);
        }

        if let Some(geyser_id) = self.mouseover_entity() {
            let entity = self
                .entity_cache()
                .read()
                .get_entity_by_geyser_id(geyser_id);
            if let Some(entity) = entity {
                entity.update_interactive_tag(self);
            }
        }
    }

    /// Check if player is sprinting
    pub fn sprinting(&self) -> bool {
        self.sprinting.load(Ordering::Acquire)
    }

    /// Set player sprinting state
    pub fn set_sprinting(&self, sprinting: bool) {
        self.sprinting.store(sprinting, Ordering::Release);
    }

    /// Check if steering left
    pub fn steering_left(&self) -> bool {
        self.steering_left.load(Ordering::Acquire)
    }

    /// Set steering left state
    pub fn set_steering_left(&self, left: bool) {
        self.steering_left.store(left, Ordering::Release);
    }

    /// Check if steering right
    pub fn steering_right(&self) -> bool {
        self.steering_right.load(Ordering::Acquire)
    }

    /// Set steering right state
    pub fn set_steering_right(&self, right: bool) {
        self.steering_right.store(right, Ordering::Release);
    }

    /// Whether the player's hands are occupied steering a boat, blocking other item/block
    /// interactions.
    ///
    /// Ported from: `GeyserSession.isHandsBusy()`.
    pub fn is_hands_busy(&self) -> bool {
        self.mounted_vehicle_kind() == Some(VehicleKind::Boat)
            && (self.steering_left() || self.steering_right())
    }

    /// Check if the player is in a client-predicted vehicle (boat, horse, etc.)
    ///
    /// When true, the Bedrock client handles movement locally and sends position
    /// updates to the server. This affects how paddle animations are handled.
    pub fn in_client_predicted_vehicle(&self) -> bool {
        self.in_client_predicted_vehicle.load(Ordering::Acquire)
    }

    /// Set whether the player is in a client-predicted vehicle
    pub fn set_in_client_predicted_vehicle(&self, value: bool) {
        self.in_client_predicted_vehicle
            .store(value, Ordering::Release);
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.set_client_predicted(value);
        }
    }

    /// Construct the Java `VehicleComponent` equivalent when the session player
    /// becomes the rider of a live `ClientVehicle` entity.
    pub fn mount_client_vehicle(
        &self,
        kind: VehicleKind,
        geyser_id: u64,
        position: crate::entity::Vec3f,
        width: f32,
        height: f32,
    ) {
        let mut controller = VehicleController::new(kind, geyser_id, position, width, height);
        controller.set_client_predicted(self.in_client_predicted_vehicle());
        *self.mounted_vehicle.write() = Some(controller);
    }

    /// Remove the mounted component after Java confirms the dismount.
    pub fn dismount_client_vehicle(&self, geyser_id: u64) {
        let mut mounted = self.mounted_vehicle.write();
        if mounted.as_ref().is_some_and(|vehicle| vehicle.vehicle_geyser_id() == geyser_id) {
            *mounted = None;
        }
    }

    pub fn mounted_vehicle_kind(&self) -> Option<VehicleKind> {
        self.mounted_vehicle.read().as_ref().map(VehicleController::kind)
    }

    pub fn should_simulate_vehicle(&self, geyser_id: u64) -> bool {
        self.mounted_vehicle
            .read()
            .as_ref()
            .is_some_and(|vehicle| vehicle.vehicle_geyser_id() == geyser_id && vehicle.should_simulate_movement())
    }

    pub fn sync_client_vehicle_position(&self, geyser_id: u64, position: crate::entity::Vec3f) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            if vehicle.vehicle_geyser_id() == geyser_id {
                vehicle.component_mut().move_absolute(position);
            }
        }
    }

    /// Java's client-predicted boat/horse path. This is deliberately separate
    /// from `VehicleController::tick`: Java lets Bedrock simulate these two
    /// kinds and forwards its predicted position rather than simulating a
    /// second, competing local physics step.
    pub fn handle_client_predicted_vehicle_move(
        &self,
        geyser_id: u64,
        position: crate::entity::Vec3f,
        vehicle_rotation: (f32, f32),
    ) -> bool {
        let kind = match self.mounted_vehicle.read().as_ref() {
            Some(vehicle) if vehicle.vehicle_geyser_id() == geyser_id && vehicle.kind().is_client_predicted() => vehicle.kind(),
            _ => return false,
        };
        let Some(entity) = self.entity_cache().read().get_entity_by_geyser_id(geyser_id) else { return false; };
        let base = entity.base();
        base.set_position(position);
        base.set_rotation(vehicle_rotation.1, vehicle_rotation.0, vehicle_rotation.1);
        self.sync_client_vehicle_position(geyser_id, position);
        let yaw = if kind == VehicleKind::Boat { vehicle_rotation.1 - 90.0 } else { vehicle_rotation.1 };
        self.send_vehicle_move(position.x as f64, position.y as f64, position.z as f64, yaw, vehicle_rotation.0, base.is_on_ground());
        true
    }

    pub fn set_vehicle_input(&self, input: (f32, f32)) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.set_input(input);
        }
    }

    pub fn set_vehicle_jump_strength(&self, strength: f32) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            vehicle.set_jump_strength(strength);
        }
    }

    /// Process the Java horse/nautilus jump charge and emit the matching
    /// `START_HORSE_JUMP` command on release.
    pub fn update_vehicle_jump_input(&self, holding_jump: bool) {
        let jump_strength = self
            .mounted_vehicle
            .write()
            .as_mut()
            .and_then(|vehicle| vehicle.update_jump_input(holding_jump));
        if let Some(strength) = jump_strength {
            self.send_horse_jump(strength);
        }
    }

    pub fn set_vehicle_effect(&self, geyser_id: u64, effect: VehicleEffect, amplifier: i32) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            if vehicle.vehicle_geyser_id() == geyser_id {
                vehicle.set_effect(effect, amplifier);
            }
        }
    }

    pub fn remove_vehicle_effect(&self, geyser_id: u64, effect: VehicleEffect) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            if vehicle.vehicle_geyser_id() == geyser_id {
                vehicle.remove_effect(effect);
            }
        }
    }

    pub fn set_vehicle_attribute(&self, geyser_id: u64, attribute: VehicleAttribute, value: f64) {
        if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
            if vehicle.vehicle_geyser_id() == geyser_id {
                vehicle.set_attribute(attribute, value);
            }
        }
    }

    /// Schedule a dismount check
    ///
    /// When the Bedrock client dismounts, the server may not agree.
    /// This schedules a check after 1 second to see if we're still mounted
    /// to the same vehicle. If so, we re-mount the player client-side.
    ///
    /// Ported from Java's BedrockInteractTranslator LEAVE_VEHICLE handling.
    pub fn schedule_dismount_check(&self, vehicle_geyser_id: u64) {
        // Cancel any previous scheduled check
        if let Some(abort_handle) = self.mount_vehicle_abort.write().take() {
            abort_handle.abort();
        }

        // Get the weak reference to self - requires set_self_ref to have been called
        let Some(session_weak) = self.self_ref.read().clone() else {
            tracing::warn!("Cannot schedule dismount check: self_ref not set");
            return;
        };
        let player_geyser_id = self.player_entity().geyser_id();

        let task = tokio::spawn(async move {
            // Wait 1 second
            tokio::time::sleep(Duration::from_secs(1)).await;

            // Check if session is still valid
            let Some(session) = session_weak.upgrade() else {
                return;
            };

            // Check if player is still on the vehicle
            let current_vehicle_id = session.player_entity().vehicle_geyser_id();
            if current_vehicle_id != Some(vehicle_geyser_id) {
                // Player successfully dismounted or changed vehicles
                return;
            }

            // Server didn't acknowledge the dismount - re-mount the player client-side
            tracing::debug!(
                "Server didn't acknowledge dismount from vehicle {}, re-mounting",
                vehicle_geyser_id
            );

            use bedrock_protocol_rs::packet::{
                EntityLinkData, EntityLinkType, SetEntityLinkPacket,
            };

            // Create entity link to re-mount (PASSENGER type for multi-seat, immediate=true)
            let mut link_data = EntityLinkData::new(
                vehicle_geyser_id as i64,
                player_geyser_id as i64,
                EntityLinkType::Passenger,
            );
            link_data.immediate = true;
            link_data.rider_initiated = false;

            let packet = SetEntityLinkPacket::new(link_data);

            // Use the session's send_packet method which handles serialization and framing
            session.send_packet(&packet);
        });

        // Store the abort handle
        *self.mount_vehicle_abort.write() = Some(task.abort_handle());
    }

    /// Cancel any pending dismount check
    ///
    /// Called when the player successfully dismounts or changes vehicles.
    pub fn cancel_dismount_check(&self) {
        if let Some(abort_handle) = self.mount_vehicle_abort.write().take() {
            abort_handle.abort();
        }
    }

    /// Send paddle boat packet to Java server
    ///
    /// Called when the player's paddle state changes while in a boat.
    /// The right paddle turns when steering left or moving forward.
    /// The left paddle turns when steering right or moving forward.
    pub fn send_paddle_boat(&self, right_paddle: bool, left_paddle: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPaddleBoatPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPaddleBoatPacket::new(right_paddle, left_paddle);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPaddleBoatPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send paddle boat: {}", e);
                    }
                }
            });
        }
    }

    /// Send player input packet to Java server
    ///
    /// Ported from: Java's InputCache.processInputs() which sends ServerboundPlayerInputPacket
    ///
    /// This packet is sent when the player's input state changes (movement, jump, sneak, sprint).
    /// Used for vehicle steering and movement input.
    pub fn send_player_input(
        &self,
        forward: bool,
        backward: bool,
        left: bool,
        right: bool,
        jump: bool,
        shift: bool,
        sprint: bool,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerInputPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerInputPacket::new(
                        forward, backward, left, right, jump, shift, sprint,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundPlayerInputPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send player input: {}", e);
                    }
                }
            });
        }
    }

    /// Check if should send sneak packet to dismount
    pub fn should_send_sneak(&self) -> bool {
        self.should_send_sneak.load(Ordering::Acquire)
    }

    /// Set whether should send sneak packet
    pub fn set_should_send_sneak(&self, should: bool) {
        self.should_send_sneak.store(should, Ordering::Release);
    }

    /// Get the entity currently being looked at (mouseover)
    pub fn mouseover_entity(&self) -> Option<u64> {
        *self.mouseover_entity.read()
    }

    /// Set the mouseover entity
    pub fn set_mouseover_entity(&self, entity: Option<u64>) {
        *self.mouseover_entity.write() = entity;
    }

    // ==================== Block Interaction State ====================

    /// Get the position of the last block the player tried to place
    pub fn last_block_place_position(&self) -> Option<(i32, i32, i32)> {
        *self.last_block_place_position.read()
    }

    /// Set the position of the last block the player tried to place
    pub fn set_last_block_place_position(&self, pos: Option<(i32, i32, i32)>) {
        *self.last_block_place_position.write() = pos;
    }

    /// Get the Java item ID of the last block placed
    pub fn last_block_placed_item_id(&self) -> Option<i32> {
        *self.last_block_placed_item_id.read()
    }

    /// Set the Java item ID of the last block placed
    pub fn set_last_block_placed_item_id(&self, item_id: Option<i32>) {
        *self.last_block_placed_item_id.write() = item_id;
    }

    /// Check if the player is currently interacting with a block
    pub fn is_interacting(&self) -> bool {
        self.interacting.load(Ordering::Acquire)
    }

    /// Set whether the player is interacting with a block
    pub fn set_interacting(&self, interacting: bool) {
        self.interacting.store(interacting, Ordering::Release);
    }

    /// Get the position of the last block the player interacted with
    pub fn last_interaction_block_position(&self) -> (i32, i32, i32) {
        *self.last_interaction_block_position.read()
    }

    /// Set the position of the last block the player interacted with
    pub fn set_last_interaction_block_position(&self, pos: (i32, i32, i32)) {
        *self.last_interaction_block_position.write() = pos;
    }

    pub fn last_interaction_block_face(&self) -> i32 {
        self.last_interaction_block_face.load(Ordering::Acquire)
    }

    pub fn set_last_interaction_block_face(&self, face: i32) {
        self.last_interaction_block_face
            .store(face, Ordering::Release);
    }

    /// Get the player position when they last interacted
    pub fn last_interaction_player_position(&self) -> (f32, f32, f32) {
        *self.last_interaction_player_position.read()
    }

    /// Set the player position when they last interacted
    pub fn set_last_interaction_player_position(&self, pos: (f32, f32, f32)) {
        *self.last_interaction_player_position.write() = pos;
    }

    /// Get the time of the last interaction
    pub fn last_interaction_time(&self) -> u64 {
        self.last_interaction_time.load(Ordering::Acquire)
    }

    /// Set the time of the last interaction
    pub fn set_last_interaction_time(&self, time: u64) {
        self.last_interaction_time.store(time, Ordering::Release);
    }

    /// Check if the player intended to place a bucket
    pub fn placed_bucket(&self) -> bool {
        self.placed_bucket.load(Ordering::Acquire)
    }

    /// Set whether the player intended to place a bucket
    pub fn set_placed_bucket(&self, placed: bool) {
        self.placed_bucket.store(placed, Ordering::Release);
    }

    /// Check if the player is taking a book from a lectern
    ///
    /// This is set when the player clicks on a lectern with a book in creative mode.
    /// It's used to handle the dropped item correctly in inventory transaction handling.
    pub fn is_dropping_lectern_book(&self) -> bool {
        self.dropping_lectern_book.load(Ordering::Acquire)
    }

    /// Set whether the player is taking a book from a lectern
    pub fn set_dropping_lectern_book(&self, dropping: bool) {
        self.dropping_lectern_book
            .store(dropping, Ordering::Release);
    }

    /// Get the position of the last lower door block that was manually updated
    ///
    /// This is used in the DoorBlock workaround for Bedrock client behavior.
    /// Based on Java's `getLastLowerDoorPosition()`
    pub fn last_lower_door_position(&self) -> Option<(i32, i32, i32)> {
        *self.last_lower_door_position.read()
    }

    /// Set the position of the last lower door block that was manually updated
    ///
    /// Based on Java's `setLastLowerDoorPosition(Vector3i)`
    pub fn set_last_lower_door_position(&self, pos: Option<(i32, i32, i32)>) {
        *self.last_lower_door_position.write() = pos;
    }

    // ==================== Inventory State ====================

    /// Get the currently selected hotbar slot (0-8)
    pub fn held_item_slot(&self) -> i32 {
        self.held_item_slot.load(Ordering::Acquire)
    }

    /// Set the currently selected hotbar slot (0-8)
    pub fn set_held_item_slot(&self, slot: i32) {
        if !(0..=8).contains(&slot) {
            return;
        }
        self.held_item_slot.store(slot, Ordering::Release);
        self.player_inventory
            .write()
            .set_held_item_slot(slot as usize);
    }

    /// Store an item in the player inventory while applying player-specific item transition
    /// behavior.
    pub fn set_player_inventory_item(&self, slot: usize, item: crate::inventory::GeyserItemStack) {
        let mut inventory = self.player_inventory.write();
        self.handle_player_inventory_item_update(slot, inventory.held_item_slot(), &item);
        inventory.set_item(slot, item);
    }

    /// Apply the charged-crossbow transition performed by Java's `PlayerInventory.setItem`.
    fn handle_player_inventory_item_update(
        &self,
        slot: usize,
        held_item_slot: usize,
        new_item: &crate::inventory::GeyserItemStack,
    ) {
        use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

        if slot != PlayerInventory::HOTBAR_START + held_item_slot
            || !self.player_entity.base().get_flag(EntityFlag::UsingItem)
        {
            return;
        }

        let Some(identifier) = self
            .item_mappings()
            .get_mapping(new_item.java_id())
            .map(|mapping| mapping.java_identifier.as_str())
        else {
            return;
        };
        if identifier != "minecraft:crossbow" {
            return;
        }

        let charged = new_item
            .get_component(
                identifier,
                &self.component_cache.read(),
                DataComponentType::ChargedProjectiles,
            )
            .is_some_and(|component| {
                matches!(component, DataComponentValue::ItemStackList(stacks) if !stacks.is_empty())
            });
        if !charged {
            return;
        }

        self.player_entity
            .base()
            .set_flag(EntityFlag::UsingItem, false);
        self.player_entity.update_bedrock_metadata(self);
        self.release_item();
        self.last_charged_projectiles_time
            .store(Self::current_time_millis(), Ordering::Release);
    }

    /// Switch the player's selected hotbar slot and synchronize Java-side state.
    ///
    /// Ported from `GeyserSession.switchHeldSlot` at Geyser `fac896ef3`.
    pub fn switch_held_slot(&self, slot: i32) {
        if !self.is_spawned() || !(0..=8).contains(&slot) {
            return;
        }

        let old_slot = self.player_inventory.read().held_item_slot() as i32;
        if old_slot == slot {
            // Re-sending the same slot is not Java behavior and disrupts protection plugins.
            return;
        }

        self.check_book_edit_for_send();

        let (old_item, new_item) = {
            let mut inventory = self.player_inventory.write();
            let old_item = inventory.item_in_hand().clone();
            inventory.set_held_item_slot(slot as usize);
            let new_item = inventory.item_in_hand().clone();
            (old_item, new_item)
        };
        self.held_item_slot.store(slot, Ordering::Release);
        self.send_set_carried_item(slot as i16);

        let switched_to_shield = self
            .item_mappings()
            .get_mapping(new_item.java_id())
            .is_some_and(|mapping| mapping.java_identifier == "minecraft:shield");
        if self.sneaking() && switched_to_shield {
            self.schedule_in_event_loop_ticks(1, |session| {
                session.use_item(geyserite_protocol_java::packets::serverbound::Hand::MainHand);
            });
        }

        if !old_item.is_same_item(&new_item) {
            crate::util::cooldown_utils::set_cooldown_hit_time(self);
        }

        if let Some(geyser_id) = self.mouseover_entity() {
            let entity = self
                .entity_cache()
                .read()
                .get_entity_by_geyser_id(geyser_id);
            if let Some(entity) = entity {
                entity.update_interactive_tag(self);
            }
        }
    }

    /// Get the currently open container's Bedrock window ID
    ///
    /// Returns -1 if no container is open.
    pub fn open_container_id(&self) -> i32 {
        self.open_container_id.load(Ordering::Acquire)
    }

    /// Set the currently open container's Bedrock window ID
    ///
    /// Set to -1 when no container is open.
    pub fn set_open_container_id(&self, id: i32) {
        self.open_container_id.store(id, Ordering::Release);
    }

    /// Get the player inventory
    ///
    /// Based on Java's `getPlayerInventory()` method.
    pub fn player_inventory(&self) -> &RwLock<PlayerInventory> {
        &self.player_inventory
    }

    /// Get mutable access to the player inventory
    ///
    /// Convenience method that returns a write guard.
    pub fn player_inventory_mut(&self) -> parking_lot::RwLockWriteGuard<'_, PlayerInventory> {
        self.player_inventory.write()
    }

    /// Get the currently open container inventory
    ///
    /// Based on Java's `getOpenInventory()` method.
    /// Returns None if no container is open (only player inventory).
    pub fn open_inventory(&self) -> parking_lot::RwLockReadGuard<'_, Option<InventoryHolder>> {
        self.open_inventory.read()
    }

    /// Check if the player inventory is the currently open inventory
    ///
    /// Returns true if no container is open (meaning the player inventory
    /// is what the player is looking at), or if the player inventory window
    /// (ID 0) is explicitly open.
    ///
    /// Used for creative mode checks where Java doesn't support the 2x2
    /// crafting grid recipe book.
    pub fn is_player_inventory_open(&self) -> bool {
        // If no container is open (open_container_id == -1) or the player
        // inventory is explicitly open (container_id == 0)
        let container_id = self.open_container_id();
        container_id == -1 || container_id == 0
    }

    /// Get an inventory by container ID
    ///
    /// Based on Java's concept of getting inventory by window ID.
    /// Container ID 0 is the player inventory, other IDs are containers.
    /// Returns None if the container doesn't exist.
    pub fn get_inventory(&self, container_id: i32) -> Option<InventoryHolderRef<'_>> {
        if container_id == 0 {
            // Player inventory
            Some(InventoryHolderRef::Player(self.player_inventory.write()))
        } else {
            // Check open inventory
            let open = self.open_inventory.read();
            if let Some(ref holder) = *open {
                if holder.java_id() == container_id {
                    // We need to return a reference, but we can't return the guard
                    // Return a wrapper that holds the guard, caller uses open_inventory() directly
                    drop(open);
                    return Some(InventoryHolderRef::Container(self.open_inventory.read()));
                }
            }
            None
        }
    }

    /// Get the inventory translator registry
    ///
    /// Based on Java's registry access pattern.
    pub fn inventory_translator_registry(&self) -> &InventoryTranslatorRegistry {
        &self.inventory_translator_registry
    }

    /// Close any open form/modal dialog
    ///
    /// Based on Java's `closeForm()` method.
    /// Forms are Bedrock's equivalent of popup dialogs.
    pub fn close_form(&self) {
        // A dialog owns a Bedrock form, but closing that form must not recursively close the
        // dialog manager. Callers that replace a dialog explicitly close the manager first.
        self.close_forms();

        // Clear the current form ID tracking
        let form_id = self.current_form_id();
        if form_id.is_some() {
            self.set_current_form_id(None);
            tracing::debug!("Form closed via close_form() (form_id={:?})", form_id);
        } else {
            tracing::debug!("Form closed via close_form() (no tracked form)");
        }

        // Note: Bedrock doesn't have an explicit "close form" packet.
        // Forms close automatically when the player interacts with them or presses back.
    }

    /// Close the currently open container inventory
    ///
    /// Based on Java's handling of container close.
    /// If send_close is true, sends close packet to the Bedrock client.
    pub fn close_current_inventory(&self, send_close: bool) {
        let mut open = self.open_inventory.write();
        if let Some(holder) = open.take() {
            let translator = holder.translator().clone();
            let mut inventory = holder.inventory_mut();
            translator.close_inventory(self, &mut inventory, send_close);
            tracing::debug!("Closed container inventory {}", inventory.java_id());
        }
    }

    /// Update the cursor display to the Bedrock client
    ///
    /// Sends an InventorySlotPacket with the current cursor item to the UI container.
    /// This synchronizes the cursor between the Java server state and Bedrock client.
    ///
    /// Ported from: InventoryUtils.updateCursor(GeyserSession session)
    pub fn update_cursor(&self) {
        use bedrock_protocol_rs::packet::InventorySlotPacket;

        let player_inv = self.player_inventory.read();
        let cursor = player_inv.cursor();

        // UI container ID is 124, slot 0 is the cursor
        let packet = InventorySlotPacket::new(124, 0, cursor.to_item_data());

        tracing::trace!("Updating cursor: {:?}", cursor);
        self.send_packet(&packet);
    }

    /// Clear the cursor and update the Bedrock client
    ///
    /// Sets the cursor to empty and sends the update.
    pub fn clear_cursor(&self) {
        use crate::inventory::GeyserItemStack;

        {
            let mut player_inv = self.player_inventory.write();
            player_inv.set_cursor(GeyserItemStack::EMPTY);
        }
        self.update_cursor();
    }

    // ==================== ItemStackRequest Actions ====================
    //
    // NOTE: the handlers in this section translate Bedrock `ItemStackRequest` actions directly
    // into single `send_container_click_*` calls, without going through `ClickPlan`'s
    // simulation. Java Geyser's real `InventoryTranslator.translateRequests()` builds a
    // `ClickPlan` for these actions instead, which is what makes `changed_slots`/`carried_item`
    // (see `ClickPlan.execute()`) meaningful: those fields are derived from the plan's own
    // simulated cursor/item state as it replays each action. These handlers have no such
    // simulation to draw from, so they pass `vec![]`/`None` - identical to the bytes these
    // call sites already sent on the wire before `changed_slots`/`carried_item` existed as
    // parameters. Porting `InventoryTranslator.translateRequests()` so these handlers build and
    // execute a real `ClickPlan` (like `ClickPlan::execute` now does via
    // `GeyserSession::execute_click_plan`, below) is a separate, much larger port; it is not
    // part of this change.

    /// Handle inventory take action (pick up items from slot)
    ///
    /// Translates a Bedrock Take action into Java left-click to pick up items.
    pub fn handle_inventory_take(
        &self,
        _amount: u8,
        source_container: String,
        source_slot: i32,
        dest_container: String,
        dest_slot: i32,
    ) {
        use crate::inventory::{bedrock_to_java_player_slot, BedrockContainerName};

        tracing::trace!(
            "Inventory take: from {}:{} to {}:{}",
            source_container,
            source_slot,
            dest_container,
            dest_slot
        );

        let source_name = BedrockContainerName::from_debug_str(&source_container);
        let dest_name = BedrockContainerName::from_debug_str(&dest_container);

        if source_name.is_none() {
            tracing::warn!("Unknown source container: {}", source_container);
            return;
        }

        let java_source = bedrock_to_java_player_slot(source_name.unwrap(), source_slot);

        if java_source.slot < 0 && java_source.slot != -999 {
            return;
        }

        // If destination is cursor, left-click on source
        if dest_name == Some(BedrockContainerName::Cursor) {
            self.send_container_click_left(0, 0, java_source.slot as i16, vec![], None);
        } else if let Some(dn) = dest_name {
            let java_dest = bedrock_to_java_player_slot(dn, dest_slot);
            self.send_container_click_left(0, 0, java_source.slot as i16, vec![], None);
            self.send_container_click_left(0, 1, java_dest.slot as i16, vec![], None);
        }
    }

    /// Handle inventory place action (put items into slot)
    ///
    /// Translates a Bedrock Place action into Java click to place items.
    pub fn handle_inventory_place(
        &self,
        amount: u8,
        source_container: String,
        _source_slot: i32,
        dest_container: String,
        dest_slot: i32,
    ) {
        use crate::inventory::{bedrock_to_java_player_slot, BedrockContainerName};

        tracing::trace!(
            "Inventory place: {} items to {}:{}",
            amount,
            dest_container,
            dest_slot
        );

        let source_name = BedrockContainerName::from_debug_str(&source_container);
        let dest_name = BedrockContainerName::from_debug_str(&dest_container);

        if dest_name.is_none() {
            tracing::warn!("Unknown destination container: {}", dest_container);
            return;
        }

        let java_dest = bedrock_to_java_player_slot(dest_name.unwrap(), dest_slot);

        if java_dest.slot < 0 && java_dest.slot != -999 {
            return;
        }

        // If placing one item from cursor, use right-click
        if amount == 1 && source_name == Some(BedrockContainerName::Cursor) {
            self.send_container_click_right(0, 0, java_dest.slot as i16, vec![], None);
        } else {
            self.send_container_click_left(0, 0, java_dest.slot as i16, vec![], None);
        }
    }

    /// Handle inventory swap action (swap items between slots)
    ///
    /// Translates a Bedrock Swap action into Java clicks.
    pub fn handle_inventory_swap(
        &self,
        source_container: String,
        source_slot: i32,
        dest_container: String,
        dest_slot: i32,
    ) {
        use crate::inventory::{bedrock_to_java_player_slot, BedrockContainerName};

        tracing::trace!(
            "Inventory swap: {}:{} <-> {}:{}",
            source_container,
            source_slot,
            dest_container,
            dest_slot
        );

        let source_name = BedrockContainerName::from_debug_str(&source_container);
        let dest_name = BedrockContainerName::from_debug_str(&dest_container);

        if source_name.is_none() || dest_name.is_none() {
            tracing::warn!("Unknown container in swap");
            return;
        }

        let java_source = bedrock_to_java_player_slot(source_name.unwrap(), source_slot);
        let java_dest = bedrock_to_java_player_slot(dest_name.unwrap(), dest_slot);

        // Check if this is a hotbar swap
        if let Some(BedrockContainerName::Hotbar) = dest_name {
            self.send_container_click_swap_hotbar(
                0,
                0,
                java_source.slot as i16,
                dest_slot as u8,
                vec![],
                None,
            );
        } else {
            // Manual swap: pick up source, click dest, click source
            self.send_container_click_left(0, 0, java_source.slot as i16, vec![], None);
            self.send_container_click_left(0, 1, java_dest.slot as i16, vec![], None);
            self.send_container_click_left(0, 2, java_source.slot as i16, vec![], None);
        }
    }

    /// Handle inventory drop action
    ///
    /// Sends a drop packet to Java server.
    // Randomly parameter unused: Bedrock-specific scatter behavior has no Java equivalent -
    // Java always drops items in a predictable direction.
    pub fn handle_inventory_drop(&self, amount: u8, container: String, slot: i32, _: bool) {
        use crate::inventory::{bedrock_to_java_player_slot, BedrockContainerName};

        tracing::trace!(
            "Inventory drop: {} items from {}:{}",
            amount,
            container,
            slot
        );

        let container_name = BedrockContainerName::from_debug_str(&container);

        if container_name.is_none() {
            tracing::warn!("Unknown container for drop: {}", container);
            return;
        }

        let java_slot = bedrock_to_java_player_slot(container_name.unwrap(), slot);

        // Determine if dropping entire stack or single item
        if amount > 1 {
            self.send_container_click_drop_stack(0, 0, java_slot.slot as i16, vec![], None);
        } else {
            self.send_container_click_drop_one(0, 0, java_slot.slot as i16, vec![], None);
        }
    }

    /// Handle inventory destroy action (creative-mode item deletion)
    ///
    /// Ported from: `PlayerInventoryTranslator.translateRequest()`'s `DESTROY` case
    /// (`org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java`) - the
    /// creative-mode override of `InventoryTranslator.translateRequest()`. Java's base
    /// (survival-mode / non-player-inventory) `translateRequest()` has no `DESTROY` case at
    /// all, so a `DESTROY` action outside creative mode always rejects the whole request there
    /// instead; callers of this method must check `session.game_mode() == 1` first (see
    /// `BedrockItemStackRequestTranslator`) and treat `false` from either that check or this
    /// method's return value as "reject the request", matching Java's `rejectRequest()`.
    ///
    /// Unlike Take/Place/Swap/Drop (which send `ServerboundContainerClickPacket`s), Java's
    /// creative-mode item stack requests bypass `ClickPlan` entirely: they mutate the local
    /// `Inventory`/`GeyserItemStack` state directly (`existingItem.sub(count)` /
    /// `playerInv.getCursor().sub(count)`), then sync the server's copy via
    /// `sendCreativeAction()` -> `ServerboundSetCreativeModeSlotPacket`. This mirrors that:
    /// decrement the local slot (or cursor) via the same `PlayerInventory` state Take/Place/
    /// Swap/Drop already read `bedrock_to_java_player_slot` against, then send the creative
    /// slot packet with the resulting (possibly now-empty) item.
    ///
    /// Returns `false` if the request should be rejected (unknown container, or attempting to
    /// destroy from the 2x2 crafting grid - Java's `isCraftingGrid` check), `true` otherwise.
    pub fn handle_inventory_destroy(&self, count: u8, container: String, slot: i32) -> bool {
        use crate::inventory::{bedrock_to_java_player_slot, BedrockContainerName};

        tracing::trace!(
            "Inventory destroy: {} items from {}:{}",
            count,
            container,
            slot
        );

        let Some(container_name) = BedrockContainerName::from_debug_str(&container) else {
            tracing::warn!("Unknown container for destroy: {}", container);
            return false;
        };

        // Java: `isCraftingGrid(destroyAction.getSource())` rejects destroying directly from
        // the 2x2 crafting input grid.
        if container_name == BedrockContainerName::CraftingInput {
            return false;
        }

        let java_slot = bedrock_to_java_player_slot(container_name, slot);

        if java_slot.slot == -999 {
            // Cursor: Java only updates its local copy here (`playerInv.getCursor().sub(count)`)
            // - the Java server has no concept of the Bedrock cursor, so no packet is sent.
            let mut player_inv = self.player_inventory.write();
            let mut cursor = player_inv.cursor().copy();
            cursor.sub(count as i32);
            player_inv.set_cursor(cursor);
            return true;
        }

        if java_slot.slot < 0 {
            tracing::warn!("Invalid slot for destroy: {}:{}", container, slot);
            return false;
        }

        let new_item = {
            let mut player_inv = self.player_inventory.write();
            player_inv.decrement_slot(java_slot.slot as usize, count as i32);
            player_inv.get_item(java_slot.slot as usize).copy()
        };

        self.send_creative_mode_slot(java_slot.slot as i16, &new_item);
        true
    }

    // ==================== Container Click Helper Methods ====================

    /// Send a left-click container action to Java
    ///
    /// `changed_slots`/`carried_item` are the hashed item states Java's
    /// `ClickPlan.execute()` sends alongside the click (see `DataComponentHashers.hashStack`) -
    /// callers that don't simulate the click (see the `ItemStackRequest Actions` note above)
    /// pass `vec![]`/`None`, matching what this method always sent before these parameters
    /// existed.
    fn send_container_click_left(
        &self,
        container_id: i32,
        state_id: i32,
        slot: i16,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut packet =
                        ServerboundContainerClickPacket::left_click(container_id, state_id, slot);
                    packet.changed_slots = changed_slots;
                    packet.carried_item = carried_item;
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send container left-click: {}", e);
                    }
                }
            });
        }
    }

    /// Send a right-click container action to Java
    ///
    /// See `send_container_click_left` for what `changed_slots`/`carried_item` represent.
    fn send_container_click_right(
        &self,
        container_id: i32,
        state_id: i32,
        slot: i16,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut packet =
                        ServerboundContainerClickPacket::right_click(container_id, state_id, slot);
                    packet.changed_slots = changed_slots;
                    packet.carried_item = carried_item;
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send container right-click: {}", e);
                    }
                }
            });
        }
    }

    /// Send a drop-one container action to Java
    ///
    /// See `send_container_click_left` for what `changed_slots`/`carried_item` represent.
    fn send_container_click_drop_one(
        &self,
        container_id: i32,
        state_id: i32,
        slot: i16,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut packet =
                        ServerboundContainerClickPacket::drop_one(container_id, state_id, slot);
                    packet.changed_slots = changed_slots;
                    packet.carried_item = carried_item;
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send container drop-one: {}", e);
                    }
                }
            });
        }
    }

    /// Send a drop-stack container action to Java
    ///
    /// See `send_container_click_left` for what `changed_slots`/`carried_item` represent.
    fn send_container_click_drop_stack(
        &self,
        container_id: i32,
        state_id: i32,
        slot: i16,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut packet =
                        ServerboundContainerClickPacket::drop_stack(container_id, state_id, slot);
                    packet.changed_slots = changed_slots;
                    packet.carried_item = carried_item;
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send container drop-stack: {}", e);
                    }
                }
            });
        }
    }

    /// Send a swap-to-hotbar container action to Java
    ///
    /// See `send_container_click_left` for what `changed_slots`/`carried_item` represent.
    fn send_container_click_swap_hotbar(
        &self,
        container_id: i32,
        state_id: i32,
        slot: i16,
        hotbar_slot: u8,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    ContainerActionType, ServerboundContainerClickPacket,
                };

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket {
                        container_id,
                        state_id,
                        slot,
                        action_type: ContainerActionType::MoveToHotbarSlot,
                        action_param: hotbar_slot,
                        changed_slots,
                        carried_item,
                    };
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send container swap-to-hotbar: {}", e);
                    }
                }
            });
        }
    }

    /// Send a bundle item selection to Java
    ///
    /// This tells the Java server which item in a bundle the player wants to extract.
    fn send_bundle_select(&self, slot_id: i32, selected_item_index: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSelectBundleItemPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet =
                        ServerboundSelectBundleItemPacket::new(slot_id, selected_item_index);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSelectBundleItemPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send bundle select: {}", e);
                    }
                }
            });
        }
    }

    /// Execute a click plan by sending the appropriate packets to the Java server
    ///
    /// This translates the planned click actions into ServerboundContainerClickPacket
    /// and ServerboundSelectBundleItemPacket as needed.
    ///
    /// `clicks` carries each action's already-simulated `changed_slots`/`carried_item` (see
    /// `ClickPlan::execute`, the only current caller of this method - it computes these from
    /// its own simulation state per action, mirroring Java's `ClickPlan.execute()` /
    /// `DataComponentHashers.hashStack`).
    pub fn execute_click_plan(
        &self,
        container_id: i32,
        state_id: i32,
        clicks: &[crate::inventory::click::HashedClickAction],
        desired_bundle_slot: Option<usize>,
    ) {
        use crate::inventory::click::{click_dispatch, Click, ClickDispatch};

        for action in clicks {
            let changed_slots = action.changed_slots.clone();
            let carried_item = action.carried_item.clone();

            // RIGHT_BUNDLE needs an extra "which item in the bundle" selection packet before
            // the click itself. Ported from: the `case RIGHT_BUNDLE` comment in
            // `ClickPlan.simulateAction` / `sendSelectedBundleSlot`.
            if action.click == Click::RightBundle {
                if let Some(bundle_slot) = desired_bundle_slot {
                    self.send_bundle_select(action.slot, bundle_slot as i32);
                }
            }

            // LEFT_OUTSIDE/RIGHT_OUTSIDE always target the special "outside, not holding" slot
            // rather than whatever slot value is recorded on the action (which `ClickPlan.add`
            // already forces to `Click::OUTSIDE_SLOT` = -999, so this is just making that
            // explicit at the send site too, matching `ServerboundContainerClickPacket
            // ::CLICK_OUTSIDE_SLOT`).
            let wire_slot = if matches!(action.click, Click::LeftOutside | Click::RightOutside) {
                -999
            } else {
                action.slot as i16
            };

            match click_dispatch(action.click) {
                ClickDispatch::Left => self.send_container_click_left(
                    container_id,
                    state_id,
                    wire_slot,
                    changed_slots,
                    carried_item,
                ),
                ClickDispatch::Right => self.send_container_click_right(
                    container_id,
                    state_id,
                    wire_slot,
                    changed_slots,
                    carried_item,
                ),
                ClickDispatch::Shift => self.send_container_click_shift(
                    container_id,
                    state_id,
                    wire_slot,
                    changed_slots,
                    carried_item,
                ),
                ClickDispatch::DropOne => self.send_container_click_drop_one(
                    container_id,
                    state_id,
                    wire_slot,
                    changed_slots,
                    carried_item,
                ),
                ClickDispatch::DropStack => self.send_container_click_drop_stack(
                    container_id,
                    state_id,
                    wire_slot,
                    changed_slots,
                    carried_item,
                ),
                ClickDispatch::SwapHotbar(hotbar_index) => self.send_container_click_swap_hotbar(
                    container_id,
                    state_id,
                    wire_slot,
                    hotbar_index,
                    changed_slots,
                    carried_item,
                ),
            }
        }

        tracing::trace!(
            "Executed {} click actions for container {}",
            clicks.len(),
            container_id
        );
    }

    /// Send a shift-click container action to Java
    ///
    /// See `send_container_click_left` for what `changed_slots`/`carried_item` represent.
    fn send_container_click_shift(
        &self,
        container_id: i32,
        state_id: i32,
        slot: i16,
        changed_slots: Vec<(i16, Option<HashedStack>)>,
        carried_item: Option<HashedStack>,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    ContainerActionType, ServerboundContainerClickPacket,
                };

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClickPacket {
                        container_id,
                        state_id,
                        slot,
                        action_type: ContainerActionType::ShiftClickItem,
                        action_param: 0, // Left shift-click
                        changed_slots,
                        carried_item,
                    };
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClickPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send container shift-click: {}", e);
                    }
                }
            });
        }
    }

    /// Send a `ServerboundSetCreativeModeSlotPacket` syncing one creative-mode slot to Java.
    ///
    /// Ported from: `PlayerInventoryTranslator.sendCreativeAction()`
    /// (`org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java`), which sends
    /// this after every creative-mode item stack request action that touched a slot (currently
    /// only [`Self::handle_inventory_destroy`] in this port). Java sends `ItemStack(-1, 0, null)`
    /// for an empty slot rather than omitting the item; [`crate::item::hashing`]'s hashed-stack
    /// helpers don't apply here since this is the older, non-hashed `ItemStack` wire format
    /// (see `MinecraftTypes.readOptionalItemStack`/`writeOptionalItemStack`, `untrusted=true`).
    fn send_creative_mode_slot(&self, slot: i16, item: &crate::inventory::GeyserItemStack) {
        use geyserite_protocol_java::data::component::DataComponents;
        use geyserite_protocol_java::packets::ItemStackJava;

        let wire_item = if item.is_empty() {
            ItemStackJava::empty()
        } else {
            ItemStackJava {
                item_id: item.java_id(),
                count: item.amount(),
                data_components: DataComponents::new(),
            }
        };

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCreativeModeSlotPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetCreativeModeSlotPacket::new(slot, wire_item);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundSetCreativeModeSlotPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send creative mode slot: {}", e);
                    }
                }
            });
        }
    }

    /// Send beacon payment packet to Java server
    pub fn send_beacon_payment(&self, primary_effect: i32, secondary_effect: i32) {
        tracing::debug!(
            "Beacon payment: primary={}, secondary={}",
            primary_effect,
            secondary_effect
        );

        // Convert -1 to None (Bedrock uses -1 for no effect)
        let primary = if primary_effect >= 0 {
            Some(primary_effect)
        } else {
            None
        };
        let secondary = if secondary_effect >= 0 {
            Some(secondary_effect)
        } else {
            None
        };

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetBeaconPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetBeaconPacket::new(primary, secondary);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSetBeaconPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send beacon payment: {}", e);
                    }
                }
            });
        }
    }

    /// Send loom pattern selection to Java server
    ///
    /// Ported from: LoomInventoryTranslator.translateSpecialRequest()
    ///
    /// When the player selects a pattern in the loom that doesn't require a pattern item
    /// (the basic patterns available without a banner pattern item), we send a button click
    /// to the Java server with the pattern's index in the no_item_required list.
    pub fn send_loom_pattern(&self, pattern_id: String) {
        use crate::inventory::banner::get_loom_button_index;

        tracing::debug!("Loom pattern selected: {}", pattern_id);

        // Get the button index for this pattern
        let button_index = match get_loom_button_index(&pattern_id) {
            Some(index) => index,
            None => {
                // Pattern requires an item or is unknown - handled by item placement
                tracing::debug!(
                    "Loom pattern {} requires item or is unknown, skipping button click",
                    pattern_id
                );
                return;
            }
        };

        // Get the current container ID
        let container_id = self.open_container_id();
        if container_id < 0 {
            tracing::warn!("Loom pattern selected but no container is open");
            return;
        }

        // Send the button click packet to Java
        self.send_container_button_click(container_id, button_index);
        tracing::debug!(
            "Sent loom pattern button click: container={}, button={}",
            container_id,
            button_index
        );
    }

    // ==================== Container Close Handling ====================

    /// Set the closing inventory flag
    ///
    /// Ported from: GeyserSession.setClosingInventory()
    ///
    /// When true, we're in the process of closing an inventory
    /// (waiting for client confirmation)
    pub fn set_closing_inventory(&self, closing: bool) {
        self.closing_inventory.store(closing, Ordering::Release);
        tracing::trace!("Set closing inventory: {}", closing);
    }

    /// Get the closing inventory flag
    pub fn is_closing_inventory(&self) -> bool {
        self.closing_inventory.load(Ordering::Acquire)
    }

    /// Get the number of container open attempts for virtual inventories
    pub fn get_container_open_attempts(&self) -> i32 {
        self.container_open_attempts.load(Ordering::Acquire)
    }

    /// Reset container open attempts counter to 0
    pub fn reset_container_open_attempts(&self) {
        self.container_open_attempts.store(0, Ordering::Release);
    }

    /// Increment container open attempts counter
    pub fn increment_container_open_attempts(&self) {
        self.container_open_attempts.fetch_add(1, Ordering::AcqRel);
        tracing::trace!(
            "Incremented container open attempts to {}",
            self.container_open_attempts.load(Ordering::Acquire)
        );
    }

    /// Schedule a retry for opening a virtual inventory
    ///
    /// Ported from: GeyserSession.scheduleVirtualInventoryRetry()
    ///
    /// This method uses the NetworkStackLatency packet mechanism to schedule a delayed
    /// inventory open retry. When Bedrock receives this packet with the special magic
    /// timestamp, it responds with a NetworkStackLatencyPacket. The handler for that
    /// response (in BedrockNetworkStackLatencyTranslator) recognizes the magic value
    /// and calls back to attempt opening the inventory again. This workaround is needed
    /// because Bedrock Edition sometimes rejects inventory opens if they occur too
    /// quickly after closing a previous inventory.
    pub fn schedule_virtual_inventory_retry(&self) {
        use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;

        // Magic timestamp that the latency response handler recognizes
        const MAGIC_VIRTUAL_INVENTORY_HACK: i64 = -420069;

        // Send the latency packet - the response will trigger inventory retry
        let packet = NetworkStackLatencyPacket {
            timestamp: MAGIC_VIRTUAL_INVENTORY_HACK,
            needs_response: true,
        };
        self.send_packet(&packet);
        tracing::debug!("Scheduled virtual inventory retry via NetworkStackLatency hack");
    }

    /// Try to open any pending inventory
    ///
    /// Ported from: GeyserSession.tryOpenPendingInventory()
    ///
    /// Called after closing the current inventory to check if there's
    /// another inventory waiting to be opened.
    pub fn try_open_pending_inventory(&self) {
        // Check if there's a pending inventory
        let open_inv = self.open_inventory.read();
        if let Some(ref holder) = *open_inv {
            if holder.is_pending() {
                drop(open_inv);
                self.open_pending_inventory();
            }
        }
    }

    /// Resend all cached forms to the client
    ///
    /// Called after inventory close when no inventory was open.
    /// Forms may have been blocked while inventories were displayed.
    pub fn resend_cached_forms(&self) {
        // Delegate to resend_all_forms which handles the actual form resending
        self.resend_all_forms();
    }

    /// Open a new container inventory
    ///
    /// Based on Java's inventory opening logic.
    /// Creates an InventoryHolder and stores it.
    pub fn open_new_inventory(
        &self,
        inventory: Inventory,
        translator: Arc<dyn InventoryTranslator>,
    ) {
        let holder = InventoryHolder::new(inventory, translator.clone());

        // Prepare the inventory (spawn fake blocks/entities if needed)
        {
            let mut inv = holder.inventory_mut();
            if !translator.prepare_inventory(self, &mut inv) {
                tracing::warn!("Failed to prepare inventory, not opening");
                return;
            }
            translator.open_inventory(self, &mut inv);
        }

        *self.open_inventory.write() = Some(holder);
    }

    /// Connect the player to the game world
    ///
    /// Ported from: GeyserSession.connect()
    ///
    /// This method sends the StartGame packet and other initialization packets
    /// to the Bedrock client after receiving the Java Login packet.
    pub fn connect(&self) {
        use bedrock_protocol_rs::packet::{
            AttributeData, AuthoritativeMovementMode, ChatRestrictionLevel, DimensionDataPacket,
            DimensionDefinition, ExperimentData, GamePublishSetting, GameRuleData, GameRuleValue,
            GameRulesChangedPacket, GameType, PlayStatusPacket, SetCommandsEnabledPacket,
            SpawnBiomeType, StartGamePacket, StartGamePlayerPermission, UpdateAttributesPacket,
        };
        use bedrock_protocol_rs::types::{Vector2f, Vector3f, Vector3i};

        let geyser_id = self.player_entity().geyser_id();
        let game_mode = self.game_mode();

        // Convert our game mode to Bedrock GameType
        let game_type = match game_mode {
            0 => GameType::Survival,
            1 => GameType::Creative,
            2 => GameType::Adventure,
            3 => GameType::Spectator,
            _ => GameType::Survival,
        };

        // Send DimensionDataPacket BEFORE StartGame (required for v503+)
        // Ported from: GeyserSession.connect() - sends dimension definitions to client
        // The client needs to know world bounds (minY, maxY) before loading
        let dimension_data = DimensionDataPacket {
            definitions: vec![DimensionDefinition {
                // 5 = Void generator; 3 = Overworld dimension type. The latter is serialized
                // from v975 and prevents 26.20 clients crashing on extended-height worlds.
                dimension_type: 3,
                ..DimensionDefinition::new("minecraft:overworld", 320, -64, 5)
            }],
        };
        self.send_packet(&dimension_data);
        tracing::info!("Sent DimensionDataPacket with overworld definition (minY=-64, maxY=320)");

        // Build StartGamePacket using the new bedrock-protocol-rs structure
        let start_game = StartGamePacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            player_game_type: game_type,
            player_position: Vector3f::new(0.0, 69.0, 0.0),
            rotation: Vector2f::new(1.0, 1.0), // Match Java Geyser
            seed: -1,                          // Match Java Geyser: setSeed(-1L)
            spawn_biome_type: SpawnBiomeType::Default,
            custom_biome_name: String::new(),
            dimension_id: 0, // Overworld
            generator_id: 1, // Infinite
            level_game_type: GameType::Survival,
            difficulty: 1, // Match Java Geyser: setDifficulty(1)
            default_spawn: Vector3i::new(0, 0, 0), // Match Java Geyser
            achievements_disabled: true,
            day_cycle_stop_time: -1,
            edu_edition_offers: 0,
            edu_features_enabled: false,
            education_production_id: String::new(),
            rain_level: 0.0,
            lightning_level: 0.0,
            platform_locked_content_confirmed: false,
            multiplayer_game: true,
            broadcasting_to_lan: true,
            xbl_broadcast_mode: GamePublishSetting::Public,
            platform_broadcast_mode: GamePublishSetting::Public,
            commands_enabled: true,
            texture_packs_required: false,
            experiments: vec![
                ExperimentData {
                    name: "data_driven_items".to_string(),
                    enabled: true,
                },
                ExperimentData {
                    name: "upcoming_creator_features".to_string(),
                    enabled: true,
                },
                ExperimentData {
                    name: "experimental_molang_features".to_string(),
                    enabled: true,
                },
            ],
            experiments_previously_toggled: true,
            bonus_chest_enabled: false,
            starting_with_map: false,
            trusting_players: true, // Match Java Geyser
            default_player_permission: StartGamePlayerPermission::Member,
            server_chunk_tick_range: 4,
            behavior_pack_locked: false,
            resource_pack_locked: false,
            from_locked_world_template: false,
            using_msa_gamertags_only: false,
            from_world_template: false,
            world_template_option_locked: false,
            only_spawning_v1_villagers: false,
            vanilla_version: "*".to_string(),
            limited_world_width: 0,
            limited_world_height: 0,
            nether_type: false,
            force_experimental_gameplay: None,
            chat_restriction_level: ChatRestrictionLevel::None,
            disabling_player_interactions: false,
            disabling_personas: false,
            disabling_custom_skins: false,
            level_id: "Geyserite".to_string(),
            level_name: "Geyserite".to_string(),
            premium_world_template_id: "00000000-0000-0000-0000-000000000000".to_string(),
            trial: false,
            authoritative_movement_mode: AuthoritativeMovementMode::Server,
            rewind_history_size: 0,
            server_authoritative_block_breaking: true,
            current_tick: -1, // Match Java Geyser
            enchantment_seed: 0,
            block_palette_nbt: self
                .block_mappings()
                .map(|m| m.block_palette_nbt.clone())
                .unwrap_or_default(),
            block_properties: self
                .block_mappings()
                .map(|mappings| {
                    mappings
                        .custom_block_properties
                        .iter()
                        .map(
                            |(name, nbt)| bedrock_protocol_rs::packet::BlockPropertyData {
                                name: name.clone(),
                                nbt: nbt.clone(),
                            },
                        )
                        .collect()
                })
                .unwrap_or_default(),
            multiplayer_correlation_id: String::new(),
            inventories_server_authoritative: true,
            server_engine: String::new(),
            block_registry_checksum: 0,
            world_template_id: [0u8; 16],
            client_side_generation_enabled: false,
            emote_chat_muted: false,
            block_network_ids_hashed: true,
            created_in_editor: false,
            exported_from_editor: false,
            game_rules: Vec::new(),
            server_id: String::new(),
            world_id: String::new(),
            scenario_id: String::new(),
            owner_id: String::new(), // v818+
            ..Default::default()
        };

        self.send_packet(&start_game);
        self.set_sent_spawn_packet(true);

        // Sync entity properties - must be sent right after StartGame
        // Ported from: GeyserSession.java:858 - syncEntityProperties()
        self.sync_entity_properties();

        // Send additional initialization packets
        // Ported from: GeyserSession.java - order is critical:
        // 1. ItemComponentPacket
        // 2. sendEmptyChunks (at least one chunk at player position)
        // 3. BiomeDefinitionListPacket
        // 4. AvailableEntityIdentifiersPacket
        // 5. CameraPresetsPacket
        // 6. CreativeContentPacket
        // 7. PlayStatus PLAYER_SPAWN
        // 8. SetCommandsEnabledPacket
        // 9. UpdateAttributesPacket
        // 10. GameRulesChangedPacket
        self.send_init_packets();

        // Send PlayStatus with PLAYER_SPAWN after init packets
        let play_status = PlayStatusPacket::player_spawn();
        self.send_packet(&play_status);
        tracing::info!("Sent PlayStatus PLAYER_SPAWN to Bedrock client");

        // Enable commands
        let commands_enabled = SetCommandsEnabledPacket {
            commands_enabled: true,
        };
        self.send_packet(&commands_enabled);

        // Send initial attributes (movement speed)
        let mut attributes = UpdateAttributesPacket::new(geyser_id);
        attributes.attributes.push(AttributeData::full(
            "minecraft:movement",
            0.0,          // minimum
            3.4028235e38, // maximum
            0.1,          // value (default walk speed)
            0.0,          // default_minimum
            3.4028235e38, // default_maximum
            0.1,          // default_value
            Vec::new(),   // modifiers
        ));
        self.send_packet(&attributes);

        // Send initial game rules
        let game_rules_packet = GameRulesChangedPacket {
            game_rules: vec![
                GameRuleData {
                    name: "naturalregeneration".to_string(),
                    editable: false,
                    value: GameRuleValue::Bool(false),
                },
                GameRuleData {
                    name: "keepinventory".to_string(),
                    editable: false,
                    value: GameRuleValue::Bool(true),
                },
                GameRuleData {
                    name: "spawnradius".to_string(),
                    editable: false,
                    value: GameRuleValue::Int(0),
                },
                GameRuleData {
                    name: "recipesunlock".to_string(),
                    editable: false,
                    value: GameRuleValue::Bool(true),
                },
                GameRuleData {
                    name: "locatorBar".to_string(),
                    editable: false,
                    // Ported from upstream commit d6d491fbd: on Bedrock 26.10+ the client only
                    // shows the locator bar once it actually has waypoints on it, so it's safe
                    // to enable up front there. On older protocols we still disable it until
                    // we're sure the server wants it (see waypoint_cache's uses_26_10_waypoint_packet
                    // gate elsewhere, which flips it on/off as waypoints are tracked/cleared).
                    value: GameRuleValue::Bool(super::cache::waypoint_cache::uses_26_10_waypoint_packet(self)),
                },
            ],
        };
        self.send_packet(&game_rules_packet);

        // Ported from: GeyserSession.java's connect()/startGame() flow - resetTimeParameters()
        // is called once initial game rules have been sent, freezing the day-time clock until
        // the first ClientboundSetTimePacket for the current dimension's default clock arrives.
        self.world_cache().reset_time_parameters(self);

        tracing::info!("Sent StartGame and initialization packets");
    }

    /// Send entity property definitions to the Bedrock client.
    ///
    /// Ported from: org/geysermc/geyser/session/GeyserSession.java:1841 - syncEntityProperties()
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
    ///
    /// Sends one SyncEntityPropertyPacket per entity type that has custom properties.
    /// These packets must be sent right after StartGame and before ItemComponentPacket.
    fn sync_entity_properties(&self) {
        use bedrock_protocol_rs::packet::SyncEntityPropertyPacket;

        // Entity properties data extracted from Java Geyser session
        // Format: count (u16LE), then for each entry: length (u16LE) + NBT bytes
        static ENTITY_PROPERTIES: &[u8] =
            include_bytes!("../../../../resources/bedrock/entity_properties.dat");

        // Parse the embedded data
        if ENTITY_PROPERTIES.len() < 2 {
            tracing::warn!("Entity properties data is too short");
            return;
        }

        let count = u16::from_le_bytes([ENTITY_PROPERTIES[0], ENTITY_PROPERTIES[1]]) as usize;
        let mut offset = 2;

        for i in 0..count {
            if offset + 2 > ENTITY_PROPERTIES.len() {
                tracing::warn!("Unexpected end of entity properties data at entry {}", i);
                break;
            }

            let len = u16::from_le_bytes([ENTITY_PROPERTIES[offset], ENTITY_PROPERTIES[offset + 1]])
                as usize;
            offset += 2;

            if offset + len > ENTITY_PROPERTIES.len() {
                tracing::warn!("Entity property {} data extends past end of file", i);
                break;
            }

            let nbt_data = ENTITY_PROPERTIES[offset..offset + len].to_vec();
            offset += len;

            let packet = SyncEntityPropertyPacket::with_data(nbt_data);
            self.send_packet(&packet);
        }

        // Custom definitions and their full property schema are registered in
        // the startup lifecycle before sessions are accepted. Send their NBT
        // definitions after the vanilla resource payload, as Java's
        // `Registries.BEDROCK_ENTITY_PROPERTIES` iteration does.
        match crate::geyser::Geyser::instance()
            .entity_definitions()
            .entity_property_data()
        {
            Ok(custom_properties) => {
                for data in custom_properties {
                    self.send_packet(&SyncEntityPropertyPacket::with_data(data));
                }
            }
            Err(error) => tracing::error!(%error, "Failed to serialize custom entity properties"),
        }

        tracing::info!("Sent {} SyncEntityPropertyPackets", count);
    }

    /// Send additional initialization packets after StartGame
    ///
    /// Ported from: org/geysermc/geyser/session/GeyserSession.java (sendStartGameResponsePackets)
    /// These packets must be sent after StartGame but before the player can interact.
    fn send_init_packets(&self) {
        use crate::registry::populator::get_bedrock_item_definitions;
        use crate::registry::BiomeDefinitions;
        use bedrock_protocol_rs::packet::{
            AvailableEntityIdentifiersPacket, BiomeDefinitionListPacket, CameraAudioListener,
            CameraPreset, CameraPresetsPacket, CreativeContentPacket, ItemComponentPacket,
            ItemDefinition, ItemVersion,
        };

        // Embedded registry data files from resources/bedrock/
        static ENTITY_IDENTIFIERS: &[u8] =
            include_bytes!("../../../../resources/bedrock/entity_identifiers.dat");

        // ItemComponentPacket - all item definitions
        // For v776+, item definitions must be sent via ItemComponentPacket
        // Ported from: GeyserSession.connect() - componentPacket.getItems().addAll(itemMappings.getItemDefinitions().values())
        // Must be this session's negotiated palette: runtime IDs move between Bedrock releases,
        // so announcing a different palette's table than the one behind `item_mappings()` makes
        // every ID the server later sends name a different item on the client - including
        // colliding with minecraft:shield, whose item format is 8 bytes longer than any other's.
        let bedrock_items = get_bedrock_item_definitions(self.protocol_version());
        let mut item_definitions: Vec<ItemDefinition> = bedrock_items
            .iter()
            .map(|state| ItemDefinition {
                identifier: state.name.clone(),
                runtime_id: state.id as i16,
                component_based: state.component_based,
                version: ItemVersion::Legacy, // Most vanilla items are legacy
                component_data: Vec::new(),   // No custom component data for vanilla items
            })
            .collect();
        if let Some(geyser) = crate::geyser::Geyser::try_instance() {
            item_definitions.extend(
                geyser
                    .custom_item_registry()
                    .registered_for_protocol(self.protocol_version())
                    .into_iter()
                    .map(|registered| ItemDefinition {
                        identifier: registered.bedrock_identifier.to_string(),
                        runtime_id: registered.runtime_id as i16,
                        component_based: true,
                        version: ItemVersion::DataDriven,
                        component_data: crate::registry::populator::custom_item::CustomItemRegistry::bedrock_component_data(&registered, self.protocol_version()),
                    }),
            );
        }
        let item_component = ItemComponentPacket::with_items(item_definitions);
        self.send_packet(&item_component);
        tracing::info!(
            "Sent ItemComponentPacket with {} item definitions",
            bedrock_items.len()
        );

        // Send empty chunk at player's initial position (0, 69, 0) = chunk (0, 0)
        // This provides the client with chunk data during loading - required before PlayStatus PLAYER_SPAWN.
        // A second empty chunk at the real position is sent by JavaPlayerPositionTranslator
        // when we receive the actual spawn position from the Java server.
        // Ported from: GeyserSession.connect() line 864 - ChunkUtils.sendEmptyChunks()
        self.send_empty_chunk(0, 0, false);

        // BiomeDefinitionListPacket - biome definitions for the client
        // v800+ uses binary format serialized from stripped_biome_definitions.json
        // Ported from: GeyserSession.connect() - biomeDefinitionListPacket.setBiomes(Registries.BIOMES.get())
        let biome_data = BiomeDefinitions::get_serialized_v800();
        let biome_list = BiomeDefinitionListPacket::with_biomes_data(biome_data.to_vec());
        self.send_packet(&biome_list);
        tracing::info!(
            "Sent BiomeDefinitionListPacket with {} bytes of v800+ data",
            biome_data.len()
        );

        // AvailableEntityIdentifiersPacket - entity type registry (always NBT format)
        tracing::info!(
            "Sending AvailableEntityIdentifiersPacket with {} bytes of NBT data",
            ENTITY_IDENTIFIERS.len()
        );
        let entity_identifier_data = crate::geyser::Geyser::instance()
            .entity_definitions()
            .entity_identifier_data(ENTITY_IDENTIFIERS)
            .unwrap_or_else(|error| {
                tracing::error!(%error, "Failed to serialize custom entity identifiers");
                ENTITY_IDENTIFIERS.to_vec()
            });
        let entity_identifiers = AvailableEntityIdentifiersPacket::with_data(entity_identifier_data);
        self.send_packet(&entity_identifiers);
        tracing::info!("Sent AvailableEntityIdentifiersPacket (ID=119)");

        // CameraPresetsPacket - camera presets for the client
        // Define the standard camera presets that Geyser uses
        let camera_presets = CameraPresetsPacket::with_presets(vec![
            CameraPreset {
                identifier: "minecraft:first_person".to_string(),
                ..Default::default()
            },
            CameraPreset {
                identifier: "minecraft:free".to_string(),
                ..Default::default()
            },
            CameraPreset {
                identifier: "minecraft:third_person".to_string(),
                ..Default::default()
            },
            CameraPreset {
                identifier: "minecraft:third_person_front".to_string(),
                ..Default::default()
            },
            // Geyser custom presets for audio/effects control
            CameraPreset {
                identifier: "geyser:free_audio".to_string(),
                parent_preset: "minecraft:free".to_string(),
                listener: Some(CameraAudioListener::Player),
                play_effect: Some(false),
                ..Default::default()
            },
            CameraPreset {
                identifier: "geyser:free_effects".to_string(),
                parent_preset: "minecraft:free".to_string(),
                listener: Some(CameraAudioListener::Camera),
                play_effect: Some(true),
                ..Default::default()
            },
            CameraPreset {
                identifier: "geyser:free_audio_effects".to_string(),
                parent_preset: "minecraft:free".to_string(),
                listener: Some(CameraAudioListener::Player),
                play_effect: Some(true),
                ..Default::default()
            },
        ]);
        self.send_packet(&camera_presets);

        // CreativeContentPacket - creative inventory items
        //
        // Populated from `resources/bedrock/creative_items.1_26_0.json`, parsed at startup by
        // `registry::populator::item::ItemMappingsBuilder::load_creative_items` into
        // `session.item_mappings().creative_item_groups()` / `.creative_items()`.
        //
        // Java reference: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java
        // (itemMappings.getCreativeItems() / getCreativeItemGroups()).
        let mappings = self.item_mappings();
        let group_count = mappings.creative_item_groups().len();
        let item_count = mappings.creative_items().len();
        let creative_content = CreativeContentPacket::with_groups(
            mappings.creative_item_groups().to_vec(),
            mappings.creative_items().to_vec(),
        );
        tracing::debug!(
            "Sending CreativeContentPacket with {} groups and {} items",
            group_count,
            item_count
        );
        self.send_packet(&creative_content);

        tracing::debug!("Sent init packets: ItemComponent, BiomeDefinitionList, AvailableEntityIdentifiers, CameraPresets, CreativeContent");
    }

    /// Send an empty chunk to the Bedrock client
    ///
    /// Ported from: org/geysermc/geyser/util/ChunkUtils.sendEmptyChunk()
    ///
    /// Empty chunks contain only biome data (no block sections). The client needs
    /// at least one chunk to be present before the player can spawn.
    ///
    /// # Arguments
    /// * `chunk_x` - Chunk X coordinate
    /// * `chunk_z` - Chunk Z coordinate
    /// * `force_update` - When true, also sends a single-block `UpdateBlockPacket` at
    ///   `(chunk_x << 4, 80, chunk_z << 4)` after the chunk. Matches Java's
    ///   `ChunkUtils.sendEmptyChunk`'s `if (forceUpdate)` branch, which works around the
    ///   Bedrock client not always redrawing a chunk that was previously loaded - currently
    ///   only `DimensionUtils.finalizeDimensionSwitch` passes `true` in Java (not yet ported
    ///   to this session; every call site in this port currently passes `false`).
    pub fn send_empty_chunk(&self, chunk_x: i32, chunk_z: i32, force_update: bool) {
        use bedrock_protocol_rs::packet::LevelChunkPacket;

        // For empty chunks, we need to send biome data for each vertical section.
        // Bedrock dimension height is typically 384 blocks (-64 to 320), which is 24 sub-chunks.
        // The biome data format for an empty chunk section is:
        // - First section: version byte (0 bits per block, runtime flag) + palette entry (biome ID 0)
        // - Subsequent sections: copy-from-previous marker (255 = (127 << 1) | 1)

        let sub_chunk_count = 24; // Overworld: 384 / 16 = 24 sections

        // Build the chunk data payload
        // Format: biome data for each section + border blocks byte
        let mut data = Vec::with_capacity(sub_chunk_count + 2);

        // First section biome data: version byte (1 = 0 bits per block + runtime flag) + VarInt palette
        // Version byte: (bits_per_block << 1) | runtime_flag = (0 << 1) | 1 = 1
        // Palette: single entry, biome ID 0 (plains) as VarInt = 0
        data.push(1); // Version byte
        data.push(0); // VarInt 0 for palette entry

        // Remaining sections: copy from previous
        // Marker byte: (127 << 1) | 1 = 255
        for _ in 1..sub_chunk_count {
            data.push(255); // Copy from previous section marker
        }

        // Border blocks - Edu edition only, write 0
        data.push(0);

        let data_len = data.len();
        let chunk_packet = LevelChunkPacket::new(
            chunk_x, chunk_z, 0, // Overworld dimension ID
            0, // sub_chunk_count of 0 means only biome data, no block sections
            data,
        );

        self.send_packet(&chunk_packet);
        tracing::info!(
            "Sent empty chunk at ({}, {}) with {} bytes of data",
            chunk_x,
            chunk_z,
            data_len
        );

        if force_update {
            use bedrock_protocol_rs::packet::UpdateBlockPacket;
            use std::collections::HashSet;

            let (x, y, z) = force_update_block_position(chunk_x, chunk_z);
            // Java block state ID 1, converted through the block mappings - matches
            // `session.getBlockMappings().getBedrockBlock(1)` exactly (an opaque Java block
            // state ID, not specifically "stone"; see ChunkUtils.sendEmptyChunk).
            let bedrock_runtime_id = self
                .block_mappings()
                .and_then(|m| {
                    m.get_by_java_id(1)
                        .map(|mapping| mapping.bedrock_runtime_id as u32)
                })
                .unwrap_or(0);

            // No `.getFlags().addAll(...)` call in Java here - flags are left at their default
            // (empty) `EnumSet.noneOf(Flag.class)`, unlike the `FLAG_ALL_PRIORITY` used
            // elsewhere in this port's chest/fake-block placement code. Built directly rather
            // than via `UpdateBlockPacket::new`/`with_flag_all_priority`, both of which
            // pre-populate flags that Java does not set here.
            let block_packet = UpdateBlockPacket {
                block_position_x: x,
                block_position_y: y,
                block_position_z: z,
                definition_runtime_id: bedrock_runtime_id,
                flags: HashSet::new(),
                data_layer: 0,
            };
            self.send_packet(&block_packet);
        }
    }

    /// Send adventure settings to the Bedrock client
    ///
    /// Based on Java's GeyserSession.sendAdventureSettings() method.
    /// Sends UpdateAdventureSettingsPacket and UpdateAbilitiesPacket.
    pub fn send_adventure_settings(&self) {
        use bedrock_protocol_rs::packet::{
            Ability, AbilityCommandPermission, AbilityLayer, AbilityLayerType,
            AbilityPlayerPermission, UpdateAbilitiesPacket, UpdateAdventureSettingsPacket,
        };

        let game_mode = self.game_mode();
        let op_level = self.op_permission_level();

        // Set command permission if OP permission level is high enough
        let command_permission = if op_level >= 2 {
            AbilityCommandPermission::GameDirectors
        } else {
            AbilityCommandPermission::Any
        };

        // Required to make command blocks destroyable
        let player_permission = if op_level >= 2 {
            AbilityPlayerPermission::Operator
        } else {
            AbilityPlayerPermission::Member
        };

        // Update the noClip and worldImmutable values based on the current gamemode
        let spectator = game_mode == 3; // SPECTATOR
        let world_immutable = game_mode == 2 || spectator; // ADVENTURE or SPECTATOR

        // Send UpdateAdventureSettingsPacket
        let adventure_settings = UpdateAdventureSettingsPacket::new()
            .with_immutable_world(world_immutable)
            .with_auto_jump(true);
        self.send_packet(&adventure_settings);

        // Get speeds, with workaround for zero walkspeed (causes issues since 1.19.10)
        let fly_speed = self.fly_speed();
        let walk_speed = {
            let ws = self.walk_speed();
            if ws == 0.0 {
                0.01
            } else {
                ws
            }
        };

        // Create base ability layer
        let mut base_layer = AbilityLayer::new(AbilityLayerType::Base);
        base_layer.fly_speed = fly_speed;
        base_layer.walk_speed = walk_speed;

        // Default abilities everyone gets
        base_layer.set_ability(Ability::Build, true, true);
        base_layer.set_ability(Ability::Mine, true, true);
        base_layer.set_ability(Ability::DoorsAndSwitches, true, true);
        base_layer.set_ability(Ability::OpenContainers, true, true);
        base_layer.set_ability(Ability::AttackPlayers, true, false);
        base_layer.set_ability(Ability::AttackMobs, true, false);
        base_layer.set_ability(Ability::FlySpeed, true, false);
        base_layer.set_ability(Ability::WalkSpeed, true, false);

        if self.can_fly() {
            base_layer.set_ability(Ability::MayFly, true, true);
        }

        if game_mode == 1 {
            // Creative
            base_layer.set_ability(Ability::Instabuild, true, true);
        }

        if op_level >= 2 {
            base_layer.set_ability(Ability::OperatorCommands, true, true);
        }

        if self.flying() || spectator {
            base_layer.set_ability(Ability::Flying, true, true);
        }

        let mut update_abilities = UpdateAbilitiesPacket::new(self.geyser_id() as i64)
            .with_player_permission(player_permission)
            .with_command_permission(command_permission)
            .add_layer(base_layer);

        // Add spectator layer if needed
        if spectator {
            let mut spectator_layer = AbilityLayer::new(AbilityLayerType::Spectator);
            spectator_layer.set_ability(Ability::Build, true, false);
            spectator_layer.set_ability(Ability::Mine, true, false);
            spectator_layer.set_ability(Ability::DoorsAndSwitches, true, false);
            spectator_layer.set_ability(Ability::OpenContainers, true, false);
            spectator_layer.set_ability(Ability::AttackPlayers, true, false);
            spectator_layer.set_ability(Ability::AttackMobs, true, false);
            spectator_layer.set_ability(Ability::Invulnerable, true, true);
            spectator_layer.set_ability(Ability::Flying, true, true);
            spectator_layer.set_ability(Ability::MayFly, true, false);
            spectator_layer.set_ability(Ability::Instabuild, true, false);
            spectator_layer.set_ability(Ability::NoClip, true, true);

            update_abilities = update_abilities.add_layer(spectator_layer);
        }

        self.send_packet(&update_abilities);
        tracing::debug!(
            "Sent adventure settings (game_mode: {}, can_fly: {}, flying: {})",
            game_mode,
            self.can_fly(),
            self.flying()
        );
    }

    /// Send Java client settings to the server
    ///
    /// Based on Java's sendJavaClientSettings
    pub fn send_java_client_settings(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let locale = self.locale().to_lowercase();
            let view_distance = self.client_render_distance.load(Ordering::Acquire) as i8;

            // IMPORTANT: Read state_sync() NOW (before spawning) because it's set synchronously
            // in finish_configuration.rs via set_state_sync(). The client's internal state
            // (client_guard.state()) is only updated later in the async task, which creates
            // a race condition where we might send the wrong packet ID.
            let current_state = ds.state_sync();

            tracing::info!(
                "[CLIENT SETTINGS] Sending Java client settings: locale={}, view_distance={}, state={:?}",
                locale, view_distance, current_state
            );

            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundClientInformationPacket;
                use geyserite_protocol_java::ProtocolState;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let mut packet = ServerboundClientInformationPacket::new(locale, view_distance);
                    // All skin parts visible (127 = 0x7F = all 7 bits set)
                    packet.displayed_skin_parts = 0x7F;
                    // Enable chat colors
                    packet.chat_colors = true;
                    // Right hand preference
                    packet.main_hand = 1;
                    // Allow server listings
                    packet.allow_server_listings = true;
                    // All particles
                    packet.particle_status = 0;

                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);

                    // Use correct packet ID based on protocol state captured before spawn:
                    // - Configuration state: ID 0
                    // - Game state: ID 0x0D (13)
                    let packet_id = match current_state {
                        ProtocolState::Configuration => 0, // Configuration state ClientInformation ID
                        _ => ServerboundClientInformationPacket::PACKET_ID, // Game state ID (0x0D = 13)
                    };

                    tracing::info!(
                        "[CLIENT SETTINGS] Using packet ID {} for captured state {:?}",
                        packet_id,
                        current_state
                    );

                    let raw = RawPacket::new(packet_id, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send client settings: {}", e);
                    } else {
                        tracing::debug!(
                            "Sent Java client settings (render distance: {})",
                            view_distance
                        );
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send client settings - not connected to Java server");
        }
    }

    /// Send brand packet to the Java server
    ///
    /// This sends the client brand identifier ("Geyserite") to the server.
    /// Based on Java's serverboundCustomPayloadPacket for brand.
    pub fn send_brand(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomPayloadPacket::brand("Geyserite");
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    // Use configuration packet ID since this is sent during config phase
                    let raw = RawPacket::new(
                        ServerboundCustomPayloadPacket::CONFIG_PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send brand packet: {}", e);
                    } else {
                        tracing::debug!("Sent brand packet to Java server");
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send brand packet - not connected to Java server");
        }
    }

    /// Send a custom plugin message to the Java server
    ///
    /// This is used for Floodgate form responses and other plugin communications.
    /// Based on Java's ServerboundCustomPayloadPacket.
    pub fn send_downstream_plugin_message(&self, channel: &str, data: &[u8]) {
        let downstream = self.downstream.read();
        let channel = channel.to_string();
        let data = data.to_vec();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomPayloadPacket::new(channel.clone(), data.clone());
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    // Use play phase packet ID since this is during gameplay
                    let raw =
                        RawPacket::new(ServerboundCustomPayloadPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!(
                            "Failed to send plugin message to channel '{}': {}",
                            channel,
                            e
                        );
                    } else {
                        tracing::debug!(
                            "Sent plugin message to channel '{}' ({} bytes)",
                            channel,
                            data.len()
                        );
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send plugin message - not connected to Java server");
        }
    }

    /// Get access to the chunk cache
    pub fn chunk_cache(&self) -> &RwLock<ChunkCache> {
        &self.chunk_cache
    }

    /// Get access to the entity cache
    pub fn entity_cache(&self) -> &RwLock<EntityCache> {
        &self.entity_cache
    }

    /// Get entity by Java ID, including the session player
    ///
    /// This is the preferred method for translators to look up entities by Java ID,
    /// as it correctly handles the session player which is not stored in the entity cache.
    ///
    /// Ported from: EntityCache.getEntityByJavaId() special handling
    /// Reference: upstream/GeyserMC/Geyser/.../EntityCache.java lines 131-136
    ///
    /// ```java
    /// public Entity getEntityByJavaId(int javaId) {
    ///     if (javaId == session.getPlayerEntity().getEntityId()) {
    ///         return session.getPlayerEntity();
    ///     }
    ///     return entities.get(entityIdTranslations.get(javaId));
    /// }
    /// ```
    ///
    /// Returns an `EntityRef` enum that can be either the session player or a cached entity.
    pub fn get_entity_by_java_id(&self, java_id: i32) -> Option<EntityRef<'_>> {
        // Check for session player first (matches Java Geyser behavior)
        if java_id == self.player_entity.entity_id() {
            return Some(EntityRef::SessionPlayer(&self.player_entity));
        }

        // Fall back to entity cache
        self.entity_cache
            .read()
            .get_entity_by_java_id(java_id)
            .map(EntityRef::Cached)
    }

    /// Check if an entity with the given Java ID is the session player
    ///
    /// This is a fast check that avoids borrowing.
    pub fn is_session_player(&self, java_id: i32) -> bool {
        java_id == self.player_entity.entity_id()
    }

    /// Get access to the entity effect cache
    ///
    /// Based on Java's `getEffectCache()`
    pub fn effect_cache(&self) -> &RwLock<EntityEffectCache> {
        &self.effect_cache
    }

    /// Get access to the recipe cache
    ///
    /// Based on Java's recipe management across GeyserSession.
    /// RecipeCache has internal locking so no RwLock wrapper needed.
    pub fn recipe_cache(&self) -> &RecipeCache {
        &self.recipe_cache
    }

    /// Get access to the world cache
    ///
    /// Based on Java's `getWorldCache()` method.
    /// Contains title timing, difficulty, sign editing state, etc.
    pub fn world_cache(&self) -> &WorldCache {
        &self.world_cache
    }

    /// Get access to the block break handler
    ///
    /// Based on Java's `getBlockBreakHandler()` method. See the field doc comment above for
    /// what is (and isn't) wired to this yet in this port.
    pub fn block_break_handler(&self) -> &BlockBreakHandler {
        &self.block_break_handler
    }

    /// Get the world border cache
    pub fn world_border(&self) -> &WorldBorder {
        &self.world_border
    }

    /// Get the tag cache
    pub fn tag_cache(&self) -> &TagCache {
        &self.tag_cache
    }

    /// Get access to the boss bar cache
    pub fn boss_bar_cache(&self) -> &RwLock<BossBarCache> {
        &self.boss_bar_cache
    }

    /// Update all boss bars (resend to client)
    ///
    /// Called after dimension change, respawn, or player initialization (Bedrock 1.18+ workaround).
    /// Based on Java's EntityCache.updateBossBars()
    pub fn update_boss_bars(&self) {
        self.boss_bar_cache.read().update_all(self);
    }

    /// Get access to the scoreboard cache
    ///
    /// Based on Java's `getWorldCache().getScoreboard()` method.
    pub fn scoreboard(&self) -> &Scoreboard {
        &self.scoreboard
    }

    /// Get access to the advancements cache
    ///
    /// Based on Java's `getAdvancementsCache()` method.
    pub fn advancements_cache(&self) -> &AdvancementsCache {
        &self.advancements_cache
    }

    /// Get access to the structure block cache
    ///
    /// Based on Java's `getStructureBlockCache()` method.
    /// Used to track structure block editing state.
    pub fn structure_block_cache(&self) -> &RwLock<StructureBlockCache> {
        &self.structure_block_cache
    }

    /// Get access to the book edit cache
    ///
    /// Based on Java's `getBookEditCache()` method.
    /// Used to rate-limit book edit packets to avoid server kicks.
    pub fn book_edit_cache(&self) -> &RwLock<BookEditCache> {
        &self.book_edit_cache
    }

    /// Get access to the preferences cache
    ///
    /// Based on Java's `getPreferencesCache()` method.
    /// Stores client preferences for coordinates, skulls, cooldowns, etc.
    pub fn preferences_cache(&self) -> &RwLock<PreferencesCache> {
        &self.preferences_cache
    }

    /// Get access to the registry cache
    ///
    /// Based on Java's `getRegistryCache()` method.
    /// Stores server-sent registry data (dimensions, biomes, damage types, etc.)
    pub fn registry_cache(&self) -> &RwLock<RegistryCache> {
        &self.registry_cache
    }

    /// Get access to the resolved default item data components cache.
    ///
    /// Based on Java's `getComponentCache()` method. See
    /// [`crate::session::cache::component_cache::ComponentCache`]'s doc comment for what it's
    /// used for and its resolution lifecycle.
    pub fn component_cache(&self) -> &RwLock<ComponentCache> {
        &self.component_cache
    }

    /// Get the skull cache
    ///
    /// Manages custom player head entities for Bedrock rendering.
    pub fn skull_cache(&self) -> &RwLock<SkullCache> {
        &self.skull_cache
    }

    /// Get the bundle cache
    ///
    /// Manages bundle item contents and their Bedrock container IDs.
    pub fn bundle_cache(&self) -> &RwLock<BundleCache> {
        &self.bundle_cache
    }

    /// Get the piston cache
    ///
    /// Manages piston block entities and player collisions.
    pub fn piston_cache(&self) -> &RwLock<PistonCache> {
        &self.piston_cache
    }

    /// Get the item frame cache
    ///
    /// Manages item frame entities by block position.
    /// Item frames are entities in Java but block entities in Bedrock.
    pub fn item_frame_cache(&self) -> &RwLock<ItemFrameCache> {
        &self.item_frame_cache
    }

    /// Get the lodestone cache
    ///
    /// Manages lodestone compass tracking positions.
    pub fn lodestone_cache(&self) -> &RwLock<LodestoneCache> {
        &self.lodestone_cache
    }

    /// Get the block entity cache
    pub fn block_entity_cache(&self) -> &RwLock<BlockEntityCache> {
        &self.block_entity_cache
    }

    /// Check if there's a pending book edit and try to send it
    ///
    /// Based on Java's `getBookEditCache().checkForSend()` pattern.
    /// This should be called from various places (move, equipment change, inventory transaction).
    pub fn check_book_edit_for_send(&self) {
        use super::cache::PendingBookEdit;

        let pending = {
            let mut cache = self.book_edit_cache.write();
            cache.try_take_packet()
        };

        if let Some(PendingBookEdit { slot, pages, title }) = pending {
            self.send_edit_book(slot, pages, title);
        }
    }

    /// Get the item mappings for translating between Java and Bedrock items
    ///
    /// Based on Java's `getItemMappings()` method.
    pub fn item_mappings(&self) -> &crate::translator::item::ItemMappings {
        self.item_mappings
            .get(&self.protocol_version())
            .or_else(|| {
                self.item_mappings
                    .get(&crate::registry::DEFAULT_BEDROCK_PROTOCOL)
            })
            .or_else(|| self.item_mappings.values().next())
            .expect("item mappings must be populated before creating a session")
    }

    /// Get the block mappings for translating between Java and Bedrock blocks
    ///
    /// Based on Java's `getBlockMappings()` method.
    /// Returns the BlockMappings for the client's protocol version.
    pub fn block_mappings(&self) -> Option<crate::registry::BlockMappings> {
        use crate::registry::BlockRegistries;
        BlockRegistries::get_mappings(self.protocol_version())
            .or_else(|| BlockRegistries::get_default_mappings())
    }

    /// Get the Bedrock block for a Java block state ID
    ///
    /// Convenience method for `block_mappings().get_bedrock_block(java_id)`.
    pub fn get_bedrock_block(&self, java_block_state: i32) -> crate::registry::BedrockBlock {
        self.block_mappings()
            .map(|m| m.get_bedrock_block(java_block_state).clone())
            .unwrap_or_default()
    }

    /// Get the player entity for this session
    ///
    /// Based on Java's `getPlayerEntity()` method.
    /// The player entity has Geyser ID 1 and represents the Bedrock client's player.
    pub fn player_entity(&self) -> &SessionPlayerEntity {
        &self.player_entity
    }

    /// Get the player's current eye height, based on their pose.
    ///
    /// Ported from: `GeyserSession.getEyeHeight()`. Java caches the player's `Pose` on the
    /// session and derives eye height from that cached enum; this crate has no such cache, so
    /// eye height is instead computed directly from the same underlying entity flags Java's
    /// pose-setting logic derives `Pose` from (sneaking/swimming-or-gliding/sleeping).
    ///
    /// Java's `Pose.SPIN_ATTACK` (trident Riptide spin attack) is not covered - this crate does
    /// not yet track that transient player state, and a player mid-spin-attack cannot initiate
    /// block breaking in the first place, so the omission has no observable effect here.
    pub fn eye_height(&self) -> f32 {
        let base = self.player_entity.base();
        if base.get_flag(EntityFlag::Sneaking) {
            1.27
        } else if base.get_flag(EntityFlag::Swimming) || base.get_flag(EntityFlag::Gliding) {
            0.4
        } else if base.get_flag(EntityFlag::Sleeping) {
            0.2
        } else {
            crate::entity::player::PLAYER_OFFSET
        }
    }

    /// Returns whether the session player's fishing bobber is currently cast.
    ///
    /// Ported from Java `GeyserSession.hasFishingRodCast()`; this is predicate state, not
    /// an inference from an arbitrary fishing-hook entity.
    pub fn has_fishing_rod_cast(&self) -> bool {
        self.has_fishing_rod_cast.load(Ordering::Acquire)
    }

    /// Updates fishing-bobber predicate state and refreshes the held stack exactly as Java
    /// does, because a `fishing_rod_cast` custom predicate can change its Bedrock runtime ID.
    fn set_fishing_rod_cast(&self, cast: bool) {
        self.has_fishing_rod_cast.store(cast, Ordering::Release);
        let held_slot = self.player_inventory.read().held_item_slot();
        if let Some(holder) = self.get_inventory(0) {
            holder.update_slot(self, PlayerInventory::HOTBAR_START + held_slot);
        }
    }

    /// Registers a local player's fishing hook and refreshes custom-item predicate state.
    pub fn add_local_fishing_hook(&self, java_entity_id: i32) {
        self.local_fishing_hook_ids.write().insert(java_entity_id);
        self.set_fishing_rod_cast(true);
    }

    /// Removes a locally owned hook. The predicate turns false only after the final owned hook
    /// disappears, matching the session state represented by Java's fishing hook entities.
    pub fn remove_local_fishing_hook(&self, java_entity_id: i32) {
        let mut hooks = self.local_fishing_hook_ids.write();
        if hooks.remove(&java_entity_id) && hooks.is_empty() {
            drop(hooks);
            self.set_fishing_rod_cast(false);
        }
    }

    /// Marks every locally-owned fishing hook as reeled in by the Bedrock client on its own,
    /// so it gets respawned under a fresh id if the Java server never confirms the retrieve.
    ///
    /// Ported from: the `BedrockInventoryTransactionTranslator#translate` `ITEM_USE` gate that
    /// calls `FishingHookEntity#markRetrievedByClient` (GeyserMC/Geyser@506f8b179, #6665).
    pub fn mark_fishing_hooks_retrieved_by_client(&self) {
        for java_entity_id in self.local_fishing_hook_ids.read().iter().copied() {
            if let Some(entity) = self.entity_cache().read().get_entity_by_java_id(java_entity_id) {
                entity.mark_retrieved_by_client();
            }
        }
    }

    /// Get the entity currently being spectated (via a server-sent `ClientboundSetCameraPacket`),
    /// or `None` if not spectating.
    ///
    /// Based on Java's `GeyserSession.getSpectatedEntity()`.
    pub fn spectated_entity(&self) -> Option<Arc<dyn Entity>> {
        self.spectated_entity.read().clone()
    }

    /// Set the entity currently being spectated (`None` to clear).
    ///
    /// Based on Java's `GeyserSession.setSpectatedEntity()`.
    pub fn set_spectated_entity(&self, entity: Option<Arc<dyn Entity>>) {
        *self.spectated_entity.write() = entity;
    }

    /// Get the current spectator camera view mode. Only meaningful while
    /// [`spectated_entity`](Self::spectated_entity) is `Some`.
    ///
    /// Based on Java's `GeyserSession.getSpectateMode()`.
    pub fn spectate_mode(&self) -> SpectateMode {
        *self.spectate_mode.read()
    }

    /// Set the current spectator camera view mode.
    ///
    /// Based on Java's `GeyserSession.setSpectateMode()`.
    pub fn set_spectate_mode(&self, mode: SpectateMode) {
        *self.spectate_mode.write() = mode;
    }

    /// Update the player entity metadata on the Bedrock client
    ///
    /// This sends a SetEntityDataPacket with any dirty metadata to the Bedrock client.
    /// Called after modifying player entity data like INTERACT_TEXT.
    pub fn update_player_metadata(&self) {
        self.player_entity.update_bedrock_metadata(self);
    }

    /// Send player entity data to the Bedrock client
    ///
    /// Ported from: Entity.updateBedrockMetadata() called in JavaPlayerPositionTranslator.java line 83
    ///
    /// Unlike `update_player_metadata()` which only sends dirty data, this method
    /// always sends the full entity data. Required during initial spawn to tell
    /// the Bedrock client about the player entity's flags/metadata so it can
    /// properly initialize the player and exit the loading screen.
    pub fn send_player_entity_data(&self) {
        use bedrock_protocol_rs::packet::SetEntityDataPacket;

        let player = self.player_entity();
        let geyser_id = player.geyser_id();

        // Build full entity data (not just dirty data)
        let metadata = player.base().build_entity_data();

        let packet = SetEntityDataPacket::new(geyser_id).with_metadata(metadata);

        self.send_packet(&packet);
        tracing::info!(
            "Sent SetEntityDataPacket for player entity (geyser_id={})",
            geyser_id
        );
    }

    /// Get the upstream (Bedrock client) session
    ///
    /// Based on Java's `getUpstream()` method
    pub fn upstream(&self) -> &RwLock<UpstreamSession> {
        &self.upstream
    }

    /// Get the client's address
    ///
    /// Based on Java's `return this.upstream.getAddress();`
    pub fn address(&self) -> SocketAddr {
        self.upstream.read().address()
    }

    /// Check if the upstream (Bedrock) connection is initialized
    ///
    /// Based on Java's `getUpstream().isInitialized()` method
    pub fn is_upstream_initialized(&self) -> bool {
        self.upstream.read().is_initialized()
    }

    /// Mark the upstream (Bedrock) connection as initialized
    ///
    /// Based on Java's `getUpstream().setInitialized()` method
    pub fn set_upstream_initialized(&self, initialized: bool) {
        self.upstream.write().set_initialized(initialized);
    }

    /// Send a raw packet to the Bedrock client
    ///
    /// Based on Java's `upstream.sendPacket(packet)`
    pub async fn send_upstream_packet_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        self.upstream.read().send_packet_raw(data).await
    }

    /// Send a raw packet immediately to the Bedrock client
    ///
    /// Based on Java's `upstream.sendPacketImmediately(packet)`
    pub async fn send_upstream_packet_immediately_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        self.upstream.read().send_packet_immediately_raw(data).await
    }

    /// Forcibly close the upstream connection
    ///
    /// Based on Java's `forciblyCloseUpstream()` method
    pub async fn forcibly_close_upstream(&self) {
        self.upstream.read().forcibly_close().await;
    }

    /// Get the downstream (Java server) session
    ///
    /// Based on Java's `getDownstream()` method
    /// Returns None if not yet connected to a Java server.
    pub fn downstream(&self) -> &RwLock<Option<DownstreamSession>> {
        &self.downstream
    }

    /// Check if connected to a Java server
    pub fn has_downstream(&self) -> bool {
        self.downstream.read().is_some()
    }

    /// Set the downstream session after connecting to Java server
    ///
    /// Based on Java's connectDownstream() which creates and assigns the downstream
    pub fn set_downstream(&self, downstream: DownstreamSession) {
        *self.downstream.write() = Some(downstream);
    }

    /// Clear the downstream session on disconnect
    pub fn clear_downstream(&self) {
        *self.downstream.write() = None;
    }

    /// Tick - called periodically for session updates
    ///
    /// Ported from: Java's GeyserSession.tick() method
    /// Called every Minecraft tick (default 20 TPS, 50ms per tick).
    pub fn tick(&self) {
        // Determine if game should update (not frozen, or has step ticks)
        let game_should_update = if self.ticking_frozen.load(Ordering::Acquire) {
            let step_ticks = self.step_ticks.load(Ordering::Acquire);
            if step_ticks <= 0 {
                false
            } else {
                // Decrement step ticks
                self.step_ticks.fetch_sub(1, Ordering::AcqRel);
                true
            }
        } else {
            true
        };

        // Tick piston arms (always, regardless of frozen state). Java's
        // PistonCache updates the PistonArm block entity each movement tick;
        // take a snapshot so network emission never holds the cache lock.
        let (active_pistons, final_pistons) = {
            let mut piston_cache = self.piston_cache.write();
            piston_cache.tick();
            let final_pistons = piston_cache.take_final_blocks_to_place();
            (piston_cache.active_pistons(), final_pistons)
        };
        for piston in &active_pistons {
            crate::translator::protocol::java::block_event::send_piston_block_entity(self, piston);
        }
        for piston in &final_pistons {
            crate::translator::protocol::java::block_event::place_final_piston_blocks(self, piston);
        }

        // Tick world border resize animation (always)
        self.world_border.tick();

        // Tick all tickable entities (draw_tick always, tick only if game_should_update)
        self.entity_cache()
            .read()
            .tick_entities(self, game_should_update);

        // Java's concrete client-vehicle entity ticks run once every session
        // game tick. The generic Rust spawn path stores the same component here.
        if game_should_update {
            if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
                vehicle.tick(self);
            }
        }

        // Keep the spectator camera tracking its target.
        //
        // Ported from: the `EntitySpectateHelper.tick(this);` call in Java's
        // `GeyserSession.tick()`, added by GeyserMC/Geyser@15559c6ad ("Add support for
        // spectating entities on Bedrock").
        crate::entity::spectate::EntitySpectateHelper::tick(self);

        // Tick arm animation
        if game_should_update {
            self.tick_arm_animation();
        }

        // Tick bundle cache
        let current_tick = self.ticks() as i64;
        self.bundle_cache.write().tick(current_tick);

        // Tick dialog manager (for timed dialogs)
        self.dialog_manager.write().tick();

        // Tick waypoint cache
        self.waypoint_cache.write().tick(self);

        // Expire Java item cooldown groups.
        self.world_cache.tick_cooldowns(self.ticks());

        // Flush all queued immediately packets (entity lerping, etc.)
        // Based on Java's: upstream.getSession().getPeer().sendPacketsImmediately(...)
        // Added in upstream commit 192c7551f for entity lerping
        self.flush_queued_immediately_packets();

        // Advance the fake attack cooldown indicator. Matches Java's placement: unconditional
        // (not gated on `game_should_update`), right before the tick counter increments.
        crate::util::cooldown_utils::tick_cooldown(self);

        // Increment tick counter
        self.increment_ticks();

        // Advance the day-time clock simulation (dayTimeTicks/partialTimeTick/clockRate) and
        // resync the Bedrock client's displayed time when it isn't ticking its own clock.
        // Ported from: the tail of `GeyserSession.tick()`, added in upstream commit ee8e3d5c0
        // (26.1) replacing the old unconditional `worldTicks++`.
        self.world_cache().tick_clock(self);
    }

    /// Update the ticking state (tick rate and frozen state)
    ///
    /// Based on Java's GeyserSession.updateTickingState() method.
    /// This is called when the server changes the tick rate or freezes ticking.
    pub fn update_ticking_state(&self, tick_rate: f32, frozen: bool) {
        // Clamp tick rate to valid range (1.0 to 10000.0)
        let tick_rate = tick_rate.clamp(1.0, 10000.0);
        *self.tick_rate.write() = tick_rate;
        self.ticking_frozen.store(frozen, Ordering::Release);
        tracing::debug!(
            "Updated ticking state: tick_rate={}, frozen={}",
            tick_rate,
            frozen
        );
    }

    /// Set the number of step ticks
    ///
    /// Based on Java's GeyserSession.setStepTicks() method.
    /// Step ticks are used when the game is frozen to allow stepping forward.
    pub fn set_step_ticks(&self, step_ticks: i32) {
        self.step_ticks.store(step_ticks, Ordering::Release);
        tracing::debug!("Set step ticks: {}", step_ticks);
    }

    /// Get the current tick rate
    pub fn tick_rate(&self) -> f32 {
        *self.tick_rate.read()
    }

    /// Get milliseconds per tick
    ///
    /// Based on Java's `getMillisecondsPerTick()` which returns 1000f / tickRate.
    /// Default is 50ms (1000 / 20 ticks per second).
    pub fn milliseconds_per_tick(&self) -> f32 {
        1000.0 / self.tick_rate()
    }

    /// Get attack speed for cooldown calculations
    ///
    /// Based on Java's `getAttackSpeed()`.
    /// Default is 4.0 attacks per second.
    pub fn attack_speed(&self) -> f64 {
        *self.attack_speed.read()
    }

    /// Set attack speed (called when player attributes are updated)
    ///
    /// Based on Java's `setAttackSpeed(double attackSpeed)`.
    pub fn set_attack_speed(&self, attack_speed: f64) {
        *self.attack_speed.write() = attack_speed;
    }

    /// Get last hit time (for cooldown tracking)
    ///
    /// Based on Java's `getLastHitTime()`.
    pub fn last_hit_time(&self) -> i64 {
        self.last_hit_time.load(Ordering::Acquire)
    }

    /// Set last hit time (for cooldown tracking)
    ///
    /// Based on Java's `setLastHitTime(long lastHitTime)`.
    pub fn set_last_hit_time(&self, time: i64) {
        self.last_hit_time.store(time, Ordering::Release);
    }

    /// Whether the attack cooldown indicator needs a clear/reset sent once it finishes.
    ///
    /// Based on Java's `isNeedAttackCooldownClear()`.
    pub fn need_attack_cooldown_clear(&self) -> bool {
        self.need_attack_cooldown_clear.load(Ordering::Acquire)
    }

    /// Based on Java's `setNeedAttackCooldownClear(boolean)`.
    pub fn set_need_attack_cooldown_clear(&self, value: bool) {
        self.need_attack_cooldown_clear.store(value, Ordering::Release);
    }

    /// Whether Geyser's integrated resource pack is active for this session.
    ///
    /// Based on Java's `integratedPackActive()`.
    pub fn integrated_pack_active(&self) -> bool {
        self.integrated_pack_active.load(Ordering::Acquire)
    }

    /// Based on Java's `integratedPackActive(boolean)`.
    pub fn set_integrated_pack_active(&self, value: bool) {
        self.integrated_pack_active.store(value, Ordering::Release);
    }

    /// Sends a key/value pair to the integrated resource pack's JSON UI, encoded as a `TIP`-type
    /// `TextPacket` the pack's client-side script parses.
    ///
    /// Ported from: `GeyserSession#sendJsonUIData`.
    pub fn send_json_ui_data(&self, key: &str, value: &str) {
        use bedrock_protocol_rs::packet::{TextPacket, TextType};

        let packet = TextPacket {
            text_type: TextType::Tip,
            needs_translation: false,
            source_name: String::new(),
            message: format!("geyseropt:{key}:{value}"),
            parameters: vec![],
            xuid: String::new(),
            platform_chat_id: String::new(),
            filtered_message: String::new(),
        };
        self.send_packet(&packet);
    }

    /// Check if ticking is frozen
    pub fn is_ticking_frozen(&self) -> bool {
        self.ticking_frozen.load(Ordering::Acquire)
    }

    /// Get the current step ticks count
    pub fn step_ticks(&self) -> i32 {
        self.step_ticks.load(Ordering::Acquire)
    }

    // ==================== Animation Timing ====================

    /// Get the current tick count
    ///
    /// Based on Java's GeyserSession.getTicks() method.
    /// Used for timing arm swing animations and rate limiting.
    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Acquire)
    }

    /// Increment the tick counter
    ///
    /// Called each game tick to advance the tick counter.
    pub fn increment_ticks(&self) {
        self.ticks.fetch_add(1, Ordering::AcqRel);
    }

    /// Get the Bedrock client's own tick counter (from the last `PlayerAuthInputPacket`).
    ///
    /// Based on Java's `GeyserSession.getClientTicks()`.
    pub fn client_ticks(&self) -> u64 {
        self.client_ticks.load(Ordering::Acquire)
    }

    /// Set the Bedrock client's own tick counter.
    ///
    /// Ported from: `BedrockPlayerAuthInputTranslator.translate()`'s
    /// `session.setClientTicks(packet.getTick())`.
    pub fn set_client_ticks(&self, ticks: u64) {
        self.client_ticks.store(ticks, Ordering::Release);
    }

    /// Get the tick when the player last hit air (missed swing)
    ///
    /// Based on Java's GeyserSession.getLastAirHitTick() method.
    pub fn last_air_hit_tick(&self) -> u64 {
        self.last_air_hit_tick.load(Ordering::Acquire)
    }

    /// Set the last air hit tick to the current tick
    ///
    /// Called when player performs a missed swing action.
    pub fn set_last_air_hit_tick(&self) {
        self.last_air_hit_tick
            .store(self.ticks(), Ordering::Release);
    }

    /// Get the arm animation ticks remaining
    ///
    /// Based on Java's GeyserSession.getArmAnimationTicks() method.
    /// Returns 0 if no arm animation is in progress.
    pub fn arm_animation_ticks(&self) -> u32 {
        self.arm_animation_ticks.load(Ordering::Acquire)
    }

    /// Activate arm animation ticking
    ///
    /// Based on Java's GeyserSession.activateArmAnimationTicking() method.
    /// Resets arm animation ticks to 0, preventing immediate re-swings.
    /// This prevents packet limiters from kicking players who swing rapidly.
    pub fn activate_arm_animation_ticking(&self) {
        self.arm_animation_ticks.store(0, Ordering::Release);
    }

    /// Tick arm animation
    ///
    /// Called each tick to restore arm animation capability.
    /// Increments arm_animation_ticks back towards allowing swings.
    pub fn tick_arm_animation(&self) {
        let current = self.arm_animation_ticks.load(Ordering::Acquire);
        if current < 3 {
            self.arm_animation_ticks
                .store(current + 1, Ordering::Release);
        }
    }

    /// Increment and return the block break sequence number
    ///
    /// Used for ServerboundPlayerActionPacket sequence field.
    /// Each block digging action should use an incrementing sequence.
    pub fn increment_block_break_sequence(&self) -> i32 {
        self.block_break_sequence.fetch_add(1, Ordering::AcqRel)
    }

    /// Send leave bed packet to Java server
    ///
    /// Sends ServerboundPlayerCommandPacket with LEAVE_BED action.
    /// Called when player wakes up from a bed.
    pub fn send_leave_bed(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let entity_id = self.player_entity().base().entity_id();

            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    PlayerState, ServerboundPlayerCommandPacket,
                };

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet =
                        ServerboundPlayerCommandPacket::new(entity_id, PlayerState::LeaveBed);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundPlayerCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send leave bed: {}", e);
                    } else {
                        tracing::debug!("Sent leave bed packet");
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send leave bed - not connected to Java server");
        }
    }

    // ==================== Form System ====================

    /// Get the next form ID and increment counter
    ///
    /// Based on Java's FormCache.addForm() which returns form ID.
    /// Form IDs are used to track form submissions and responses.
    pub fn next_form_id(&self) -> u32 {
        self.form_id_counter.fetch_add(1, Ordering::AcqRel)
    }

    /// Get the form cache
    pub fn form_cache(&self) -> &FormCache {
        &self.form_cache
    }

    /// Resend all queued forms
    ///
    /// Based on Java's FormCache.resendAllForms().
    /// Called after player initialization (Bedrock 1.18+ workaround) to ensure
    /// forms are properly displayed after the client finishes loading.
    pub fn resend_all_forms(&self) {
        use bedrock_protocol_rs::packet::ModalFormRequestPacket;

        let forms_to_resend = self.form_cache.get_forms_to_resend();
        for (form_id, form_json) in forms_to_resend {
            let packet = ModalFormRequestPacket::new(form_id, form_json);
            self.send_packet(&packet);
            self.form_cache.mark_sent(form_id);
        }
    }

    /// Close all open forms
    ///
    /// Based on Java's FormCache.closeForms() updated in 15a7df7ea.
    /// Copies forms, clears the cache, sends close packet, then handles
    /// each form's response with empty data (cancelled).
    pub fn close_forms(&self) {
        use bedrock_protocol_rs::packet::ClientboundCloseFormPacket;

        if !self.form_cache.has_form_open() {
            return;
        }

        // Drain all forms - handles them with cancelled response
        // This copies forms out and clears the cache atomically
        self.form_cache.close_all_forms();

        // Send close packet to client
        let close_packet = ClientboundCloseFormPacket::new();
        self.send_packet(&close_packet);
    }

    /// Send a simple form (list of buttons) to the client
    ///
    /// Based on Java's GeyserSession.sendForm() method.
    /// The form_data should be valid JSON describing a simple form.
    /// Returns the form ID that can be used to track the response.
    pub fn send_simple_form(&self, title: &str, content: &str, buttons: &[FormButton]) -> u32 {
        self.send_simple_form_with_handler(title, content, buttons, None)
    }

    /// Send a simple form owned by a Java dialog without closing that dialog first.
    pub fn send_dialog_simple_form(
        &self,
        title: &str,
        content: &str,
        buttons: &[FormButton],
    ) -> u32 {
        self.do_send_simple_form(title, content, buttons, None, true)
    }

    /// Send a simple form with a response handler callback
    ///
    /// The handler will be called when the user responds to the form.
    /// Returns the form ID.
    pub fn send_simple_form_with_handler(
        &self,
        title: &str,
        content: &str,
        buttons: &[FormButton],
        handler: Option<super::cache::FormResponseHandler>,
    ) -> u32 {
        self.do_send_simple_form(title, content, buttons, handler, false)
    }

    fn do_send_simple_form(
        &self,
        title: &str,
        content: &str,
        buttons: &[FormButton],
        handler: Option<super::cache::FormResponseHandler>,
        dialog_form: bool,
    ) -> u32 {
        use super::cache::FormType;

        self.prepare_form_send(dialog_form);

        // Build buttons JSON
        let buttons_json: Vec<String> = buttons
            .iter()
            .map(|b| {
                if let Some(ref image) = b.image {
                    format!(
                        r#"{{"text":"{}","image":{{"type":"{}","data":"{}"}}}}"#,
                        escape_json(&b.text),
                        image.image_type,
                        escape_json(&image.data)
                    )
                } else {
                    format!(r#"{{"text":"{}"}}"#, escape_json(&b.text))
                }
            })
            .collect();

        let form_data = format!(
            r#"{{"type":"form","title":"{}","content":"{}","buttons":[{}]}}"#,
            escape_json(title),
            escape_json(content),
            buttons_json.join(",")
        );

        // Add to form cache with JSON data for potential resending
        let form_id =
            self.form_cache
                .add_form_with_data(FormType::Simple, Some(form_data.clone()), handler);
        self.set_current_form_id(Some(form_id));

        self.finish_form_send();

        form_id
    }

    /// Send a raw form with custom JSON data
    ///
    /// For more control over form content. Returns the form ID.
    pub fn send_form_raw(&self, form_json: String) -> u32 {
        self.send_form_raw_with_handler(form_json, None)
    }

    /// Send a raw form with custom JSON data and a response handler
    ///
    /// For more control over form content. Returns the form ID.
    pub fn send_form_raw_with_handler(
        &self,
        form_json: String,
        handler: Option<super::cache::FormResponseHandler>,
    ) -> u32 {
        use super::cache::FormType;

        self.prepare_form_send(false);

        // Add to form cache with JSON data for potential resending
        // Use Custom type as a generic type for raw forms
        let form_id =
            self.form_cache
                .add_form_with_data(FormType::Custom, Some(form_json.clone()), handler);
        self.set_current_form_id(Some(form_id));

        self.finish_form_send();

        form_id
    }

    /// Send a custom form with input elements
    ///
    /// Custom forms can have labels, toggles, sliders, dropdowns, and text inputs.
    /// Based on Java's GeyserSession.sendForm() with CustomForm.
    /// Returns the form ID.
    pub fn send_custom_form(&self, title: &str, elements: &[CustomFormElement]) -> u32 {
        self.send_custom_form_with_handler(title, elements, None)
    }

    /// Send a custom form owned by a Java dialog without closing that dialog first.
    pub fn send_dialog_custom_form(&self, title: &str, elements: &[CustomFormElement]) -> u32 {
        self.do_send_custom_form(title, elements, None, true)
    }

    /// Send a custom form with a response handler callback
    ///
    /// The handler will be called when the user responds to the form.
    /// Returns the form ID.
    pub fn send_custom_form_with_handler(
        &self,
        title: &str,
        elements: &[CustomFormElement],
        handler: Option<super::cache::FormResponseHandler>,
    ) -> u32 {
        self.do_send_custom_form(title, elements, handler, false)
    }

    fn do_send_custom_form(
        &self,
        title: &str,
        elements: &[CustomFormElement],
        handler: Option<super::cache::FormResponseHandler>,
        dialog_form: bool,
    ) -> u32 {
        self.prepare_form_send(dialog_form);

        let (form_id, _form_data) = self.build_and_register_custom_form(title, elements, handler);
        self.finish_form_send();

        form_id
    }

    /// Build a custom form's JSON payload and register it in the form cache,
    /// without sending a `ModalFormRequestPacket`.
    ///
    /// Split out of `send_custom_form_with_handler` so callers that reply via a
    /// different packet (e.g. `BedrockServerSettingsRequestTranslator`, which
    /// replies with `ServerSettingsResponsePacket` per
    /// `SettingsUtils.buildForm()` / `BedrockServerSettingsRequestTranslator.java`)
    /// can register the form without triggering the generic
    /// `ModalFormRequestPacket` send path.
    /// Returns `(form_id, form_data_json)`.
    pub fn build_and_register_custom_form(
        &self,
        title: &str,
        elements: &[CustomFormElement],
        handler: Option<super::cache::FormResponseHandler>,
    ) -> (u32, String) {
        use super::cache::FormType;

        // Build content array JSON
        let content_json: Vec<String> = elements
            .iter()
            .map(|e| match e {
                CustomFormElement::Label { text } => {
                    format!(r#"{{"type":"label","text":"{}"}}"#, escape_json(text))
                }
                CustomFormElement::Toggle { text, default } => {
                    format!(
                        r#"{{"type":"toggle","text":"{}","default":{}}}"#,
                        escape_json(text),
                        default
                    )
                }
                CustomFormElement::Input { text, placeholder, default } => {
                    format!(
                        r#"{{"type":"input","text":"{}","placeholder":"{}","default":"{}"}}"#,
                        escape_json(text),
                        escape_json(placeholder),
                        escape_json(default)
                    )
                }
                CustomFormElement::Slider { text, min, max, step, default } => {
                    format!(
                        r#"{{"type":"slider","text":"{}","min":{},"max":{},"step":{},"default":{}}}"#,
                        escape_json(text),
                        min,
                        max,
                        step,
                        default
                    )
                }
                CustomFormElement::Dropdown { text, options, default } => {
                    let options_json: Vec<String> = options
                        .iter()
                        .map(|o| format!(r#""{}""#, escape_json(o)))
                        .collect();
                    format!(
                        r#"{{"type":"dropdown","text":"{}","options":[{}],"default":{}}}"#,
                        escape_json(text),
                        options_json.join(","),
                        default
                    )
                }
            })
            .collect();

        let form_data = format!(
            r#"{{"type":"custom_form","title":"{}","content":[{}]}}"#,
            escape_json(title),
            content_json.join(",")
        );

        // Add to form cache with JSON data for potential resending
        let form_id =
            self.form_cache
                .add_form_with_data(FormType::Custom, Some(form_data.clone()), handler);
        self.set_current_form_id(Some(form_id));

        (form_id, form_data)
    }

    /// Send a modal (yes/no) form to the client
    ///
    /// Modal forms have exactly two buttons and are typically used for confirmations.
    /// Based on Java's GeyserSession.sendForm() with ModalForm.
    /// Returns the form ID.
    pub fn send_modal_form(&self, title: &str, content: &str, button1: &str, button2: &str) -> u32 {
        self.send_modal_form_with_handler(title, content, button1, button2, None)
    }

    /// Send a modal form owned by a Java dialog without closing that dialog first.
    pub fn send_dialog_modal_form(
        &self,
        title: &str,
        content: &str,
        button1: &str,
        button2: &str,
    ) -> u32 {
        self.do_send_modal_form(title, content, button1, button2, None, true)
    }

    /// Send a modal form with a response handler callback
    ///
    /// The handler will be called when the user responds to the form.
    /// Returns the form ID.
    pub fn send_modal_form_with_handler(
        &self,
        title: &str,
        content: &str,
        button1: &str,
        button2: &str,
        handler: Option<super::cache::FormResponseHandler>,
    ) -> u32 {
        self.do_send_modal_form(title, content, button1, button2, handler, false)
    }

    fn do_send_modal_form(
        &self,
        title: &str,
        content: &str,
        button1: &str,
        button2: &str,
        handler: Option<super::cache::FormResponseHandler>,
        dialog_form: bool,
    ) -> u32 {
        use super::cache::FormType;

        self.prepare_form_send(dialog_form);

        // Build modal form JSON
        let form_data = format!(
            r#"{{"type":"modal","title":"{}","content":"{}","button1":"{}","button2":"{}"}}"#,
            escape_json(title),
            escape_json(content),
            escape_json(button1),
            escape_json(button2)
        );

        // Add to form cache with JSON data for potential resending
        let form_id =
            self.form_cache
                .add_form_with_data(FormType::Modal, Some(form_data.clone()), handler);
        self.set_current_form_id(Some(form_id));

        self.finish_form_send();

        form_id
    }

    /// Shared `doSendForm` lifecycle for ordinary forms and dialog-owned forms.
    fn prepare_form_send(&self, dialog_form: bool) {
        // Check if we're in the config stage, if so, prepare the client for forms.
        //
        // Ported from: GeyserSession.java's `sendForm()` (only reached via the non-dialog path,
        // matching `sendDialogForm()` skipping both this check and `dialogManager.close()`).
        if should_prepare_configuration_form(dialog_form, self.is_downstream_in_configuration_phase()) {
            self.prepare_for_configuration_form();
        }
        if !dialog_form {
            self.close_dialog();
        }
        if self.form_cache.has_form_open() {
            self.close_form();
        }
    }

    /// Whether the downstream Java connection is still in the pre-play `CONFIGURATION`
    /// protocol state (forms can be sent to Bedrock before the player has spawned).
    fn is_downstream_in_configuration_phase(&self) -> bool {
        use geyserite_protocol_java::ProtocolState;

        self.downstream
            .read()
            .as_ref()
            .is_some_and(|ds| ds.state_sync() == ProtocolState::Configuration)
    }

    /// Ported from: `GeyserSession.prepareForConfigurationForm()`.
    ///
    /// Ensures the client has received `StartGame` (forms cannot be shown to a client that
    /// hasn't loaded a world yet) and freezes the day/time clock while the form is open, since
    /// time won't progress correctly server-side until the player actually spawns.
    fn prepare_for_configuration_form(&self) {
        if !self.sent_spawn_packet() {
            self.connect();
        }
        self.world_cache().reset_time_parameters(self);
    }

    /// Close any open inventory, then show cached forms only once Bedrock is ready.
    fn finish_form_send(&self) {
        let open_java_id = {
            let open = self.open_inventory();
            open.as_ref().map(|holder| {
                crate::util::inventory_utils::send_java_container_close(self, holder);
                holder.java_id()
            })
        };

        if let Some(java_id) = open_java_id {
            crate::util::inventory_utils::close_inventory(self, java_id, true);
        }

        if can_send_cached_forms(self.is_closing_inventory(), self.is_upstream_initialized()) {
            self.resend_all_forms();
        }
    }

    // ==================== Lodestone Cache ====================

    /// Get a lodestone position by tracking ID
    ///
    /// Based on Java's LodestoneCache.getPos() method.
    /// Returns None if the tracking ID is not found.
    /// The entry is removed from the cache after retrieval.
    pub fn get_lodestone_position(&self, tracking_id: i32) -> Option<super::cache::LodestonePos> {
        self.lodestone_cache.write().get_pos(tracking_id)
    }

    /// Store a lodestone position and return its tracking ID
    ///
    /// Based on Java's LodestoneCache.store() method.
    /// Called when translating lodestone compass item data.
    /// Returns the tracking ID assigned to this position.
    pub fn store_lodestone_position(&self, x: i32, y: i32, z: i32, dimension: &str) -> i32 {
        self.lodestone_cache.write().store(x, y, z, dimension)
    }

    /// Cache a lodestone from an inventory item
    ///
    /// Based on Java's LodestoneCache.cacheInventoryItem() method.
    /// This minimizes Bedrock's "pop-in" effect by reusing existing tracking IDs.
    /// Returns the tracking ID assigned to this position.
    pub fn cache_lodestone_inventory_item(
        &self,
        item_net_id: i32,
        x: i32,
        y: i32,
        z: i32,
        dimension: &str,
    ) -> i32 {
        self.lodestone_cache
            .write()
            .cache_inventory_item(item_net_id, x, y, z, dimension)
    }

    /// Remove an item from the lodestone cache
    ///
    /// Called when an item is removed from inventory.
    pub fn remove_lodestone_item(&self, item_net_id: i32) {
        self.lodestone_cache.write().remove_item(item_net_id);
    }

    /// Send a lodestone position update to the Bedrock client
    ///
    /// Sends PositionTrackingDBServerBroadcastPacket with UPDATE action.
    /// Based on Java's BedrockPositionTrackingDBClientRequestTranslator.
    pub fn send_lodestone_update(&self, tracking_id: i32, pos: &super::cache::LodestonePos) {
        use bedrock_protocol_rs::packet::PositionTrackingDBServerBroadcastPacket;

        // Convert Java dimension to Bedrock dimension ID
        let bedrock_dim = crate::util::dimension::java_to_bedrock(&pos.dimension);

        // Build the NBT tag with position data
        let tag = PositionTrackingDBServerBroadcastPacket::build_position_tag(
            tracking_id,
            bedrock_dim,
            pos.x,
            pos.y,
            pos.z,
        );

        let packet = PositionTrackingDBServerBroadcastPacket::new_update(tracking_id, tag);
        self.send_packet(&packet);

        tracing::debug!(
            "Sent lodestone update: id={}, pos=({}, {}, {}) in {} (bedrock_dim={})",
            tracking_id,
            pos.x,
            pos.y,
            pos.z,
            pos.dimension,
            bedrock_dim
        );
    }

    /// Send a lodestone not found response to the Bedrock client
    ///
    /// Sends PositionTrackingDBServerBroadcastPacket with NOT_FOUND action.
    /// Based on Java's BedrockPositionTrackingDBClientRequestTranslator.
    pub fn send_lodestone_not_found(&self, tracking_id: i32) {
        use bedrock_protocol_rs::packet::PositionTrackingDBServerBroadcastPacket;

        let packet = PositionTrackingDBServerBroadcastPacket::new_not_found(tracking_id);
        self.send_packet(&packet);

        tracing::debug!("Sent lodestone not found: id={}", tracking_id);
    }

    // ==================== Recipe Book ====================

    /// Send recipe book change settings to the Java server
    ///
    /// Based on Java's ServerboundRecipeBookChangeSettingsPacket.
    /// Sent when the player opens/closes the recipe book or toggles filtering.
    pub fn send_recipe_book_change_settings(&self, book_open: bool, filter_active: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundRecipeBookChangeSettingsPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundRecipeBookChangeSettingsPacket::crafting(
                        book_open,
                        filter_active,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundRecipeBookChangeSettingsPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send recipe book settings: {}", e);
                    } else {
                        tracing::debug!(
                            "Sent recipe book settings: book_open={}, filter_active={}",
                            book_open,
                            filter_active
                        );
                    }
                }
            });
        }
    }

    /// Send a message to the Bedrock client (player)
    ///
    /// Based on Java's GeyserSession.sendMessage() method.
    pub fn send_message(&self, message: &str) {
        use bedrock_protocol_rs::packet::{TextPacket, TextType};

        let packet = TextPacket {
            text_type: TextType::System,
            needs_translation: false,
            source_name: String::new(),
            message: message.to_string(),
            parameters: Vec::new(),
            xuid: String::new(),
            platform_chat_id: String::new(),
            filtered_message: String::new(),
        };
        self.send_packet(&packet);
    }

    /// Send a chat message to the Java server
    ///
    /// Based on Java's GeyserSession.sendChat() method.
    pub fn send_chat(&self, message: &str) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let message = message.to_string();
            tokio::spawn(async move {
                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    drop(client_guard);
                    // Chat content is arbitrary player input; retain only its size.
                    log_sent_chat_message(message.len());
                }
            });
        } else {
            tracing::warn!("Cannot send chat - not connected to Java server");
        }
    }

    /// Send a command to the Java server
    ///
    /// Based on Java's GeyserSession.sendCommand() method.
    pub fn send_command(&self, command: &str) {
        if crate::translator::text::is_too_long(command, self) {
            return;
        }

        // Standalone commands are resolved here so TextPacket, CommandRequestPacket, dialogs,
        // and internal callers all receive Java's shared `sendCommand` behavior.
        if command.split_whitespace().next().is_some_and(|root| {
            root.eq_ignore_ascii_case(crate::command::geyser_command::DEFAULT_ROOT_COMMAND)
        }) {
            let registry = crate::command::CommandRegistry::new();
            crate::translator::protocol::bedrock::command_request::run_geyser_command(
                &registry, self, command,
            );
            return;
        }

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            if ds.send_command(command.to_string()).is_err() {
                log_command_delivery(command.len(), false);
            } else {
                log_command_delivery(command.len(), true);
            }
        } else {
            tracing::warn!("Cannot send command - not connected to Java server");
        }
    }

    /// Send a custom click action to the Java server
    ///
    /// Added in 1.21.6 for dialog system support. Sends a custom action identifier
    /// along with optional NBT payload data to the server.
    pub fn send_custom_click_action(&self, id: &str, payload: Option<Vec<u8>>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            let id = id.to_string();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomClickActionPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomClickActionPacket::new(id.clone(), payload);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundCustomClickActionPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::warn!("Failed to send custom click action: {}", e);
                    } else {
                        tracing::debug!("Sent custom click action: {}", id);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send custom click action - not connected to Java server");
        }
    }

    /// Send a respawn request to the Java server
    ///
    /// Called when the Bedrock client clicks respawn or finishes watching credits.
    /// Based on Java's ServerboundClientCommandPacket with ClientCommand.RESPAWN.
    pub fn send_respawn_request(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    ClientCommand, ServerboundClientCommandPacket,
                };

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundClientCommandPacket::new(ClientCommand::PerformRespawn);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundClientCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send respawn request: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send respawn - not connected to Java server");
        }
    }

    /// Send an arm swing animation to the Java server
    ///
    /// Based on Java's ServerboundSwingPacket with Hand.MAIN_HAND.
    pub fn send_arm_swing(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundSwingPacket};

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSwingPacket::new(Hand::MainHand);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSwingPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send arm swing: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send arm swing - not connected to Java server");
        }
    }

    /// Send a cookie response to the Java server
    ///
    /// Based on Java's ServerboundCookieResponsePacket.
    pub fn send_cookie_response(&self, key: String, payload: Option<Vec<u8>>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundCookieResponsePacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCookieResponsePacket::new(key.clone(), payload);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundCookieResponsePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send cookie response for '{}': {}", key, e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send cookie response - not connected to Java server");
        }
    }

    /// Send teleport confirmation to the Java server
    ///
    /// Based on Java's ServerboundAcceptTeleportationPacket.
    pub fn send_teleport_confirmation(&self, teleport_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundAcceptTeleportationPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundAcceptTeleportationPacket::new(teleport_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundAcceptTeleportationPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send teleport confirmation: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send teleport confirmation - not connected to Java server");
        }
    }

    /// Send teleport acceptance to the Java server (AcceptTeleportation only).
    ///
    /// Ported from: JavaPlayerPositionTranslator.acceptTeleport()
    ///
    /// Only sends AcceptTeleportation — NOT the MovePlayerPosRot echo.
    /// The Java server clears `awaitingTeleport` on AcceptTeleportation, then waits
    /// for the first movement packet to match `awaitingPositionFromClient` before
    /// entering normal movement processing. The Bedrock client's confirming movement
    /// (forwarded by confirm_teleport) serves as this position echo.
    ///
    /// This matches vanilla client behavior: AcceptTeleportation → movement at teleport pos.
    pub fn send_teleport_acceptance(
        &self,
        teleport_id: i32,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    ) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundAcceptTeleportationPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            // Send AcceptTeleportation
            let accept_packet = ServerboundAcceptTeleportationPacket::new(teleport_id);
            let mut buf = BytesMut::new();
            accept_packet.encode(&mut buf);
            let raw = RawPacket::new(
                ServerboundAcceptTeleportationPacket::PACKET_ID,
                buf.freeze(),
            );
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send AcceptTeleportation: {}", e);
                return;
            }

            tracing::debug!(
                "[TELEPORT] Accepted id={} pos=({:.2}, {:.2}, {:.2})",
                teleport_id,
                x,
                y,
                z
            );
        } else {
            tracing::warn!("Cannot send teleport acceptance - not connected to Java server");
        }
        // Drop the lock before sending position to avoid deadlock
        drop(downstream);

        // Send position echo immediately — Java Geyser sends BOTH AcceptTeleportation
        // AND MovePlayerPosRot at once. The server needs the position echo to properly
        // update lastGoodX/Y/Z and resume normal movement processing.
        // Ported from: JavaPlayerPositionTranslator.acceptTeleport() — onGround=false, horizontalCollision=false
        self.send_position_rotation(x, y, z, yaw, pitch, false);
        // Send ClientTickEnd after the echo to close the "tick" containing the echo.
        // This ensures the Paper server processes the echo as a complete tick before
        // receiving the first forwarded movement in a new tick. Without this, both the
        // echo and the first movement end up in the same server tick, which can cause
        // movement validation failures.
        self.send_client_tick_end();
    }

    /// Set a pending teleport that must be confirmed by the Bedrock client.
    ///
    /// Ported from: Java's `session.setUnconfirmedTeleport(new TeleportCache(...))`
    /// While a teleport is pending, all client movement is blocked (not forwarded to Java).
    pub fn set_unconfirmed_teleport(&self, cache: Option<TeleportCache>) {
        *self.unconfirmed_teleport.write() = cache;
    }

    /// Compute the Java f64 position for a Bedrock movement at the given eye-level position.
    ///
    /// Each Bedrock float is converted through its shortest decimal representation before
    /// becoming an f64. A direct cast preserves the f32's binary approximation instead and
    /// can leave the player fractionally inside a wall.
    ///
    /// `bedrock_eye_pos` is the Bedrock client's eye-level position (f32).
    /// `entity_offset` is the exact eye-to-feet offset sent by Bedrock.
    /// Returns (x, y, z) at Java feet level in f64.
    pub fn compute_java_position(
        &self,
        bedrock_eye_pos: (f32, f32, f32),
        entity_offset: f32,
    ) -> (f64, f64, f64) {
        let x = decimal_f32_as_f64(bedrock_eye_pos.0);
        let y = decimal_f32_as_f64(bedrock_eye_pos.1);
        let z = decimal_f32_as_f64(bedrock_eye_pos.2);
        let offset = decimal_f32_as_f64(entity_offset);
        (x, y - offset, z)
    }

    /// Check if there's a pending teleport. If so, try to confirm it with the given
    /// Bedrock client position. Returns true if movement should be BLOCKED.
    ///
    /// When the Bedrock client reaches the teleport position (within tolerance), this
    /// sends a MovePlayerPosRot at the EXACT teleport position to Java. This serves as
    /// the position echo that clears the server's `awaitingPositionFromClient`. The
    /// confirming movement is consumed (blocked) so the next Bedrock movement becomes
    /// the first "real" movement after teleport.
    ///
    /// Ported from: Java's `BedrockMovePlayerTranslator` check + `session.confirmTeleport()`
    pub fn confirm_teleport(&self, bedrock_pos: (f32, f32, f32)) -> bool {
        let mut teleport = self.unconfirmed_teleport.write();
        if let Some(ref mut cache) = *teleport {
            if cache.can_confirm(bedrock_pos) {
                // Position matches — teleport confirmed by Bedrock client.
                // The position echo was already sent immediately in send_teleport_acceptance(),
                // so we just clear the cache.
                let id = cache.teleport_confirm_id;

                tracing::info!(
                    "[TELEPORT] Confirmed id={} — client at ({:.2}, {:.2}, {:.2}) matches target",
                    id,
                    bedrock_pos.0,
                    bedrock_pos.1,
                    bedrock_pos.2,
                );

                // Clear the pending teleport
                *teleport = None;
                drop(teleport);

                return true; // Consume this movement — next one will be forwarded normally
            }

            // Position doesn't match yet — block movement
            if cache.unconfirmed_for == 0 {
                tracing::info!(
                    "[TELEPORT] Blocking movement — client at ({:.2}, {:.2}, {:.2}), teleport target ({:.2}, {:.2}, {:.2}), delta=({:.3}, {:.3}, {:.3})",
                    bedrock_pos.0, bedrock_pos.1, bedrock_pos.2,
                    cache.adjusted_position.0, cache.adjusted_position.1, cache.adjusted_position.2,
                    (bedrock_pos.0 - cache.adjusted_position.0).abs(),
                    (bedrock_pos.1 - cache.adjusted_position.1).abs(),
                    (bedrock_pos.2 - cache.adjusted_position.2).abs()
                );
            }
            if cache.increment_and_should_resend() {
                tracing::info!(
                    "[TELEPORT] Resending id={} to Bedrock — client still at ({:.2}, {:.2}, {:.2}), target ({:.2}, {:.2}, {:.2})",
                    cache.teleport_confirm_id,
                    bedrock_pos.0, bedrock_pos.1, bedrock_pos.2,
                    cache.adjusted_position.0, cache.adjusted_position.1, cache.adjusted_position.2
                );
                let pos = cache.adjusted_position;
                let pitch = cache.pitch;
                let yaw = cache.yaw;
                let velocity = cache.velocity;
                let teleport_type = cache.teleport_type;
                drop(teleport);
                self.resend_teleport_to_bedrock(pos, pitch, yaw);
                if teleport_type == TeleportType::KeepVelocity {
                    use bedrock_protocol_rs::packet::SetEntityMotionPacket;
                    use bedrock_protocol_rs::types::Vector3f;

                    self.send_packet(&SetEntityMotionPacket::new(
                        self.player_entity().geyser_id(),
                        Vector3f::new(velocity.0, velocity.1, velocity.2),
                    ));
                }
            }
            return true; // Block movement
        }
        false // No pending teleport — allow movement
    }

    /// Resend a teleport to the Bedrock client (when it hasn't confirmed yet)
    fn resend_teleport_to_bedrock(&self, pos: (f32, f32, f32), pitch: f32, yaw: f32) {
        use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket, TeleportationCause};
        use bedrock_protocol_rs::types::Vector3f;

        let entity = self.player_entity();
        let move_packet = MovePlayerPacket {
            runtime_entity_id: entity.geyser_id(),
            position: Vector3f::new(pos.0, pos.1, pos.2),
            rotation: Vector3f::new(pitch, yaw, yaw),
            mode: MoveMode::Teleport,
            on_ground: entity.base().is_on_ground(),
            riding_runtime_entity_id: 0,
            teleportation_cause: TeleportationCause::Unknown,
            entity_type: 0,
            tick: 0,
        };
        self.send_packet(&move_packet);
    }

    /// Send chunk batch received acknowledgement to the Java server
    ///
    /// Based on Java's ServerboundChunkBatchReceivedPacket.
    pub fn send_chunk_batch_received(&self, chunks_per_tick: f32) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundChunkBatchReceivedPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundChunkBatchReceivedPacket::new(chunks_per_tick);
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundChunkBatchReceivedPacket::PACKET_ID, buf.freeze());
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send chunk batch received: {}", e);
            }
        } else {
            tracing::warn!("Cannot send chunk batch received - not connected to Java server");
        }
    }

    /// Send player loaded acknowledgement to the Java server
    ///
    /// Based on Java's ServerboundPlayerLoadedPacket.
    /// This is an empty packet sent after respawn/dimension change to tell
    /// the server the client is ready for world data.
    pub fn send_player_loaded(&self) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundPlayerLoadedPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundPlayerLoadedPacket::new();
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundPlayerLoadedPacket::PACKET_ID, buf.freeze());
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send player loaded: {}", e);
            }
        } else {
            tracing::warn!("Cannot send player loaded - not connected to Java server");
        }
    }

    /// Send a player command to the Java server
    ///
    /// Based on Java's ServerboundPlayerCommandPacket.
    /// Used for sneaking, sprinting, leaving bed, etc.
    pub fn send_player_command(
        &self,
        action: geyserite_protocol_java::packets::serverbound::PlayerState,
    ) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundPlayerCommandPacket;

        let downstream = self.downstream.read();
        let entity_id = self.player_entity().entity_id();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundPlayerCommandPacket::new(entity_id, action);
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundPlayerCommandPacket::PACKET_ID, buf.freeze());
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send player command: {}", e);
            }
        } else {
            tracing::warn!("Cannot send player command - not connected to Java server");
        }
    }

    fn send_horse_jump(&self, strength: i32) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::{PlayerState, ServerboundPlayerCommandPacket};

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundPlayerCommandPacket::with_data(
                self.player_entity().entity_id(), PlayerState::StartHorseJump, strength,
            );
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundPlayerCommandPacket::PACKET_ID, buf.freeze());
            if let Err(error) = ds.send_packet(&raw) {
                tracing::error!(%error, "Failed to send horse jump");
            }
        }
    }

    /// Send start sprinting command
    pub fn send_player_command_start_sprinting(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StartSprinting);
    }

    /// Send stop sprinting command
    pub fn send_player_command_stop_sprinting(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StopSprinting);
    }

    /// Send start sneaking command
    pub fn send_player_command_start_sneaking(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StartSneaking);
    }

    /// Send stop sneaking command
    pub fn send_player_command_stop_sneaking(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StopSneaking);
    }

    /// Send start elytra flying command
    pub fn send_player_command_start_elytra(&self) {
        use geyserite_protocol_java::packets::serverbound::PlayerState;
        self.send_player_command(PlayerState::StartFlyingWithElytra);
    }

    /// Send player abilities packet with flying state
    pub fn send_player_abilities_flying(&self, flying: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerAbilitiesPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerAbilitiesPacket::new(flying);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundPlayerAbilitiesPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send player abilities: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send player abilities - not connected to Java server");
        }
    }

    /// Send a swing arm packet (attack animation)
    pub fn send_swing_arm(&self) {
        self.send_swing_hand(geyserite_protocol_java::packets::serverbound::Hand::MainHand);
    }

    /// Send a swing packet for the specified hand.
    ///
    /// Bedrock normally supplies the main-hand animation itself, but Java's entity
    /// interaction loop explicitly emits an off-hand swing after an off-hand
    /// `InteractionResult::Success`.
    pub fn send_swing_hand(&self, hand: geyserite_protocol_java::packets::serverbound::Hand) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSwingPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSwingPacket::new(hand);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSwingPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send swing: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send swing - not connected to Java server");
        }
    }

    /// Send a player action packet for block digging
    ///
    /// Based on Java's ServerboundPlayerActionPacket.
    /// Used for starting/canceling/finishing block digging.
    pub fn send_player_action(
        &self,
        status: geyserite_protocol_java::packets::serverbound::PlayerActionStatus,
        x: i32,
        y: i32,
        z: i32,
        face: geyserite_protocol_java::packets::serverbound::Direction,
        sequence: i32,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPlayerActionPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet =
                        ServerboundPlayerActionPacket::new(status, x, y, z, face, sequence);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundPlayerActionPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send player action: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send player action - not connected to Java server");
        }
    }

    /// Send an entity interact packet to the Java server
    ///
    /// Based on Java's ServerboundInteractPacket.
    ///
    /// Protocol 775 (26.1) removed the old `InteractAction` enum from
    /// `ServerboundInteractPacket` - it is now always a plain "interact" (attacking is a
    /// separate packet, see [`Self::send_entity_attack`]). This helper therefore no longer
    /// takes an action parameter.
    pub fn send_entity_interact(
        &self,
        entity_id: i32,
        hand: geyserite_protocol_java::packets::serverbound::Hand,
    ) {
        self.send_entity_interact_at(entity_id, hand, (0.0, 0.0, 0.0));
    }

    /// Send an entity interaction with the click position relative to the entity's
    /// Bedrock-space position.
    ///
    /// Ported from `BedrockInventoryTransactionTranslator.processEntityInteraction`.
    pub fn send_entity_interact_at(
        &self,
        entity_id: i32,
        hand: geyserite_protocol_java::packets::serverbound::Hand,
        location: (f64, f64, f64),
    ) {
        let downstream = self.downstream.read();
        let sneaking = self.sneaking.load(std::sync::atomic::Ordering::Acquire);
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundInteractPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundInteractPacket::interact_at(
                        entity_id, location.0, location.1, location.2, hand, sneaking,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundInteractPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send entity interact: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send entity interact - not connected to Java server");
        }
    }

    /// Send the ordered packet sequence produced by one Bedrock entity interaction.
    ///
    /// All packets are written while holding one downstream lock so the main-hand,
    /// off-hand, and optional off-hand swing order cannot be reordered by separately
    /// scheduled async tasks.
    pub fn send_entity_interaction_sequence(
        &self,
        entity_id: i32,
        location: (f64, f64, f64),
        hands: Vec<geyserite_protocol_java::packets::serverbound::Hand>,
        swing: Option<geyserite_protocol_java::packets::serverbound::Hand>,
    ) {
        let downstream = self.downstream.read();
        let sneaking = self.sneaking.load(std::sync::atomic::Ordering::Acquire);
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    ServerboundInteractPacket, ServerboundSwingPacket,
                };

                let mut client_guard = client.lock().await;
                if !client_guard.is_connected() {
                    return;
                }

                for hand in hands {
                    let packet = ServerboundInteractPacket::interact_at(
                        entity_id, location.0, location.1, location.2, hand, sneaking,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundInteractPacket::PACKET_ID, buf.freeze());
                    if let Err(error) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send entity interact: {}", error);
                    }
                }

                if let Some(hand) = swing {
                    let packet = ServerboundSwingPacket::new(hand);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSwingPacket::PACKET_ID, buf.freeze());
                    if let Err(error) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send interaction swing: {}", error);
                    }
                }
            });
        } else {
            tracing::warn!(
                "Cannot send entity interaction sequence - not connected to Java server"
            );
        }
    }

    /// Send Java's spectator action targeting an entity.
    ///
    /// Ported from the spectator branch of
    /// `BedrockInventoryTransactionTranslator`'s item-use-on-entity handling.
    pub fn send_spectator_entity_action(&self, entity_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSpectatorActionPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSpectatorActionPacket::new(Some(entity_id));
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSpectatorActionPacket::PACKET_ID, buf.freeze());
                    if let Err(error) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send spectator entity action: {}", error);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send spectator entity action - not connected to Java server");
        }
    }

    /// Send an entity attack packet to the Java server
    ///
    /// Based on Java's `ServerboundAttackPacket`, new in protocol 775 (26.1) - split out of the
    /// old `ServerboundInteractPacket`'s `ATTACK` action (see [`Self::send_entity_interact`]).
    pub fn send_entity_attack(&self, entity_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundAttackPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundAttackPacket::new(entity_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundAttackPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send entity attack: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send entity attack - not connected to Java server");
        }
    }

    /// Use an item in the player's hand
    ///
    /// Based on Java's GeyserSession.useItem() method.
    /// Sends ServerboundUseItemPacket for using items in air (eat food, throw ender pearl, etc.)
    pub fn use_item(&self, hand: geyserite_protocol_java::packets::serverbound::Hand) {
        use geyserite_protocol_java::packets::serverbound::Hand;

        if self.player_entity.base().get_flag(EntityFlag::UsingItem) {
            return;
        }

        // Using a different item stops shield blocking on Java.
        self.disable_blocking();

        let last_charged = self.last_charged_projectiles_time.load(Ordering::Acquire);
        if hand == Hand::MainHand && Self::current_time_millis().saturating_sub(last_charged) < 450
        {
            self.last_charged_projectiles_time
                .store(0, Ordering::Release);
            let held_slot = self.player_inventory.read().held_item_slot();
            if let Some(holder) = self.get_inventory(0) {
                holder.update_slot(self, PlayerInventory::HOTBAR_START + held_slot);
            }
            return;
        }

        // Get player's rotation for the packet
        let player = self.player_entity();
        let yaw = player.base().yaw();
        let pitch = player.base().pitch();

        // Get next prediction sequence
        let sequence = self.world_cache().next_prediction_sequence();

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundUseItemPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundUseItemPacket::new(hand, sequence, yaw, pitch);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundUseItemPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send use item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send use item - not connected to Java server");
        }
    }

    /// Release the currently using item (e.g., release bow, stop eating)
    ///
    /// Based on Java's GeyserSession.releaseItem() method.
    /// Sends ServerboundPlayerActionPacket with RELEASE_USE_ITEM action.
    pub fn release_item(&self) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    Direction, PlayerActionStatus, ServerboundPlayerActionPacket,
                };

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPlayerActionPacket::new(
                        PlayerActionStatus::ReleaseUseItem,
                        0,
                        0,
                        0,
                        Direction::Down,
                        0,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundPlayerActionPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send release item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send release item - not connected to Java server");
        }
    }

    /// Stop shield blocking and notify the Java server.
    ///
    /// Returns whether blocking was active, matching Geyser's `disableBlocking()`.
    fn disable_blocking(&self) -> bool {
        if !self.player_entity.base().get_flag(EntityFlag::Blocking) {
            return false;
        }

        self.release_item();
        self.player_entity
            .base()
            .set_flag(EntityFlag::Blocking, false);
        true
    }

    /// Try to activate a non-cooling-down shield in either hand.
    pub fn attempt_to_block(&self) -> bool {
        if self
            .player_entity
            .base()
            .get_flag(EntityFlag::InScaffolding)
        {
            return false;
        }

        let (main_hand, off_hand) = {
            let inventory = self.player_inventory.read();
            (
                inventory.item_in_hand().clone(),
                inventory.offhand().clone(),
            )
        };

        if self.is_shield(&main_hand) && !self.world_cache.has_cooldown(self, &main_hand) {
            self.use_item(geyserite_protocol_java::packets::serverbound::Hand::MainHand);
            self.player_entity
                .base()
                .set_flag(EntityFlag::Blocking, true);
            return true;
        }

        if self.is_shield(&off_hand) && !self.world_cache.has_cooldown(self, &off_hand) {
            self.use_item(geyserite_protocol_java::packets::serverbound::Hand::OffHand);
            self.player_entity
                .base()
                .set_flag(EntityFlag::Blocking, true);
            return true;
        }

        false
    }

    fn is_shield(&self, item: &crate::inventory::GeyserItemStack) -> bool {
        self.item_mappings()
            .get_mapping(item.java_id())
            .is_some_and(|mapping| mapping.java_identifier == "minecraft:shield")
    }

    fn current_time_millis() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis() as i64)
    }

    /// Use an item on a block (place block, interact with block)
    ///
    /// Based on Java's sending of ServerboundUseItemOnPacket.
    pub fn use_item_on(
        &self,
        hand: geyserite_protocol_java::packets::serverbound::Hand,
        x: i32,
        y: i32,
        z: i32,
        face: geyserite_protocol_java::packets::serverbound::Direction,
        cursor_x: f32,
        cursor_y: f32,
        cursor_z: f32,
    ) {
        tracing::info!(
            "[USE_ITEM_ON] at ({}, {}, {}) face={:?} hand={:?}",
            x,
            y,
            z,
            face,
            hand
        );
        let sequence = self.world_cache().next_prediction_sequence();

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundUseItemOnPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundUseItemOnPacket::new(
                        hand, x, y, z, face, cursor_x, cursor_y, cursor_z,
                        false, // inside_block
                        false, // world_border_hit
                        sequence,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundUseItemOnPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send use item on: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send use item on - not connected to Java server");
        }
    }

    /// Pick item from block (creative mode middle-click)
    ///
    /// Sends ServerboundPickItemFromBlockPacket to Java server.
    pub fn send_pick_item_from_block(&self, x: i32, y: i32, z: i32, include_data: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromBlockPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPickItemFromBlockPacket::new(x, y, z, include_data);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundPickItemFromBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send pick item from block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send pick item from block - not connected to Java server");
        }
    }

    /// Pick item from entity (creative mode middle-click on entity)
    ///
    /// Sends ServerboundPickItemFromEntityPacket to Java server.
    pub fn send_pick_item_from_entity(&self, entity_id: i32, include_data: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromEntityPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPickItemFromEntityPacket::new(entity_id, include_data);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundPickItemFromEntityPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send pick item from entity: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send pick item from entity - not connected to Java server");
        }
    }

    /// Send hotbar slot selection to the Java server
    ///
    /// Sends ServerboundSetCarriedItemPacket to Java server.
    pub fn send_set_carried_item(&self, slot: i16) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCarriedItemPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetCarriedItemPacket::new(slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSetCarriedItemPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send set carried item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set carried item - not connected to Java server");
        }
    }

    /// Send container close to the Java server
    ///
    /// Sends ServerboundContainerClosePacket to Java server.
    pub fn send_container_close(&self, container_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerClosePacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerClosePacket::new(container_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundContainerClosePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send container close: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send container close - not connected to Java server");
        }
    }

    /// Send a trade selection to the Java server
    ///
    /// Sent when the player selects a trade from a villager's trade list.
    /// Sends ServerboundSelectTradePacket to Java server.
    pub fn send_select_trade(&self, slot: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSelectTradePacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSelectTradePacket::new(slot);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSelectTradePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send select trade: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send select trade - not connected to Java server");
        }
    }

    /// Records that the player attacked, for the attack cooldown indicator ticked in
    /// `GeyserSession::tick`.
    ///
    /// Bedrock doesn't natively support attack cooldown, so we fake it by sending a
    /// subtitle/actionbar message (or integrated-pack JSON UI update) with a progress
    /// indicator, every tick, until the cooldown finishes.
    ///
    /// Ported from: `CooldownUtils.setCooldownHitTime`.
    pub fn send_attack_cooldown(&self) {
        crate::util::cooldown_utils::set_cooldown_hit_time(self);
    }

    /// Broadcast an emote to all other sessions
    ///
    /// Emotes are Bedrock-only - this sends the emote packet to all other
    /// connected Bedrock players so they can see the emote animation.
    ///
    /// Based on BedrockEmoteTranslator.playEmote from Java Geyser.
    pub fn broadcast_emote_to_others(
        &self,
        java_id: i32,
        xuid: &str,
        emote_id: &str,
        duration: i32,
    ) {
        use crate::Geyser;

        let source_uuid = {
            let uuid = self.uuid.read();
            *uuid
        };

        // Use the session manager to broadcast the emote
        let session_manager = Geyser::instance().session_manager();
        session_manager.broadcast_emote(source_uuid, java_id, xuid, emote_id, duration);
    }

    /// Send book edit to the Java server
    ///
    /// Sends ServerboundEditBookPacket to Java server.
    /// If `title` is Some, this signs the book. If None, just saves edits.
    pub fn send_edit_book(&self, slot: i32, pages: Vec<String>, title: Option<String>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundEditBookPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundEditBookPacket::new(slot, pages, title);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundEditBookPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send edit book: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send edit book - not connected to Java server");
        }
    }

    /// Send rename item packet to the Java server
    ///
    /// Used when renaming an item in an anvil. The server validates the rename
    /// and updates the result slot accordingly.
    ///
    /// # Arguments
    /// * `name` - The new name for the item (already validated/stripped)
    pub fn send_rename_item(&self, name: impl Into<String>) {
        let name = name.into();
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundRenameItemPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundRenameItemPacket::new(name);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundRenameItemPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send rename item: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send rename item - not connected to Java server");
        }
    }

    /// Send container button click to the Java server
    ///
    /// Used for enchantment selection, lectern page turns, etc.
    pub fn send_container_button_click(&self, container_id: i32, button_id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerButtonClickPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet =
                        ServerboundContainerButtonClickPacket::new(container_id, button_id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundContainerButtonClickPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send container button click: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send container button click - not connected to Java server");
        }
    }

    /// Send change game mode request to the Java server
    ///
    /// Requires operator permission level >= 2 on the server.
    pub fn send_change_game_mode(
        &self,
        mode: geyserite_protocol_java::packets::serverbound::GameMode,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundChangeGameModePacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundChangeGameModePacket::new(mode);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundChangeGameModePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send change game mode: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send change game mode - not connected to Java server");
        }
    }

    /// Send a player position+rotation update to the Java server
    ///
    /// Based on Java's ServerboundMovePlayerPosRotPacket.
    pub fn send_position_rotation(
        &self,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    ) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerPosRotPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet =
                ServerboundMovePlayerPosRotPacket::new(x, y, z, yaw, pitch, on_ground, false);
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundMovePlayerPosRotPacket::PACKET_ID, buf.freeze());
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send position rotation: {}", e);
            }
        } else {
            tracing::warn!("Cannot send position rotation - not connected to Java server");
        }
    }

    /// Send a client tick end marker to the Java server.
    ///
    /// Ported from: Java Geyser's BedrockPlayerAuthInputTranslator which sends
    /// ServerboundClientTickEndPacket after every movement. The comment says:
    /// "most modern anticheat will expect this to be in sync with the player
    /// movement packet." Without this, Paper may reject movements.
    pub fn send_client_tick_end(&self) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundClientTickEndPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundClientTickEndPacket::new();
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundClientTickEndPacket::PACKET_ID, buf.freeze());
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send client tick end: {}", e);
            }
        }
    }

    /// Send a status-only update to the Java server (no position, no rotation)
    ///
    /// Tells the server the player's on_ground state without changing position.
    pub fn send_status_only(&self, on_ground: bool) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerStatusOnlyPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundMovePlayerStatusOnlyPacket::new(on_ground, false);
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(
                ServerboundMovePlayerStatusOnlyPacket::PACKET_ID,
                buf.freeze(),
            );
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send status only: {}", e);
            }
        }
    }

    /// Send a player position update to the Java server (no rotation)
    ///
    /// Based on Java's ServerboundMovePlayerPosPacket.
    pub fn send_position(&self, x: f64, y: f64, z: f64, on_ground: bool) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerPosPacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let packet = ServerboundMovePlayerPosPacket::new(x, y, z, on_ground, false);
            let mut buf = BytesMut::new();
            packet.encode(&mut buf);
            let raw = RawPacket::new(ServerboundMovePlayerPosPacket::PACKET_ID, buf.freeze());
            if let Err(e) = ds.send_packet(&raw) {
                tracing::error!("Failed to send position: {}", e);
            }
        } else {
            tracing::warn!("Cannot send position - not connected to Java server");
        }
    }

    /// Send a player rotation update to the Java server (no position)
    ///
    /// Based on Java's ServerboundMovePlayerRotPacket.
    pub fn send_rotation(&self, yaw: f32, pitch: f32, on_ground: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundMovePlayerRotPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundMovePlayerRotPacket::new(yaw, pitch, on_ground, false);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundMovePlayerRotPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send rotation: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send rotation - not connected to Java server");
        }
    }

    /// Send a vehicle movement update to the Java server
    ///
    /// Sent when the player is riding a vehicle (boat, minecart, horse, etc.)
    /// to update the vehicle's position.
    pub fn send_vehicle_move(&self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundMoveVehiclePacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundMoveVehiclePacket::new(x, y, z, yaw, pitch, on_ground);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundMoveVehiclePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send vehicle move: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send vehicle move - not connected to Java server");
        }
    }

    // ==================== Upstream (Bedrock Client) Packet Sending ====================

    /// Send a packet to the Bedrock client
    ///
    /// This method uses the new packet types from bedrock-protocol-rs crate.
    /// Packets are queued to a channel and sent asynchronously by a dedicated
    /// background task, ensuring reliable delivery and proper ordering.
    pub fn send_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(&self, packet: &P) {
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;

        let packet_id = P::packet_id();

        // Get protocol version from upstream
        let protocol_version = self.upstream.read().protocol_version() as i32;

        // Serialize: VarInt packet ID + packet data
        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(packet_id);
        if let Err(e) = packet.serialize(&mut buf, protocol_version) {
            tracing::error!("Failed to serialize packet {}: {}", packet_id, e);
            return;
        }

        let data_len = buf.len();
        let packet_name = crate::network::handler::packet_ids::packet_name(packet_id);
        tracing::debug!(
            "[P→C] ID={} (0x{:02X}) Name={} Size={}",
            packet_id,
            packet_id,
            packet_name,
            data_len
        );

        let data = buf.freeze();

        // Capture packet if recording enabled
        #[cfg(feature = "packet-capture")]
        {
            if packet_id == 119 {
                tracing::info!(
                    "Attempting to capture AvailableEntityIdentifiers packet, recorder present: {}",
                    self.packet_recorder().is_some()
                );
            }
            if let Some(recorder) = self.packet_recorder() {
                let packet_name = crate::network::handler::packet_ids::packet_name(packet_id);
                recorder.record_bedrock_egress(
                    packet_id,
                    packet_name,
                    self.debug_session_state_label(),
                    &data,
                );
                if packet_id == 119 {
                    tracing::info!("Captured AvailableEntityIdentifiers packet to recorder");
                }
            }
        }

        // Queue to channel instead of spawning - background task handles async send
        let upstream = self.upstream.read();
        if let Err(_) = upstream.queue_send(data) {
            tracing::warn!(
                "[P→C] Failed to queue packet {} - send channel closed",
                packet_id
            );
        }
    }

    /// Send a packet immediately to the Bedrock client (alias for send_packet)
    ///
    /// In the current implementation, all sends are immediate via async tasks.
    pub fn send_packet_immediately<P: bedrock_protocol_rs::packet::VersionedPacket>(
        &self,
        packet: &P,
    ) {
        self.send_packet(packet);
    }

    /// Send a packet to the Bedrock client and wait for it to be sent
    ///
    /// This async method serializes and sends the packet, waiting for completion.
    /// Use this for critical packets where ordering matters (e.g., during login flow).
    pub async fn send_packet_async<P: bedrock_protocol_rs::packet::VersionedPacket>(
        &self,
        packet: &P,
    ) -> anyhow::Result<()> {
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;

        let packet_id = P::packet_id();

        // Get protocol version from upstream
        let protocol_version = self.upstream.read().protocol_version() as i32;

        // Serialize: VarInt packet ID + packet data
        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(packet_id);
        packet.serialize(&mut buf, protocol_version)?;

        let data_len = buf.len();
        tracing::debug!(
            "[BEDROCK -> CLIENT] Packet ID={} (0x{:02X}) DataLen={} (async)",
            packet_id,
            packet_id,
            data_len
        );

        let data = buf.freeze();

        // Capture packet if recording enabled
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.packet_recorder() {
            let packet_name = crate::network::handler::packet_ids::packet_name(packet_id);
            recorder.record_bedrock_egress(
                packet_id,
                packet_name,
                self.debug_session_state_label(),
                &data,
            );
        }

        // Get connection Arc while holding parking_lot lock briefly
        // NOTE: No outer lock needed - Connection handles concurrency internally
        let conn = {
            let upstream = self.upstream.read();
            upstream.connection()
        };

        if conn.is_closed() {
            return Ok(()); // Silently succeed if connection closed
        }
        conn.send_raw(data).await?;
        Ok(())
    }

    /// Enable compression on the upstream (Bedrock client) connection
    ///
    /// Must be called after sending NetworkSettings packet.
    /// Based on Java's setCompression() call after sending NetworkSettingsPacket.
    pub async fn enable_upstream_compression(&self, threshold: usize, level: u32) {
        // Get connection Arc while holding parking_lot lock briefly
        // NOTE: No outer lock needed - Connection handles concurrency internally
        let conn = {
            let upstream = self.upstream.read();
            upstream.connection()
        };
        conn.enable_compression(threshold, level).await;
    }

    /// Enable Bedrock AES-CTR batch encryption after the plaintext handshake packet.
    pub async fn enable_upstream_encryption(&self, key: [u8; 32]) -> anyhow::Result<()> {
        let conn = {
            let upstream = self.upstream.read();
            upstream.connection()
        };
        conn.enable_encryption(key).await?;
        Ok(())
    }

    /// Atomically sends the final plaintext handshake then enables Bedrock encryption.
    pub async fn send_handshake_and_enable_encryption(
        &self,
        packet: &bedrock_protocol_rs::packet::ServerToClientHandshakePacket,
        key: [u8; 32],
    ) -> anyhow::Result<()> {
        use bedrock_protocol_rs::packet::VersionedPacket;
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;
        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(bedrock_protocol_rs::packet::ServerToClientHandshakePacket::packet_id());
        packet.serialize(&mut buf, self.upstream.read().protocol_version() as i32)?;
        let data = buf.freeze();
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.packet_recorder() {
            let (packet_id, packet_name) = atomic_handshake_capture_metadata();
            recorder.record_bedrock_egress(packet_id, packet_name, self.debug_session_state_label(), &data);
        }
        let conn = self.upstream.read().connection();
        conn.send_raw_and_enable_encryption(data, key).await?;
        Ok(())
    }

    /// Send a filter text response to the Bedrock client
    ///
    /// Based on Java's Geyser filter text handling.
    /// Sends the text back with from_server=true to indicate approval.
    pub fn send_filter_text_response(&self, text: String) {
        use bedrock_protocol_rs::packet::FilterTextPacket;

        let packet = FilterTextPacket::response(text);
        self.send_packet(&packet);
    }

    /// Queue a packet to be sent after the StartGame packet
    ///
    /// Based on Java's UpstreamSession.queuePostStartGamePacket() method.
    /// Some packets must wait until after the client receives StartGame.
    pub fn queue_post_start_game_packet<P: bedrock_protocol_rs::packet::VersionedPacket>(
        &self,
        packet: &P,
    ) {
        // If StartGame has already been sent, just send immediately
        if self
            .sent_spawn_packet
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            tracing::info!(
                "[QUEUE] StartGame already sent, sending packet {} immediately",
                P::packet_id()
            );
            self.send_packet(packet);
        } else {
            // Serialize the packet WITH packet ID header (same as send_packet)
            use bedrock_protocol_rs::types::VarIntWrite;
            use bytes::BytesMut;

            let packet_id = P::packet_id();
            let protocol_version = self.protocol_version();

            // Serialize: VarInt packet ID + packet data.
            //
            // The packet header is an UNSIGNED VarInt, per
            // BedrockPacketCodec_v3.encodeHeader's `VarInts.writeUnsignedInt(buf, header)`.
            // Using the signed (zigzag) writer here doubled every packet ID, so
            // every post-StartGame packet reached the client under a different
            // packet's ID and failed to parse.
            let mut buf = BytesMut::new();
            buf.write_unsigned_var_int(packet_id);
            if let Err(e) = packet.serialize(&mut buf, protocol_version) {
                tracing::error!("[QUEUE] Failed to serialize post-start-game packet: {}", e);
                return;
            }

            tracing::info!(
                "[QUEUE] Queuing post-start-game packet: packet_id={} ({} bytes)",
                packet_id,
                buf.len()
            );

            // Queue in UpstreamSession
            let mut upstream = self.upstream.write();
            upstream.queue_post_start_game_packet(buf.to_vec());
        }
    }

    /// Send all queued post-start-game packets
    ///
    /// Based on Java's UpstreamSession.sendPostStartGamePackets() method.
    /// Called after StartGame packet is sent to flush the queue.
    pub fn send_post_start_game_packets(&self) {
        tracing::info!("[QUEUE] send_post_start_game_packets called");

        let upstream_conn = {
            let upstream = self.upstream.read();
            upstream.connection().clone()
        };

        // Take the queue and send packets
        let queue = {
            let mut upstream = self.upstream.write();
            upstream.take_post_start_game_queue()
        };

        if let Some(packets) = queue {
            if packets.is_empty() {
                tracing::info!("[QUEUE] No post-start-game packets to send (queue empty)");
                return;
            }

            tracing::info!("[QUEUE] Sending {} post-start-game packets", packets.len());

            // Send packets asynchronously
            // NOTE: No outer lock needed - Connection handles concurrency internally
            tokio::spawn(async move {
                if upstream_conn.is_closed() {
                    return;
                }

                for packet_data in packets {
                    if let Err(e) = upstream_conn
                        .send_raw(bytes::Bytes::from(packet_data))
                        .await
                    {
                        tracing::error!("Failed to send post-start-game packet: {}", e);
                    }
                }
            });
        }
    }

    // ==================== Recipe System ====================

    /// Get the last recipe network ID
    ///
    /// Based on Java's `getLastRecipeNetId().get()` method.
    pub fn last_recipe_net_id(&self) -> i32 {
        self.last_recipe_net_id.load(Ordering::Acquire)
    }

    /// Set the last recipe network ID
    ///
    /// Based on Java's `getLastRecipeNetId().set()` method.
    pub fn set_last_recipe_net_id(&self, net_id: i32) {
        self.last_recipe_net_id.store(net_id, Ordering::Release);
    }

    /// Whether the next update-recipes packet must reset and rebuild Bedrock's base recipes.
    pub fn clean_recipes_required(&self) -> bool {
        self.recipe_cache.clean_recipes_required()
    }

    pub fn set_clean_recipes_required(&self, required: bool) {
        self.recipe_cache.set_clean_recipes_required(required);
    }

    /// Atomically increment and return the next recipe network ID.
    ///
    /// Based on Java's `session.getLastRecipeNetId().incrementAndGet()`, used by
    /// `JavaContainerSetSlotTranslator` when synthesizing a recipe from live inventory contents.
    /// This is the *same* counter `last_recipe_net_id()`/`set_last_recipe_net_id()` expose
    /// (shared with `JavaRecipeBookAddTranslator`/`JavaUpdateRecipesTranslator`'s Rust ports) -
    /// not `RecipeCache::next_net_id()`, which is a separate, currently-unused counter.
    pub fn next_recipe_net_id(&self) -> i32 {
        self.last_recipe_net_id.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Return the next Bedrock item network ID, matching Java's `getAndIncrement()`.
    pub fn next_item_net_id(&self) -> i32 {
        self.item_net_id.fetch_add(1, Ordering::AcqRel)
    }

    /// Schedule a task 150ms from now, canceling (no-op'ing) any previously-scheduled
    /// container-output check.
    ///
    /// Ported from the cancel-then-reschedule pattern in
    /// `JavaContainerSetSlotTranslator.updateCraftingGrid`/`updateSmithingTableOutput`
    /// (`session.getContainerOutputFuture().cancel(false)` followed by
    /// `session.scheduleInEventLoop(..., 150, TimeUnit.MILLISECONDS)`). See
    /// `container_output_generation`'s doc comment for how the "cancel" effect is achieved here.
    pub fn schedule_container_output_check<F>(&self, task: F)
    where
        F: FnOnce(Arc<GeyserSession>) + Send + 'static,
    {
        let generation = self
            .container_output_generation
            .fetch_add(1, Ordering::AcqRel)
            + 1;
        self.schedule_in_event_loop(std::time::Duration::from_millis(150), move |session| {
            if session.container_output_generation.load(Ordering::Acquire) == generation {
                task(session);
            }
        });
    }

    /// Check if using old smithing table (pre-1.20 style)
    ///
    /// Based on Java's `isOldSmithingTable()` method.
    pub fn is_old_smithing_table(&self) -> bool {
        self.old_smithing_table.load(Ordering::Acquire)
    }

    /// Set whether using old smithing table
    ///
    /// Based on Java's `setOldSmithingTable()` method.
    pub fn set_old_smithing_table(&self, value: bool) {
        self.old_smithing_table.store(value, Ordering::Release);
    }

    // ==================== Experimental Features ====================

    /// Check if using experimental minecart logic
    ///
    /// Based on Java's experimental feature tracking.
    pub fn is_using_experimental_minecart_logic(&self) -> bool {
        self.using_experimental_minecart_logic
            .load(Ordering::Acquire)
    }

    /// Set whether using experimental minecart logic
    ///
    /// Based on Java's experimental feature tracking.
    pub fn set_using_experimental_minecart_logic(&self, using: bool) {
        self.using_experimental_minecart_logic
            .store(using, Ordering::Release);
    }

    // ==================== Commands System ====================

    /// Get the known commands list
    ///
    /// Returns a clone of the known command names (lowercase).
    /// Used for autocomplete and validation.
    pub fn known_commands(&self) -> Vec<String> {
        self.known_commands.read().clone()
    }

    /// Set the known commands list
    ///
    /// Stores the command names from the server's Brigadier tree.
    pub fn set_known_commands(&self, commands: Vec<String>) {
        *self.known_commands.write() = commands;
    }

    /// Get the restricted commands list
    ///
    /// Returns a clone of the restricted command names (lowercase).
    /// These commands require elevated permissions.
    pub fn restricted_commands(&self) -> Vec<String> {
        self.restricted_commands.read().clone()
    }

    /// Set the restricted commands list
    ///
    /// Stores the restricted command names from the server.
    pub fn set_restricted_commands(&self, commands: Vec<String>) {
        *self.restricted_commands.write() = commands;
    }

    /// Check if a command is known
    pub fn is_command_known(&self, command: &str) -> bool {
        let lower = command.to_lowercase();
        self.known_commands.read().iter().any(|c| c == &lower)
    }

    /// Check if a command is restricted
    pub fn is_command_restricted(&self, command: &str) -> bool {
        let lower = command.to_lowercase();
        self.restricted_commands.read().iter().any(|c| c == &lower)
    }

    // ==================== Form Management ====================

    /// Get the currently open form ID
    ///
    /// Returns None if no form is currently open.
    pub fn current_form_id(&self) -> Option<u32> {
        *self.current_form_id.read()
    }

    /// Set the currently open form ID
    ///
    /// Should be called when a form is sent to the client.
    pub fn set_current_form_id(&self, form_id: Option<u32>) {
        *self.current_form_id.write() = form_id;
    }

    /// Set the Floodgate form ID mapping
    ///
    /// Floodgate forms use a 2-byte ID format. This stores the original bytes
    /// so we can send them back in the response.
    pub fn set_floodgate_form_id(&self, form_id: u32, id_byte1: u8, id_byte2: u8) {
        *self.floodgate_form_id.write() = Some((form_id, id_byte1, id_byte2));
    }

    /// Get the Floodgate form ID mapping
    ///
    /// Returns (form_id, id_byte1, id_byte2) if a Floodgate form is open.
    pub fn get_floodgate_form_id(&self) -> Option<(u32, u8, u8)> {
        *self.floodgate_form_id.read()
    }

    /// Clear the Floodgate form ID mapping
    pub fn clear_floodgate_form_id(&self) {
        *self.floodgate_form_id.write() = None;
    }

    // ==================== Cookie System ====================

    /// Get a cookie value by key
    ///
    /// Based on Java's `getCookies().get()` method.
    pub fn get_cookie(&self, key: &str) -> Option<Vec<u8>> {
        self.cookies.read().get(key).cloned()
    }

    /// Store a cookie value
    ///
    /// Based on Java's `getCookies().put()` method.
    pub fn set_cookie(&self, key: String, value: Vec<u8>) {
        self.cookies.write().insert(key, value);
    }

    /// Get all cookies
    ///
    /// Based on Java's `getCookies()` method.
    pub fn cookies(&self) -> HashMap<String, Vec<u8>> {
        self.cookies.read().clone()
    }

    // ==================== Dialog System ====================

    /// Get the dialog manager for opening/closing server dialogs
    ///
    /// Based on Java's `getDialogManager()` method.
    pub fn dialog_manager(&self) -> parking_lot::RwLockWriteGuard<'_, DialogManager> {
        self.dialog_manager.write()
    }

    /// Open a dialog
    ///
    /// Based on Java's `getDialogManager().openDialog()` method.
    pub fn open_dialog(&self, dialog: super::cache::Dialog) {
        self.dialog_manager.write().open_dialog(dialog);
    }

    /// Send a network stack latency packet to the Bedrock client with a callback
    ///
    /// Based on Java's `sendNetworkLatencyStackPacket(long timestamp, boolean ensureEventLoop, Runnable runnable)`
    /// Added in upstream commit 531221321.
    ///
    /// This is used for both keep alive and ping packets. The callback is stored in the
    /// latency_ping_cache and executed when the client responds with a NetworkStackLatencyPacket.
    ///
    /// # Arguments
    /// * `timestamp` - The timestamp to send (also used as a unique identifier)
    /// * `ensure_event_loop` - If true, the callback is wrapped to ensure it runs in the event loop
    /// * `callback` - The callback to execute when the client responds
    pub fn send_network_latency_stack_packet<F>(
        &self,
        timestamp: i64,
        ensure_event_loop: bool,
        callback: F,
    ) where
        F: FnOnce() + Send + Sync + 'static,
    {
        use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;

        // Add the callback to the queue
        if ensure_event_loop {
            // Wrap callback to ensure it runs via schedule_in_event_loop
            // We use a minimal delay to just ensure it runs in the Tokio context
            let session = self.get_arc();
            let cb = move || {
                if let Some(sess) = session {
                    sess.schedule_in_event_loop(std::time::Duration::ZERO, move |_| {
                        callback();
                    });
                } else {
                    // Fallback: run directly if no session arc
                    callback();
                }
            };
            self.latency_ping_cache.write().push_back(Box::new(cb));
        } else {
            self.latency_ping_cache
                .write()
                .push_back(Box::new(callback));
        }

        // Send the latency packet to Bedrock client
        let latency_packet = NetworkStackLatencyPacket {
            timestamp,
            needs_response: true,
        };
        self.send_packet(&latency_packet);
    }

    /// Poll the next latency ping callback from the cache
    ///
    /// Based on Java's `getLatencyPingCache().poll()` method.
    /// Returns None if the cache is empty.
    pub fn poll_latency_ping(&self) -> Option<Box<dyn FnOnce() + Send + Sync>> {
        self.latency_ping_cache.write().pop_front()
    }

    /// Check if the latency ping cache is empty
    pub fn latency_ping_cache_is_empty(&self) -> bool {
        self.latency_ping_cache.read().is_empty()
    }

    // ==================== Queued Immediately Packets ====================

    /// Get write access to the queued immediately packets list
    ///
    /// Based on Java's `getQueuedImmediatelyPackets()` method.
    /// Packets in this list are sent immediately at the end of each tick.
    /// Added in upstream commit 192c7551f for entity lerping.
    ///
    /// Usage: `session.queued_immediately_packets().push(serialized_packet);`
    pub fn queued_immediately_packets(
        &self,
    ) -> parking_lot::RwLockWriteGuard<'_, Vec<bytes::Bytes>> {
        self.queued_immediately_packets.write()
    }

    /// Queue a packet to be sent immediately at the end of this tick
    ///
    /// This is used by entity lerping to batch position updates.
    /// The packet will be serialized and queued for immediate sending.
    pub fn queue_packet_immediately<P: bedrock_protocol_rs::packet::VersionedPacket>(
        &self,
        packet: &P,
    ) {
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;

        // Get protocol version from upstream
        let protocol_version = self.upstream.read().protocol_version() as i32;

        // Serialize: VarInt packet ID + packet data (same as send_packet)
        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(P::packet_id());
        if let Err(e) = packet.serialize(&mut buf, protocol_version) {
            tracing::error!(
                "Failed to serialize queued packet {}: {}",
                P::packet_id(),
                e
            );
            return;
        }

        self.queued_immediately_packets.write().push(buf.freeze());
    }

    /// Flush all queued immediately packets
    ///
    /// Called at the end of each tick to send all queued packets at once.
    /// Based on Java's `upstream.getSession().getPeer().sendPacketsImmediately(...)` call.
    fn flush_queued_immediately_packets(&self) {
        let packets: Vec<bytes::Bytes> = {
            let mut queue = self.queued_immediately_packets.write();
            if queue.is_empty() {
                return;
            }
            std::mem::take(&mut *queue)
        };

        // Get the connection once for all packets
        // NOTE: No outer lock needed - Connection handles concurrency internally
        let upstream = self.upstream.read();
        let conn = upstream.connection();

        tokio::spawn(async move {
            if conn.is_closed() {
                return;
            }
            // Send all packets in sequence
            for packet_bytes in packets {
                if let Err(e) = conn.send_raw(packet_bytes).await {
                    tracing::error!("Failed to send queued packet: {}", e);
                }
            }
        });
    }

    /// Close the current dialog
    ///
    /// Based on Java's `getDialogManager().close()` method.
    pub fn close_dialog(&self) {
        let closed = self.dialog_manager.write().close();
        if closed {
            // Drop the manager guard before cancelling the associated form. A cancellation
            // handler may itself open another dialog.
            self.close_form();
        }
    }

    /// Check if there is a form currently open
    ///
    /// Based on Java's `hasFormOpen()` method.
    /// Returns true if there's a form in the form cache that has been sent to the client.
    pub fn has_form_open(&self) -> bool {
        self.form_cache.has_form_open() || self.dialog_manager.read().is_open()
    }

    /// Open the quick actions menu
    ///
    /// Ported from: org/geysermc/geyser/session/GeyserSession.openQuickActions()
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java#L1609
    ///
    /// Opens either:
    /// 1. The single quick action dialog if there's only one registered
    /// 2. A selection menu if there are multiple quick actions
    /// 3. Nothing if no quick actions are registered
    ///
    /// Note: Full implementation requires the JavaRegistries.DIALOG registry system
    /// which maps dialog tags to registered Dialog objects. Currently opens the
    /// built-in quick actions dialog directly if no dialogs are registered via the
    /// registry system.
    pub fn open_quick_actions(&self) {
        // In Java, quick actions are retrieved from tagCache.get(DialogTag.QUICK_ACTIONS)
        // which returns List<Dialog>. The behavior is:
        // - If empty list: do nothing
        // - If single dialog: open that dialog directly
        // - If multiple dialogs: open the QUICK_ACTIONS selection dialog
        //
        // The JavaRegistries.DIALOG registry system is not yet ported. The current
        // implementation opens the built-in quick actions dialog which serves as a
        // fallback when no extension-registered dialogs are available.
        self.dialog_manager
            .write()
            .open_dialog_by_key(super::dialog::BuiltInDialog::QUICK_ACTIONS);
    }

    // ==================== Waypoint System ====================

    /// Get the waypoint cache for tracking waypoint markers
    ///
    /// Based on Java's `getWaypointCache()` method.
    pub fn waypoint_cache(&self) -> parking_lot::RwLockWriteGuard<'_, WaypointCache> {
        self.waypoint_cache.write()
    }

    /// Handle a waypoint packet (convenience method)
    ///
    /// Based on Java's `getWaypointCache().handlePacket()` method.
    /// Sends the locatorBar game rule update after track/untrack operations.
    pub fn handle_waypoint(
        &self,
        operation: super::cache::WaypointOperation,
        waypoint: crate::translator::protocol::java::tracked_waypoint::WaypointData,
    ) {
        use super::cache::WaypointOperation;

        let mut cache = self.waypoint_cache.write();
        cache.handle_packet(self, operation, waypoint);

        // Only show locator bar when there are waypoints on it
        // This is equivalent to Java, and the Java locatorBar game rule won't work otherwise
        if (operation == WaypointOperation::Track || operation == WaypointOperation::Untrack)
            && !super::cache::waypoint_cache::uses_26_10_waypoint_packet(self)
        {
            let has_waypoints = !cache.is_empty();
            drop(cache); // Release lock before sending packet
            self.send_bedrock_game_rule("locatorBar", has_waypoints);
        }
    }

    /// Clear all waypoints and send locatorBar game rule update
    ///
    /// Based on Java's `getWaypointCache().clear()` method.
    pub fn clear_waypoints(&self) {
        self.waypoint_cache.write().clear();
        if !super::cache::waypoint_cache::uses_26_10_waypoint_packet(self) {
            self.send_bedrock_game_rule("locatorBar", false);
        }
    }

    /// Tick all tracked waypoints (re-centers azimuth waypoints on the
    /// player's current position and resends if they moved enough).
    ///
    /// Based on Java's `getWaypointCache().tick()` method.
    pub fn tick_waypoints(&self) {
        self.waypoint_cache.write().tick(self);
    }

    /// Get the locator-bar tint color tracked for a player's waypoint, if any.
    ///
    /// Based on Java's `WaypointCache.getWaypointColor(UUID)` method.
    pub fn waypoint_color(&self, player_uuid: &uuid::Uuid) -> Option<super::cache::WaypointColor> {
        self.waypoint_cache.read().get_color(player_uuid)
    }

    /// Handle a player becoming listed (visible in tab list)
    ///
    /// Based on Java's WaypointCache.listPlayer() method.
    /// When a player doesn't have a waypoint, sends a HIDE packet to prevent
    /// Bedrock from auto-showing them on the locator bar. When a player *does*
    /// have a waypoint, switches it from a fake player-list-backed entity over
    /// to this real one.
    pub fn waypoint_list_player(&self, player: &crate::entity::PlayerEntity) {
        self.waypoint_cache.write().list_player(self, player);
    }

    /// Handle a player becoming unlisted (removed from tab list)
    ///
    /// Based on Java's WaypointCache.unlistPlayer() method.
    ///
    /// When a player is unlisted from the tab list but still has a waypoint,
    /// the waypoint switches from using the player's real entity to a fake
    /// player-list-backed one, so it remains visible even though the player
    /// entity is no longer listed.
    pub fn waypoint_unlist_player(&self, player: &crate::entity::PlayerEntity) {
        self.waypoint_cache.write().unlist_player(self, player);
    }

    /// Attach an already-tracked native waypoint to a newly spawned entity.
    pub fn waypoint_add_entity(&self, entity: &dyn crate::entity::Entity) {
        if super::cache::waypoint_cache::uses_26_10_waypoint_packet(self) {
            self.waypoint_cache.write().add_entity(self, entity);
        }
    }

    /// Detach a native waypoint before its target entity is discarded.
    pub fn waypoint_remove_entity(&self, entity: &dyn crate::entity::Entity) {
        if super::cache::waypoint_cache::uses_26_10_waypoint_packet(self) {
            self.waypoint_cache.write().remove_entity(self, entity);
        }
    }

    // ==================== Firework Rocket Elytra Boosting ====================

    /// Ported from: `FireworkEntity.setPlayerGliding(EntityMetadata<OptionalInt, ?>)`.
    ///
    /// `gliding_java_entity_id` is the metadata's `OptionalInt` value: `Some(id)` if the rocket
    /// is boosting some entity's elytra flight, `None` otherwise. In practice
    /// `attached_firework_rockets` only ever holds 0 or 1 geyser IDs at a time (Java's own
    /// comment: a rocket only ever boosts the local player), but it's modeled as a list to match
    /// Java's `CopyOnWriteArrayList` exactly, including its "was I the one that attached"
    /// semantics without needing a separate per-entity boolean field (this port has no per-type
    /// `FireworkEntity` struct - `FireworkRocket` lives in the generic entity bucket - so
    /// "was_attached" is derived from list membership instead of `this.attachedToSession`).
    pub fn set_firework_player_gliding(&self, rocket_geyser_id: u64, gliding_java_entity_id: Option<i32>) {
        let was_attached = {
            let mut rockets = self.attached_firework_rockets.write();
            let was_attached = rockets.contains(&rocket_geyser_id);
            rockets.retain(|&id| id != rocket_geyser_id);
            was_attached
        };

        if let Some(java_entity_id) = gliding_java_entity_id {
            if java_entity_id == self.player_entity().base().entity_id() {
                self.send_firework_elytra_boost(1_000_000);
                self.attached_firework_rockets.write().push(rocket_geyser_id);
                return;
            }
        }

        if was_attached && self.attached_firework_rockets.read().is_empty() {
            self.send_firework_elytra_boost(0);
        }
    }

    /// Ported from: `FireworkEntity.despawnEntity()`'s attached-rocket cleanup. Called at every
    /// entity-despawn call site alongside `waypoint_remove_entity`, matching Java's despawn
    /// override firing regardless of which code path removed the entity.
    pub fn despawn_firework_rocket(&self, rocket_geyser_id: u64) {
        let was_attached = {
            let mut rockets = self.attached_firework_rockets.write();
            let was_attached = rockets.contains(&rocket_geyser_id);
            rockets.retain(|&id| id != rocket_geyser_id);
            was_attached
        };
        if was_attached && self.attached_firework_rockets.read().is_empty() {
            self.send_firework_elytra_boost(0);
        }
    }

    /// Ported from: `FireworkEntity.sendElytraBoost(int)`.
    fn send_firework_elytra_boost(&self, duration: u32) {
        let packet = bedrock_protocol_rs::packet::MovementEffectPacket::glide_boost(
            self.player_entity().geyser_id(),
            duration,
            self.client_ticks(),
        );
        self.send_packet(&packet);
    }

    // ==================== Dimension/World State ====================

    /// Get the current Java dimension name
    ///
    /// Returns the dimension identifier (e.g., "minecraft:overworld")
    pub fn dimension(&self) -> Option<String> {
        let dim = self.dimension.read();
        if dim.is_empty() {
            None
        } else {
            Some(dim.clone())
        }
    }

    /// Set the current dimension
    ///
    /// Based on Java's `setDimensionType()` method
    pub fn set_dimension(&self, dimension: String) {
        *self.dimension.write() = dimension;
    }

    /// Get the current dimension's default clock, if any.
    ///
    /// Based on Java's `session.getDimensionType().defaultClock()`
    /// (`JavaDimension.defaultClock()`), as read by `JavaSetTimeTranslator`. `None` if there is
    /// no current dimension, or the current dimension's registry entry didn't declare one and it
    /// has no `COMMON_CLOCKS` fallback (see `common_clock_fallback`).
    pub fn dimension_default_clock(&self) -> Option<String> {
        let dimension = self.dimension()?;
        let declared = self
            .registry_cache
            .read()
            .dimension(&dimension)?
            .default_clock
            .clone();
        declared.or_else(|| common_clock_fallback(&dimension))
    }

    /// Get the current world name
    pub fn world_name(&self) -> Option<String> {
        let name = self.world_name.read();
        if name.is_empty() {
            None
        } else {
            Some(name.clone())
        }
    }

    /// Set the current world name
    pub fn set_world_name(&self, name: String) {
        *self.world_name.write() = name;
    }

    /// Get the current Bedrock dimension ID
    ///
    /// Returns: 0=overworld, 1=nether, 2=end
    pub fn bedrock_dimension(&self) -> i32 {
        self.bedrock_dimension.load(Ordering::Acquire)
    }

    /// Set the Bedrock dimension ID
    pub fn set_bedrock_dimension(&self, dimension: i32) {
        self.bedrock_dimension.store(dimension, Ordering::Release);
    }

    /// Get the current dimension's minimum Y coordinate
    ///
    /// Returns the minimum Y level for the current dimension.
    /// Default is -64 for overworld-like dimensions.
    pub fn dimension_min_y(&self) -> i32 {
        self.chunk_cache.read().min_y()
    }

    /// Perform a fast dimension switch
    ///
    /// Ported from: DimensionUtils.fastSwitchDimension()
    ///
    /// This is used to force a dimension change to clear chunks when
    /// switching between servers or when the player is already in the target dimension.
    /// The client will briefly see the dimension switch loading screen.
    pub fn fast_switch_dimension(&self, bedrock_dimension: i32) {
        use bedrock_protocol_rs::packet::{ChangeDimensionPacket, ChunkRadiusUpdatedPacket};
        use bedrock_protocol_rs::types::Vector3f;

        // Apply render distance workaround if needed
        // Prevents client lockup when switching dimensions with high view distance
        if self.server_render_distance() > 32 {
            tracing::debug!(
                "Applying dimension switching workaround for render distance of {}",
                self.server_render_distance()
            );
            let chunk_radius_packet = ChunkRadiusUpdatedPacket { radius: 32 };
            self.send_packet(&chunk_radius_packet);
        }

        // Send dimension change with spawn position at max Y
        // Using high Y position prevents player from falling into unloaded chunks
        let pos = Vector3f::new(0.0, i16::MAX as f32, 0.0);
        let change_dim_packet = ChangeDimensionPacket::new(bedrock_dimension, pos, true);
        self.send_packet(&change_dim_packet);

        // Update the stored dimension
        self.set_bedrock_dimension(bedrock_dimension);

        // Clear the chunk cache since chunks are unloaded on dimension switch
        self.chunk_cache().write().clear();

        tracing::debug!("Fast switched to dimension {}", bedrock_dimension);
    }

    /// Close any open inventory
    ///
    /// Based on Java's `setInventoryHolder(null)` and container closing logic
    pub fn close_inventory(&self) {
        let mut open_inv = self.open_inventory.write();
        if open_inv.is_some() {
            *open_inv = None;
            tracing::debug!("Closed open inventory");
        }
    }

    // ==================== Resource Pack Response ====================

    /// Send a resource pack response to the Java server
    ///
    /// Used to respond to Java resource pack push requests.
    /// Since Bedrock uses a different pack system, we fake responses to avoid timeouts.
    ///
    /// Based on Java's ServerboundResourcePackPacket.
    pub fn send_resource_pack_response(
        &self,
        pack_id: uuid::Uuid,
        status: crate::translator::protocol::java::resource_pack_push::ResourcePackStatus,
    ) {
        use crate::translator::protocol::java::resource_pack_push::ResourcePackStatus;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    ResourcePackResponseStatus, ServerboundResourcePackResponsePacket,
                };

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    // Convert our status enum to protocol status
                    let proto_status = match status {
                        ResourcePackStatus::SuccessfullyDownloaded => {
                            ResourcePackResponseStatus::SuccessfullyDownloaded
                        }
                        ResourcePackStatus::Declined => ResourcePackResponseStatus::Declined,
                        ResourcePackStatus::FailedDownload => {
                            ResourcePackResponseStatus::FailedDownload
                        }
                        ResourcePackStatus::Accepted => ResourcePackResponseStatus::Accepted,
                        ResourcePackStatus::Downloaded => ResourcePackResponseStatus::Downloaded,
                        ResourcePackStatus::InvalidUrl => ResourcePackResponseStatus::InvalidUrl,
                        ResourcePackStatus::FailedReload => {
                            ResourcePackResponseStatus::FailedReload
                        }
                        ResourcePackStatus::Discarded => ResourcePackResponseStatus::Discarded,
                        ResourcePackStatus::SuccessfullyLoaded => {
                            // Java doesn't have SuccessfullyLoaded, use SuccessfullyDownloaded
                            ResourcePackResponseStatus::SuccessfullyDownloaded
                        }
                    };

                    let packet = ServerboundResourcePackResponsePacket::new(pack_id, proto_status);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundResourcePackResponsePacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send resource pack response: {}", e);
                    } else {
                        tracing::debug!(
                            "Sent resource pack response for {}: {:?}",
                            pack_id,
                            status
                        );
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send resource pack response - not connected to Java server");
        }
    }

    /// Send a command block update to the Java server
    ///
    /// Based on Java's ServerboundSetCommandBlockPacket.
    pub fn send_set_command_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        command: String,
        mode: geyserite_protocol_java::packets::serverbound::CommandBlockMode,
        track_output: bool,
        conditional: bool,
        automatic: bool,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCommandBlockPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetCommandBlockPacket::new(
                        x,
                        y,
                        z,
                        command,
                        mode,
                        track_output,
                        conditional,
                        automatic,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSetCommandBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send set command block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set command block - not connected to Java server");
        }
    }

    /// Send a command block minecart update to the Java server
    ///
    /// Based on Java's ServerboundSetCommandMinecartPacket.
    pub fn send_set_command_minecart(&self, entity_id: i32, command: String, track_output: bool) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetCommandMinecartPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet =
                        ServerboundSetCommandMinecartPacket::new(entity_id, command, track_output);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundSetCommandMinecartPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send set command minecart: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set command minecart - not connected to Java server");
        }
    }

    /// Send a crafter slot state change to the Java server
    ///
    /// Used for toggling crafter slots between enabled/disabled.
    /// Based on Java's ServerboundContainerSlotStateChangedPacket.
    pub fn send_container_slot_state_changed(
        &self,
        slot_id: i32,
        container_id: i32,
        enabled: bool,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundContainerSlotStateChangedPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundContainerSlotStateChangedPacket::new(
                        slot_id,
                        container_id,
                        enabled,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(
                        ServerboundContainerSlotStateChangedPacket::PACKET_ID,
                        buf.freeze(),
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send container slot state changed: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!(
                "Cannot send container slot state changed - not connected to Java server"
            );
        }
    }

    /// Send a sign update to the Java server
    ///
    /// Used when a Bedrock client edits a sign.
    /// Based on Java's ServerboundSignUpdatePacket.
    pub fn send_sign_update(
        &self,
        x: i32,
        y: i32,
        z: i32,
        is_front_text: bool,
        lines: [String; 4],
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSignUpdatePacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSignUpdatePacket::new(x, y, z, is_front_text, lines);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw = RawPacket::new(ServerboundSignUpdatePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send sign update: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send sign update - not connected to Java server");
        }
    }

    /// Send a jigsaw block update to the Java server
    ///
    /// Used when a Bedrock client configures a jigsaw block.
    /// Based on Java's ServerboundSetJigsawBlockPacket.
    pub fn send_set_jigsaw_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        name: String,
        target: String,
        pool: String,
        final_state: String,
        joint_type: String,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetJigsawBlockPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    // Bedrock doesn't have priority values yet, so we use 0 for both
                    let packet = ServerboundSetJigsawBlockPacket::new(
                        x,
                        y,
                        z,
                        name,
                        target,
                        pool,
                        final_state,
                        joint_type,
                        0,
                        0,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSetJigsawBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send set jigsaw block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set jigsaw block - not connected to Java server");
        }
    }

    /// Send a structure block update to the Java server
    ///
    /// Based on Java's ServerboundSetStructureBlockPacket.
    #[allow(clippy::too_many_arguments)]
    pub fn send_set_structure_block(
        &self,
        x: i32,
        y: i32,
        z: i32,
        action: geyserite_protocol_java::packets::serverbound::UpdateStructureBlockAction,
        mode: geyserite_protocol_java::packets::serverbound::UpdateStructureBlockMode,
        name: String,
        offset_x: i8,
        offset_y: i8,
        offset_z: i8,
        size_x: u8,
        size_y: u8,
        size_z: u8,
        mirror: geyserite_protocol_java::packets::serverbound::JavaStructureMirror,
        rotation: geyserite_protocol_java::packets::serverbound::JavaStructureRotation,
        integrity: f32,
        seed: i64,
        ignore_entities: bool,
        show_bounding_box: bool,
    ) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundSetStructureBlockPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundSetStructureBlockPacket::new(
                        x,
                        y,
                        z,
                        action,
                        mode,
                        name,
                        offset_x,
                        offset_y,
                        offset_z,
                        size_x,
                        size_y,
                        size_z,
                        mirror,
                        rotation,
                        integrity,
                        seed,
                        ignore_entities,
                        show_bounding_box,
                    );
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSetStructureBlockPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send set structure block: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send set structure block - not connected to Java server");
        }
    }

    /// Send a keep alive response to the Java server
    ///
    /// Based on Java's ServerboundKeepAlivePacket.
    /// Called when the Bedrock client responds to a latency packet.
    ///
    /// Note: KeepAlive packets have different IDs in Configuration vs Game state:
    /// - Configuration state: serverbound ID 4
    /// - Game state: serverbound ID 0x1B (27)
    pub fn send_keep_alive_response(&self, id: i64) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            // Get current state BEFORE spawning - determines packet ID
            let current_state = ds.state_sync();
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundKeepAlivePacket;
                use geyserite_protocol_java::ProtocolState;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundKeepAlivePacket::new(id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);

                    // Use correct packet ID based on protocol state
                    // Configuration state has different packet IDs than Game state
                    let packet_id = match current_state {
                        ProtocolState::Configuration => 4, // Configuration serverbound KeepAlive
                        _ => ServerboundKeepAlivePacket::PACKET_ID, // Game state: 0x1B (27)
                    };

                    let raw = RawPacket::new(packet_id, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send keep alive response: {}", e);
                    } else {
                        tracing::trace!("Sent keep alive response to Java server: id={}, state={:?}, packet_id={}", id, current_state, packet_id);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send keep alive response - not connected to Java server");
        }
    }

    /// Send a pong response to the Java server
    ///
    /// Based on Java's ServerboundPongPacket.
    /// This is different from keep alive - it's a separate ping/pong mechanism
    /// used for latency measurement during gameplay.
    ///
    /// Note: Pong packets have different IDs in Configuration vs Game state:
    /// - Configuration state: serverbound ID 5
    /// - Game state: serverbound ID 0x2C (44)
    pub fn send_pong(&self, id: i32) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            // Get current state BEFORE spawning - determines packet ID
            let current_state = ds.state_sync();
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundPongPacket;
                use geyserite_protocol_java::ProtocolState;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundPongPacket::new(id);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);

                    // Use correct packet ID based on protocol state
                    // Configuration state has different packet IDs than Game state
                    let packet_id = match current_state {
                        ProtocolState::Configuration => 5, // Configuration serverbound Pong
                        _ => ServerboundPongPacket::PACKET_ID, // Game state: 0x2C (44)
                    };

                    let raw = RawPacket::new(packet_id, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send pong response: {}", e);
                    } else {
                        tracing::trace!(
                            "Sent pong response to Java server: id={}, state={:?}, packet_id={}",
                            id,
                            current_state,
                            packet_id
                        );
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send pong response - not connected to Java server");
        }
    }

    /// Send a custom query answer to the Java server during login phase
    ///
    /// A vanilla client doesn't know any plugin messages in the login state,
    /// so it responds with null (None) for all queries. This is required for
    /// compatibility with mods like Fabric API.
    ///
    /// Based on Java's ServerboundCustomQueryAnswerPacket.
    pub fn send_custom_query_answer(&self, message_id: i32, data: Option<Vec<u8>>) {
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::ServerboundCustomQueryAnswerPacket;

                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundCustomQueryAnswerPacket::new(message_id, data);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundCustomQueryAnswerPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send custom query answer: {}", e);
                    } else {
                        tracing::debug!(
                            "Sent custom query answer to Java server: message_id={}",
                            message_id
                        );
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send custom query answer - not connected to Java server");
        }
    }

    /// Send known packs selection to the Java server during configuration phase
    ///
    /// This tells the server which data packs we recognize, allowing it to skip
    /// sending us data for packs we already have cached.
    ///
    /// Based on Java's ServerboundSelectKnownPacksPacket.
    pub fn send_select_known_packs(
        &self,
        packs: Vec<crate::translator::protocol::java::select_known_packs::KnownPack>,
    ) {
        tracing::info!(
            "[SELECT KNOWN PACKS] Starting send with {} packs",
            packs.len()
        );
        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tracing::info!("[SELECT KNOWN PACKS] Got downstream, spawning send task");
            tokio::spawn(async move {
                use bytes::BytesMut;
                use geyserite_protocol_java::packet::RawPacket;
                use geyserite_protocol_java::packets::serverbound::{
                    KnownPackEntry, ServerboundSelectKnownPacksPacket,
                };

                tracing::debug!("[SELECT KNOWN PACKS] Task started, acquiring client lock");
                let mut client_guard = client.lock().await;
                tracing::debug!(
                    "[SELECT KNOWN PACKS] Got client lock, connected={}",
                    client_guard.is_connected()
                );
                if client_guard.is_connected() {
                    // Convert our KnownPack to the protocol KnownPackEntry
                    let entries: Vec<KnownPackEntry> = packs
                        .into_iter()
                        .map(|p| KnownPackEntry {
                            namespace: p.namespace,
                            id: p.id,
                            version: p.version,
                        })
                        .collect();

                    let num_entries = entries.len();
                    let packet = ServerboundSelectKnownPacksPacket::new(entries);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSelectKnownPacksPacket::PACKET_ID, buf.freeze());
                    tracing::debug!(
                        "[SELECT KNOWN PACKS] Sending packet with {} entries",
                        num_entries
                    );
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send select known packs: {}", e);
                    } else {
                        tracing::info!("[SELECT KNOWN PACKS] Successfully sent to Java server");
                    }
                } else {
                    tracing::warn!("[SELECT KNOWN PACKS] Client not connected, skipping send");
                }
            });
        } else {
            tracing::warn!("Cannot send select known packs - not connected to Java server");
        }
    }

    /// Get the pending/current Bedrock inventory ID
    ///
    /// Ported from: GeyserSession.getPendingOrCurrentBedrockInventoryId()
    ///
    /// Returns -1 if no inventory is pending.
    /// Used by NetworkStackLatencyTranslator to check if an inventory needs to be opened.
    pub fn pending_or_current_bedrock_inventory_id(&self) -> i32 {
        self.pending_bedrock_inventory_id.load(Ordering::Acquire)
    }

    /// Set the pending/current Bedrock inventory ID
    ///
    /// Ported from: GeyserSession.setPendingOrCurrentBedrockInventoryId()
    pub fn set_pending_or_current_bedrock_inventory_id(&self, id: i32) {
        self.pending_bedrock_inventory_id
            .store(id, Ordering::Release);
        tracing::trace!("Set pending/current bedrock inventory ID: {}", id);
    }

    /// Open a pending inventory
    ///
    /// Called when a negative timestamp is received from NetworkStackLatencyPacket
    /// and there's a pending inventory waiting to be opened.
    /// Based on InventoryUtils.openPendingInventory from Java Geyser.
    pub fn open_pending_inventory(&self) {
        crate::util::inventory_utils::open_pending_inventory(self);
    }

    /// Schedule URL image loading fix
    ///
    /// Schedules an UpdateAttributesPacket with EXPERIENCE_LEVEL after 500ms.
    /// This is a workaround for a Bedrock bug where form images don't load properly.
    /// Based on BedrockNetworkStackLatencyTranslator from Java Geyser.
    pub fn schedule_url_image_fix(&self) {
        use bedrock_protocol_rs::packet::{AttributeData, UpdateAttributesPacket, VersionedPacket};
        use bedrock_protocol_rs::types::VarIntWrite;
        use bytes::BytesMut;
        use std::time::Duration;

        // Capture the values we need before spawning the task
        let geyser_id = self.player_entity().geyser_id();
        let experience_level = self.player_entity().experience_level() as f32;
        let protocol_version = self.upstream.read().protocol_version() as i32;

        // Get the upstream connection Arc
        let conn_arc = {
            let upstream_guard = self.upstream.read();
            upstream_guard.connection()
        };

        tokio::spawn(async move {
            // Wait 500ms before sending the attribute update
            tokio::time::sleep(Duration::from_millis(500)).await;

            // Create UpdateAttributesPacket with experience level
            let packet = UpdateAttributesPacket::new(geyser_id).add_attribute(AttributeData::new(
                "minecraft:player.level",
                0.0,
                24791.0,
                experience_level,
                0.0,
            ));

            // Serialize and send
            let mut packet_buf = BytesMut::new();
            // Unsigned VarInt header, per BedrockPacketCodec_v3.encodeHeader.
            packet_buf.write_unsigned_var_int(UpdateAttributesPacket::packet_id());
            if let Err(e) = packet.serialize(&mut packet_buf, protocol_version) {
                tracing::error!("Failed to serialize UpdateAttributesPacket: {}", e);
                return;
            }

            // Check if connection is still open and send
            // NOTE: No outer lock needed - Connection handles concurrency internally
            if !conn_arc.is_closed() {
                if let Err(e) = conn_arc.send_raw(packet_buf.freeze()).await {
                    tracing::debug!("Failed to send URL image fix packet: {}", e);
                }
            }
        });

        tracing::trace!(
            "URL image fix scheduled: geyser_id={}, level={}",
            geyser_id,
            experience_level
        );
    }

    /// Schedule a task to run after a delay
    ///
    /// Based on Java's scheduleInEventLoop method.
    /// Note: This is a simplified version that only handles sending Bedrock packets.
    /// For more complex scheduled tasks, use tokio::spawn directly.
    pub fn schedule_upstream_packet<F>(&self, delay: std::time::Duration, packet_builder: F)
    where
        F: FnOnce() -> bytes::BytesMut + Send + 'static,
    {
        let conn_arc = {
            let upstream_guard = self.upstream.read();
            upstream_guard.connection()
        };

        tokio::spawn(async move {
            tokio::time::sleep(delay).await;

            let packet_buf = packet_builder();

            // Check if connection is still open and send
            // NOTE: No outer lock needed - Connection handles concurrency internally
            if !conn_arc.is_closed() {
                let _ = conn_arc.send_raw(packet_buf.freeze()).await;
            }
        });
    }

    /// Schedule a Bedrock packet to be sent after a delay
    ///
    /// Based on Java's scheduleInEventLoop method. This is useful for workarounds
    /// like MCPE-94012 where certain packets need to be delayed.
    ///
    /// # Arguments
    /// * `delay` - How long to wait before sending the packet
    /// * `packet` - The packet to send (must be serializable)
    pub fn schedule_packet_delayed<P>(&self, delay: std::time::Duration, packet: P)
    where
        P: bedrock_protocol_rs::packet::VersionedPacket + Send + 'static,
    {
        use bedrock_protocol_rs::types::VarIntWrite;

        let conn_arc = {
            let upstream_guard = self.upstream.read();
            upstream_guard.connection()
        };
        let protocol_version = self.upstream.read().protocol_version() as i32;

        tokio::spawn(async move {
            tokio::time::sleep(delay).await;

            // Serialize the packet
            let mut buf = bytes::BytesMut::new();
            buf.write_unsigned_var_int(P::packet_id());
            if packet.serialize(&mut buf, protocol_version).is_ok() {
                // Send if connection is still open
                // NOTE: No outer lock needed - Connection handles concurrency internally
                if !conn_arc.is_closed() {
                    let _ = conn_arc.send_raw(buf.freeze()).await;
                }
            }
        });
    }

    /// Schedule a task to run after a delay
    ///
    /// Based on Java's `scheduleInEventLoop(Runnable, long, TimeUnit)` method.
    /// This runs the provided closure after the specified delay, with access
    /// to the session through the captured Arc.
    ///
    /// # Arguments
    /// * `delay` - How long to wait before running the task
    /// * `task` - The closure to run, receives an Arc<GeyserSession>
    ///
    /// # Example
    /// ```ignore
    /// session.schedule_in_event_loop(Duration::from_millis(25), |session| {
    ///     session.send_arm_swing();
    /// });
    /// ```
    pub fn schedule_in_event_loop<F>(&self, delay: std::time::Duration, task: F)
    where
        F: FnOnce(Arc<GeyserSession>) + Send + 'static,
    {
        let session_arc = match self.get_arc() {
            Some(arc) => arc,
            None => {
                tracing::warn!("Cannot schedule task: session Arc not available");
                return;
            }
        };

        // Check if session is already closed
        if self.is_closed() {
            return;
        }

        tokio::spawn(async move {
            tokio::time::sleep(delay).await;

            // Only run if session is still open
            if !session_arc.is_closed() {
                task(session_arc);
            }
        });
    }

    /// Schedule a task to run after a delay (in ticks)
    ///
    /// Convenience method that accepts a delay in game ticks instead of Duration.
    /// One tick is approximately 50ms at normal tick rate.
    ///
    /// # Arguments
    /// * `ticks` - Number of game ticks to wait
    /// * `task` - The closure to run
    pub fn schedule_in_event_loop_ticks<F>(&self, ticks: u32, task: F)
    where
        F: FnOnce(Arc<GeyserSession>) + Send + 'static,
    {
        let tick_duration = self.milliseconds_per_tick();
        let delay = std::time::Duration::from_millis((tick_duration * ticks as f32) as u64);
        self.schedule_in_event_loop(delay, task);
    }

    /// Close this session and disconnect the client
    ///
    /// Based on Java's GeyserSession.disconnect() method
    pub async fn close(&self, reason: &str) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return; // Already closed
        }

        // Flush packet capture before closing
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.packet_recorder() {
            match recorder.flush() {
                Ok(()) => tracing::debug!("Flushed metadata-only packet capture"),
                Err(_) => tracing::warn!("Packet trace is incomplete and must not be published"),
            }
        }

        // Clear queued immediately packets (entity lerping, etc.)
        // Based on Java's queuedImmediatelyPackets.clear() in disconnect()
        self.queued_immediately_packets.write().clear();

        // Get the connection Arc while holding the RwLock briefly
        // Must release parking_lot guard before any await
        let conn_arc = {
            let upstream_guard = self.upstream.read();
            upstream_guard.connection()
            // upstream_guard dropped here
        };

        // Send DisconnectPacket with reason before closing
        {
            use bedrock_protocol_rs::packet::{
                DisconnectFailReason, DisconnectPacket, VersionedPacket,
            };
            use bedrock_protocol_rs::types::VarIntWrite;
            use bytes::BytesMut;

            let disconnect_packet = DisconnectPacket {
                reason: DisconnectFailReason::Unknown,
                message_skipped: false,
                kick_message: reason.to_string(),
                filtered_message: String::new(),
            };

            // Serialize the packet using bedrock-protocol-rs
            let mut packet_buf = BytesMut::new();
            // Unsigned VarInt header, per BedrockPacketCodec_v3.encodeHeader. The
            // signed writer sent Disconnect (5) as ID 10 (SetTime), so clients
            // never saw a kick reason - only a malformed SetTime.
            packet_buf.write_unsigned_var_int(DisconnectPacket::packet_id());
            let _ = disconnect_packet.serialize(
                &mut packet_buf,
                self.upstream.read().protocol_version() as i32,
            );

            // NOTE: No outer lock needed - Connection handles concurrency internally
            if !conn_arc.is_closed() {
                // Try to send disconnect packet, but don't wait for confirmation
                let _ = conn_arc.send_raw(packet_buf.freeze()).await;
            }
        }

        // Close the Bedrock connection
        conn_arc.close().await;

        // Disconnect from Java server if connected
        // Get the client Arc while holding the RwLock briefly, then drop the guard before awaiting
        let java_client = {
            let downstream = self.downstream.read();
            downstream.as_ref().map(|ds| ds.client())
        };

        if let Some(client) = java_client {
            let mut client_guard = client.lock().await;
            if client_guard.is_connected() {
                // Just close the connection - Java server will handle cleanup
                client_guard.disconnect().await;
                tracing::debug!("Disconnected from Java server");
            }
        }

        tracing::info!(
            "Session closed: {}",
            crate::geyser::Geyser::instance().privacy_policy().detail(reason)
        );

        // Remove from session manager
        let uuid = self.player_uuid();
        if !uuid.is_nil() {
            let session_manager = crate::geyser::Geyser::instance().session_manager();
            session_manager.remove_session(&uuid);
        }

        // Fire disconnect event - only if Bedrock auth actually completed (matches Java's
        // `authData != null && clientData != null` guard in `disconnect()`, which can occur if
        // the player disconnects before Bedrock auth finishes).
        //
        // Note: In Java, SessionDisconnectEventImpl takes a GeyserConnection parameter.
        // Rust's GeyserSession does not implement the GeyserConnection trait due to
        // the trait requiring object-safe methods that conflict with our async design.
        // The event is fired with just the disconnect reason. The connection abstraction
        // will be updated to pass `self` when the trait design is finalized.
        let has_auth_chain_data = self.auth_chain_data.read().is_some();
        let has_client_data = self.client_data.read().is_some();
        if should_fire_disconnect_event(has_auth_chain_data, has_client_data) {
            let mut event = geyserite_api::SessionDisconnectEvent::new_simple(
                crate::translator::text::convert_to_plain_text(reason),
            );
            crate::geyser::Geyser::instance()
                .event_bus()
                .fire(&mut event);
        }
    }

    // ==================== Configuration Accessors ====================

    /// Check if player ping forwarding is enabled
    ///
    /// When enabled, keep alive packets are forwarded to the Bedrock client
    /// as NetworkStackLatencyPacket for accurate latency measurement.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getForwardPlayerPing().
    pub fn forward_player_ping(&self) -> bool {
        crate::geyser::Geyser::instance()
            .config()
            .gameplay
            .forward_player_ping
    }

    /// Check if command suggestions are enabled
    ///
    /// When enabled, Java server commands are forwarded to the Bedrock client
    /// for autocomplete functionality.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getCommandSuggestions().
    pub fn command_suggestions_enabled(&self) -> bool {
        crate::geyser::Geyser::instance()
            .config()
            .gameplay
            .command_suggestions
    }

    /// Check if emotes are enabled
    ///
    /// When enabled, Bedrock emotes are broadcast to other players.
    /// Emotes are Bedrock-only - Java Edition has no equivalent.
    ///
    /// Based on Java's GeyserConfig.getGameplay().getEmotesEnabled().
    pub fn emotes_enabled(&self) -> bool {
        crate::geyser::Geyser::instance()
            .config()
            .gameplay
            .emotes_enabled
    }

    // ==================== Command System Methods ====================

    /// Get the player's UUID
    ///
    /// Returns the player's Java UUID, or a nil UUID if not yet authenticated.
    pub fn player_uuid(&self) -> Uuid {
        self.uuid.read().unwrap_or(Uuid::nil())
    }

    /// Get the current ping (latency) in milliseconds
    ///
    /// This is updated when NetworkStackLatencyPacket responses are received.
    pub fn ping(&self) -> i64 {
        self.ping.load(Ordering::Acquire)
    }

    /// Set the current ping (latency) in milliseconds
    pub fn set_ping(&self, ping: i64) {
        self.ping.store(ping, Ordering::Release);
    }

    /// Request to swap items between main hand and offhand
    ///
    /// Sends a ServerboundPlayerActionPacket with SwapItemInHand action.
    pub fn request_offhand_swap(&self) {
        use geyserite_protocol_java::packets::serverbound::{Direction, PlayerActionStatus};

        // Use the existing send_player_action method
        self.send_player_action(
            PlayerActionStatus::SwapItemInHand,
            0,               // x - doesn't matter for swap action
            0,               // y - doesn't matter for swap action
            0,               // z - doesn't matter for swap action
            Direction::Down, // face - doesn't matter for swap action
            0,               // sequence
        );
    }

    /// Drop item from held slot
    ///
    /// Sends a ServerboundPlayerActionPacket with DROP_ITEM or DROP_ITEM_STACK action.
    /// This is used when dropping items from the currently selected hotbar slot.
    /// For dropping from other slots, use `drop_item_from_slot` which uses container clicks.
    ///
    /// # Arguments
    /// * `drop_all` - If true, drops the entire stack. If false, drops one item.
    pub fn drop_held_item(&self, drop_all: bool) {
        use geyserite_protocol_java::packets::serverbound::{Direction, PlayerActionStatus};

        let status = if drop_all {
            PlayerActionStatus::DropItemStack
        } else {
            PlayerActionStatus::DropItem
        };

        self.send_player_action(
            status,
            0,               // x - doesn't matter for drop action
            0,               // y - doesn't matter for drop action
            0,               // z - doesn't matter for drop action
            Direction::Down, // face - doesn't matter for drop action
            0,               // sequence
        );

        // Update local inventory state
        {
            let inv = self.player_inventory().read();
            let held_slot = inv.held_item_slot();
            let hotbar_slot = held_slot + 36; // Convert to absolute slot index
            drop(inv);

            let mut inv = self.player_inventory().write();
            if drop_all {
                inv.clear_slot(hotbar_slot);
            } else {
                inv.decrement_slot(hotbar_slot, 1);
            }
        }
    }

    /// Drop item from a specific inventory slot
    ///
    /// Sends a ServerboundContainerClickPacket with DROP action.
    /// This is used when dropping from a slot that is not the currently held slot.
    ///
    /// # Arguments
    /// * `slot` - The slot index to drop from (0-8 for hotbar in Bedrock terms)
    /// * `drop_all` - If true, drops the entire stack. If false, drops one item.
    pub fn drop_item_from_slot(&self, slot: usize, drop_all: bool) {
        // Convert Bedrock hotbar slot to Java slot
        // Bedrock: hotbar is 0-8
        // Java: hotbar is 36-44
        let java_slot = if slot < 9 { slot + 36 } else { slot };

        // Update local inventory state first
        {
            let mut inv = self.player_inventory().write();
            if drop_all {
                inv.clear_slot(java_slot);
            } else {
                inv.decrement_slot(java_slot, 1);
            }
        }

        // Send the container click packet
        //
        // Unlike the ItemStackRequest handlers above, this method already commits the
        // post-drop slot contents to the local inventory (clear_slot/decrement_slot above), so
        // - unlike those handlers - we have real post-action state to hash: matches
        // `ClickPlan.simulateAction`'s DROP_ONE/DROP_ALL branch (`sub`/`setItem` on the dropped
        // slot, which is what populates Java's `changedHashedItems` for a drop action) and the
        // emulatePost1_16Logic `carriedItem = simulatedCursor` (the cursor is untouched by a
        // drop, so this is just its current hash).
        let inv = self.player_inventory().read();
        let state_id = inv.state_id();
        let changed_slots = vec![(
            java_slot as i16,
            crate::item::hashing::hash_stack(inv.get_item(java_slot)),
        )];
        let carried_item = crate::item::hashing::hash_stack(inv.cursor());
        drop(inv);

        if drop_all {
            self.send_container_click_drop_stack(
                0,
                state_id,
                java_slot as i16,
                changed_slots,
                carried_item,
            );
        } else {
            self.send_container_click_drop_one(
                0,
                state_id,
                java_slot as i16,
                changed_slots,
                carried_item,
            );
        }
    }

    /// Request statistics from the Java server
    ///
    /// Sends a ServerboundClientCommandPacket with RequestStats action.
    pub fn request_statistics(&self) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::{
            ClientCommand, ServerboundClientCommandPacket,
        };

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                let mut client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet = ServerboundClientCommandPacket::new(ClientCommand::RequestStats);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundClientCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send statistics request: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot request statistics - not connected to Java server");
        }
    }

    /// Get the advanced tooltips setting
    ///
    /// When enabled, items show additional debug info (like F3+H on Java).
    pub fn advanced_tooltips(&self) -> bool {
        self.preferences_cache.read().advanced_tooltips()
    }

    /// Set the advanced tooltips setting
    pub fn set_advanced_tooltips(&self, enabled: bool) {
        self.preferences_cache
            .write()
            .set_advanced_tooltips(enabled);
    }

    /// Open the advancements menu
    ///
    /// Opens a form showing the player's advancement progress.
    pub fn open_advancements_menu(&self) {
        // Build and send the advancements form
        // The form shows completed and in-progress advancements
        let advancements = self.advancements_cache.build_form();
        self.send_simple_form(
            "Advancements",
            "Select an advancement category to view.",
            &advancements,
        );
    }

    /// Requests current gamerule values from the Java server, to show the settings-menu form.
    ///
    /// Ported from: `GameRuleHandler.requestGamerules()`. Triggered by the `/geyser gamerule`
    /// command. Shows a "downloading" waiting form after 500ms if the server hasn't replied yet
    /// (matches Java's comment: "otherwise, the waiting form shows up *after* the edit form if
    /// the server responds too quickly").
    pub fn request_gamerules(&self) {
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::{
            ClientCommand, ServerboundClientCommandPacket,
        };

        *self.game_rule_state.write() = crate::level::game_rule::GameRuleRequestState::Waiting;

        self.schedule_in_event_loop(std::time::Duration::from_millis(500), |session| {
            if *session.game_rule_state.read() == crate::level::game_rule::GameRuleRequestState::Waiting {
                session.show_gamerule_waiting_form();
            }
        });

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let packet =
                        ServerboundClientCommandPacket::new(ClientCommand::RequestGameRuleValues);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundClientCommandPacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to request gamerule values: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot request gamerule values - not connected to Java server");
        }
    }

    /// Shows the "downloading gamerules" waiting form.
    ///
    /// Ported from: `GameRuleHandler.showWaitingForm()`.
    pub fn show_gamerule_waiting_form(&self) {
        use crate::session::cache::FormResponse;

        let title = crate::translator::text::get_translation(
            "editGamerule.inGame.downloadingGamerules",
            &self.locale(),
        );

        let handler: crate::session::cache::FormResponseHandler = Box::new({
            let session = self.get_arc();
            move |response: FormResponse| {
                let Some(session) = session.clone() else { return };
                match response {
                    // Resend the waiting form only on submit; allow closing.
                    FormResponse::SimpleButton(_) | FormResponse::CustomData(_) | FormResponse::ModalChoice(_) => {
                        session.show_gamerule_waiting_form();
                    }
                    FormResponse::Cancelled => {
                        if *session.game_rule_state.read() != crate::level::game_rule::GameRuleRequestState::Shown {
                            *session.game_rule_state.write() =
                                crate::level::game_rule::GameRuleRequestState::NotRequested;
                        }
                    }
                }
            }
        });

        self.send_custom_form_with_handler(&title, &[], Some(handler));
    }

    /// Handles the Java server's response to a gamerule values request, building and sending
    /// the per-category gamerule settings-menu form.
    ///
    /// Ported from: `GameRuleHandler.onGamerulesReceived(ClientboundGameRuleValuesPacket)`.
    pub fn on_gamerules_received(
        &self,
        packet: &geyserite_protocol_java::packets::ClientboundGameRuleValuesPacket,
    ) {
        use crate::level::game_rule::{build_gamerule_menu, handle_update, GameRule, GameRuleRequestState};
        use crate::session::cache::FormResponse;

        if *self.game_rule_state.read() != GameRuleRequestState::Waiting {
            return;
        }
        *self.game_rule_state.write() = GameRuleRequestState::Shown;

        let mut values: Vec<(GameRule, String)> = Vec::with_capacity(packet.values.len());
        for (key, value) in &packet.values {
            let key_string = key.to_string();
            match GameRule::from_key(&key_string) {
                Some(rule) => values.push((rule, value.clone())),
                None => tracing::debug!("Unknown gamerule: {}", key_string),
            }
        }

        let locale = self.locale();
        let menu = build_gamerule_menu(&locale, &values);
        let title = crate::translator::text::get_translation(menu.title_key, &locale);

        // `menu.elements` interleaves category labels with rule components; the form response's
        // value array has one entry per element (labels included, as a null placeholder) - so
        // walk elements in lockstep with `ordered_rules`, only consuming a rule on non-label
        // positions. Matches the same label-skipping index convention as
        // `util::settings_utils::build_form_elements`'s response handler.
        let elements_is_label: Vec<bool> = menu
            .elements
            .iter()
            .map(|e| matches!(e, CustomFormElement::Label { .. }))
            .collect();
        let previous_by_rule: std::collections::HashMap<GameRule, String> =
            values.into_iter().collect();

        let handler: crate::session::cache::FormResponseHandler = Box::new({
            let session = self.get_arc();
            let ordered_rules = menu.ordered_rules.clone();
            move |response: FormResponse| {
                let Some(session) = session.clone() else { return };
                *session.game_rule_state.write() = GameRuleRequestState::NotRequested;

                let FormResponse::CustomData(form_values) = response else {
                    return;
                };

                let mut responses = std::collections::HashMap::new();
                let mut rule_idx = 0;
                for (i, is_label) in elements_is_label.iter().enumerate() {
                    if *is_label {
                        continue;
                    }
                    let Some(rule) = ordered_rules.get(rule_idx).copied() else {
                        break;
                    };
                    rule_idx += 1;

                    let (Some(form_value), Some(previous_value)) =
                        (form_values.get(i), previous_by_rule.get(&rule))
                    else {
                        continue;
                    };
                    if let Some((key, new_value)) = handle_update(rule, previous_value, form_value) {
                        responses.insert(key, new_value);
                    }
                }

                if session.op_permission_level() >= 2 && !responses.is_empty() {
                    session.send_set_gamerules(responses);
                }
            }
        });

        self.send_custom_form_with_handler(&title, &menu.elements, Some(handler));
    }

    /// Sends updated gamerule values to the Java server.
    ///
    /// Ported from: `GameRuleHandler.onGamerulesReceived`'s
    /// `session.sendDownstreamGamePacket(new ServerboundSetGameRulePacket(responses))` call.
    fn send_set_gamerules(&self, entries: std::collections::HashMap<String, String>) {
        use bytes::BytesMut;
        use geyserite_protocol_java::data::ResourceKey;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundSetGameRulePacket;

        let downstream = self.downstream.read();
        if let Some(ref ds) = *downstream {
            let client = ds.client();
            tokio::spawn(async move {
                let client_guard = client.lock().await;
                if client_guard.is_connected() {
                    let entries = entries
                        .into_iter()
                        .map(|(k, v)| (ResourceKey::parse(&k), v))
                        .collect();
                    let packet = ServerboundSetGameRulePacket::new(entries);
                    let mut buf = BytesMut::new();
                    packet.encode(&mut buf);
                    let raw =
                        RawPacket::new(ServerboundSetGameRulePacket::PACKET_ID, buf.freeze());
                    if let Err(e) = client_guard.send_raw(&raw) {
                        tracing::error!("Failed to send updated gamerules: {}", e);
                    }
                }
            });
        } else {
            tracing::warn!("Cannot send updated gamerules - not connected to Java server");
        }
    }
}

/// Chat text is never diagnostic output, regardless of address-logging configuration.
pub(crate) fn log_sent_chat_message(message_len: usize) {
    tracing::debug!("Sent chat message (message_len={message_len}, content=redacted)");
}

/// Commands can contain tokens or player-provided values, so diagnostics never include them.
pub(crate) fn log_command_delivery(command_len: usize, succeeded: bool) {
    if succeeded {
        tracing::debug!("Sent command (command_len={command_len}, content=redacted)");
    } else {
        tracing::error!("Failed to send command (command_len={command_len}, content=redacted)");
    }
}

impl GeyserConnection for GeyserSession {
    fn uuid(&self) -> Uuid {
        self.uuid.read().unwrap_or(Uuid::nil())
    }

    /// Returns None due to lifetime constraints in trait method signature.
    /// Use GeyserSession::xuid() directly for the actual XUID value.
    fn xuid(&self) -> Option<&str> {
        None
    }

    /// Returns empty string due to lifetime constraints in trait method signature.
    /// Use GeyserSession::name() directly for the actual player name.
    fn name(&self) -> &str {
        ""
    }

    fn protocol_version(&self) -> i32 {
        self.upstream.read().protocol_version()
    }

    fn is_connected(&self) -> bool {
        !self.is_closed()
    }

    /// Disconnect the session.
    ///
    // Reason parameter unused: disconnect packet is sent via async close() method
    // which handles proper cleanup and displays the disconnect message.
    fn disconnect(&self, _: &str) {
        self.closed.store(true, Ordering::Release);
        // Note: Actual disconnect is async, this just marks the session as closed
        // The async close() method should be called for proper cleanup
    }

    fn send_message(&self, message: &str) {
        use bedrock_protocol_rs::packet::TextPacket;

        let packet = TextPacket::system(message);
        self.send_packet(&packet);
    }
}

// ==================== Packet Capture (Debug) ====================

impl GeyserSession {
    /// Initialize packet capture if enabled in config
    #[cfg(feature = "packet-capture")]
    pub fn init_packet_capture(&self, config: &crate::config::PacketCaptureConfig) {
        use geyserite_debug::{timeline::ClientInfo, PacketRecorder};

        if !config.enabled {
            return;
        }

        let session_id = format!("session_{}", self.geyser_id);

        // The recorder retains only the negotiated protocol. Do not copy client
        // identity or network values across the capture boundary.
        let client_info = ClientInfo {
            username: None,
            address: "redacted".to_owned(),
            protocol_version: self.protocol_version(),
            platform: None,
            version: None,
        };

        match PacketRecorder::new(session_id, client_info, config.clone()) {
            Ok(recorder) => {
                tracing::info!("Metadata-only packet capture enabled");
                *self.packet_recorder.write() = Some(recorder);
            }
            Err(e) => {
                tracing::warn!("Failed to initialize packet capture: {}", e);
            }
        }
    }

    /// Get the packet recorder if enabled
    #[cfg(feature = "packet-capture")]
    pub fn packet_recorder(&self) -> Option<std::sync::Arc<geyserite_debug::PacketRecorder>> {
        self.packet_recorder.read().clone()
    }
}

/// Position of the single forced `UpdateBlockPacket` in [`GeyserSession::send_empty_chunk`]'s
/// `force_update` branch, split out so it's testable without a full session.
///
/// Matches Java: `DimensionUtils.finalizeDimensionSwitch`'s
/// `Vector3i.from(chunkX << 4, 80, chunkZ << 4)`.
fn force_update_block_position(chunk_x: i32, chunk_z: i32) -> (i32, i32, i32) {
    (chunk_x << 4, 80, chunk_z << 4)
}

/// Pure logic backing [`GeyserSession::debug_session_state_label`], split out so it's testable
/// without constructing a full session.
#[cfg(feature = "packet-capture")]
fn session_state_label(spawned: bool, logged_in: bool, logging_in: bool) -> &'static str {
    if spawned {
        "InGame"
    } else if logged_in || logging_in {
        "Configuration"
    } else {
        "Login"
    }
}

#[cfg(feature = "packet-capture")]
fn atomic_handshake_capture_metadata() -> (u32, &'static str) {
    use bedrock_protocol_rs::packet::VersionedPacket;
    (bedrock_protocol_rs::packet::ServerToClientHandshakePacket::packet_id(), "ServerToClientHandshake")
}

#[cfg(all(test, feature = "packet-capture"))]
mod atomic_handshake_capture_tests {
    use super::atomic_handshake_capture_metadata;
    use bedrock_protocol_rs::packet::{ServerToClientHandshakePacket, VersionedPacket};
    #[test]
    fn atomic_handshake_uses_the_normalized_egress_capture_identity() {
        assert_eq!(atomic_handshake_capture_metadata(), (ServerToClientHandshakePacket::packet_id(), "ServerToClientHandshake"));
    }
}

#[cfg(test)]
mod force_update_block_position_tests {
    use super::force_update_block_position;

    /// Regression test: before this fix, `send_empty_chunk`'s `force_update` parameter was
    /// entirely discarded (`_force_update: bool`), so the `UpdateBlockPacket` Java sends in
    /// `ChunkUtils.sendEmptyChunk`'s `if (forceUpdate)` branch was never sent at all. This
    /// pins the position math for that packet.
    #[test]
    fn matches_java_chunk_shift_and_fixed_y() {
        assert_eq!(force_update_block_position(0, 0), (0, 80, 0));
        assert_eq!(force_update_block_position(1, 0), (16, 80, 0));
        assert_eq!(force_update_block_position(0, 1), (0, 80, 16));
        assert_eq!(force_update_block_position(-1, -1), (-16, 80, -16));
        assert_eq!(force_update_block_position(3, -2), (48, 80, -32));
    }
}

#[cfg(test)]
mod bedrock_position_precision_tests {
    use super::decimal_f32_as_f64;
    use crate::entity::player::PLAYER_OFFSET;

    #[test]
    fn player_offset_matches_bedrock_26_23() {
        assert_eq!(PLAYER_OFFSET, 1.62001_f32);
        assert_eq!(decimal_f32_as_f64(PLAYER_OFFSET), 1.62001_f64);
        assert_ne!(PLAYER_OFFSET as f64, 1.62001_f64);
    }

    #[test]
    fn float_positions_are_promoted_through_decimal_text() {
        let value = -60.000004_f32;
        assert_eq!(decimal_f32_as_f64(value), -60.000004_f64);
        assert_ne!(decimal_f32_as_f64(value), value as f64);
    }
}

#[cfg(test)]
mod form_send_lifecycle_tests {
    use super::{can_send_cached_forms, should_fire_disconnect_event, should_prepare_configuration_form};

    #[test]
    fn forms_wait_for_inventory_close_and_client_initialization() {
        assert!(!can_send_cached_forms(true, true));
        assert!(!can_send_cached_forms(false, false));
        assert!(!can_send_cached_forms(true, false));
        assert!(can_send_cached_forms(false, true));
    }

    #[test]
    fn configuration_form_prep_only_runs_for_non_dialog_forms_in_config_phase() {
        assert!(should_prepare_configuration_form(false, true));
        assert!(!should_prepare_configuration_form(true, true));
        assert!(!should_prepare_configuration_form(false, false));
        assert!(!should_prepare_configuration_form(true, false));
    }

    #[test]
    fn disconnect_event_requires_both_auth_chain_and_client_data() {
        assert!(should_fire_disconnect_event(true, true));
        assert!(!should_fire_disconnect_event(true, false));
        assert!(!should_fire_disconnect_event(false, true));
        assert!(!should_fire_disconnect_event(false, false));
    }
}

#[cfg(all(test, feature = "packet-capture"))]
mod session_state_label_tests {
    use super::session_state_label;

    #[test]
    fn pre_login_is_login() {
        assert_eq!(session_state_label(false, false, false), "Login");
    }

    #[test]
    fn logging_in_but_not_yet_logged_in_is_configuration() {
        assert_eq!(session_state_label(false, false, true), "Configuration");
    }

    #[test]
    fn logged_in_but_not_yet_spawned_is_configuration() {
        assert_eq!(session_state_label(false, true, false), "Configuration");
    }

    #[test]
    fn spawned_is_in_game_regardless_of_login_flags() {
        assert_eq!(session_state_label(true, true, false), "InGame");
        assert_eq!(session_state_label(true, false, false), "InGame");
    }
}

#[cfg(test)]
mod entity_identifiers_tests {
    use super::*;
    use bedrock_protocol_rs::packet::{AvailableEntityIdentifiersPacket, VersionedPacket};
    use bedrock_protocol_rs::types::VarIntWrite;
    use bytes::BytesMut;

    static ENTITY_IDENTIFIERS: &[u8] =
        include_bytes!("../../../../resources/bedrock/entity_identifiers.dat");

    #[test]
    fn test_entity_identifiers_serialization() {
        println!(
            "ENTITY_IDENTIFIERS length: {} bytes",
            ENTITY_IDENTIFIERS.len()
        );
        assert!(
            !ENTITY_IDENTIFIERS.is_empty(),
            "ENTITY_IDENTIFIERS should not be empty"
        );

        let packet = AvailableEntityIdentifiersPacket::with_data(ENTITY_IDENTIFIERS.to_vec());
        println!(
            "Packet identifiers length: {} bytes",
            packet.identifiers.len()
        );

        let mut buf = BytesMut::new();
        buf.write_unsigned_var_int(AvailableEntityIdentifiersPacket::packet_id());

        let result = packet.serialize(&mut buf, 776);
        assert!(
            result.is_ok(),
            "Serialization should succeed: {:?}",
            result.err()
        );

        println!("Serialized buffer length: {} bytes", buf.len());
        println!("First 20 bytes: {:02X?}", &buf[..buf.len().min(20)]);

        // Packet ID 119 should be serialized as VarInt = 0x77
        assert_eq!(buf[0], 0x77, "First byte should be packet ID 119 (0x77)");
    }
}
