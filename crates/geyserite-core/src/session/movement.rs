//! What the body of the player does: their pose, sneaking, blocking, abilities and teleports
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    Ability, AbilityCommandPermission, AbilityLayer, AbilityLayerType, AbilityPlayerPermission,
    SetEntityMotionPacket, UpdateAbilitiesPacket, UpdateAdventureSettingsPacket,
    UpdateClientInputLocksPacket,
};
use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundUseItemPacket};
use parking_lot::Mutex;

use super::cache::{InputCache, TeleportCache, TeleportType};
use super::GeyserSession;
use crate::entity::class::Cx;
use crate::entity::player::PLAYER_OFFSET;
use crate::entity::vehicle::{self, VehicleController};
use crate::entity::{Entity, EntityFlag, Pose, Vec3f};
use crate::input::InputLocksFlag;
use crate::inventory::{GeyserItemStack, InventoryHolderRef, PlayerInventory};
use crate::level::physics::{BoundingBox, CollisionManager};

const CREATIVE: u32 = 1;
const ADVENTURE: u32 = 2;
const SPECTATOR: u32 = 3;

/// No swing animation plays
const NO_SWING: i32 = -1;

pub(super) struct MovementState {
    collision_manager: CollisionManager,
    input_cache: InputCache,
    pose: Mutex<Pose>,
    unconfirmed_teleport: Mutex<Option<TeleportCache>>,
    /// The player goes through blocks, which only happens in the void
    no_clip: AtomicBool,
    /// How long the current swing animation plays already
    arm_animation_ticks: AtomicI32,
    input_locks: Mutex<InputLocks>,
}

#[derive(Default)]
struct InputLocks {
    flags: u32,
    changed: bool,
}

impl Default for MovementState {
    fn default() -> Self {
        Self {
            collision_manager: CollisionManager::new(),
            input_cache: InputCache::default(),
            pose: Mutex::new(Pose::Standing),
            unconfirmed_teleport: Mutex::default(),
            no_clip: AtomicBool::new(false),
            arm_animation_ticks: AtomicI32::new(NO_SWING),
            input_locks: Mutex::default(),
        }
    }
}

impl GeyserSession {
    pub fn collision_manager(&self) -> &CollisionManager {
        &self.movement.collision_manager
    }

    pub fn input_cache(&self) -> &InputCache {
        &self.movement.input_cache
    }

    pub fn is_spectator(&self) -> bool {
        self.game_mode() == SPECTATOR
    }

    pub fn pose(&self) -> Pose {
        *self.movement.pose.lock()
    }

    pub fn set_pose(&self, pose: Pose) {
        *self.movement.pose.lock() = pose;
    }

    /// How far the eyes are above the feet
    pub fn eye_height(&self) -> f32 {
        match self.pose() {
            Pose::Sneaking => 1.27,
            Pose::Swimming | Pose::FallFlying | Pose::SpinAttack => 0.4,
            Pose::Sleeping => 0.2,
            _ => PLAYER_OFFSET,
        }
    }

    pub fn no_clip(&self) -> bool {
        self.movement.no_clip.load(Ordering::Acquire)
    }

    pub fn set_no_clip(&self, no_clip: bool) {
        if self.movement.no_clip.swap(no_clip, Ordering::AcqRel) != no_clip {
            self.send_adventure_settings();
        }
    }

    /// Starts to fly or land, and tells the Java server
    pub fn change_flying(&self, flying: bool) {
        self.set_flying(flying);
        self.send_player_abilities_flying(flying);
    }

    /// Tells the client what the player is allowed to do
    pub fn send_adventure_settings(&self) {
        let is_spectator = self.is_spectator();
        let game_mode = self.game_mode();
        // Players with permissions get a menu for commands on mobile, and can destroy command blocks
        let is_operator = self.op_permission_level() >= 2;

        self.send_packet(
            &UpdateAdventureSettingsPacket::new()
                .with_immutable_world(game_mode == ADVENTURE || is_spectator)
                .with_auto_jump(true),
        );

        if is_spectator && !self.flying() {
            // Spectators can't land
            self.change_flying(true);
        }

        let mut base = AbilityLayer::new(AbilityLayerType::Base);
        for &ability in Ability::ALL {
            let has_ability = match ability {
                Ability::Build | Ability::Mine => true,
                // Without it players can't drop items
                Ability::DoorsAndSwitches => true,
                // Without it lecterns don't work
                Ability::OpenContainers => true,
                Ability::MayFly => self.can_fly(),
                // Otherwise the client takes items away
                Ability::Instabuild => game_mode == CREATIVE,
                Ability::NoClip => self.no_clip() && !is_spectator,
                // Otherwise players can change the game mode in the settings, without a packet
                Ability::OperatorCommands => is_operator,
                Ability::Flying => self.flying(),
                _ => false,
            };
            base.set_ability(ability, true, has_ability);
        }
        base.fly_speed = self.fly_speed();
        base.vertical_fly_speed = 1.0;
        // The client doesn't move at all anymore after a speed of 0
        base.walk_speed = if self.walk_speed() == 0.0 { 0.01 } else { self.walk_speed() };

        let mut packet = UpdateAbilitiesPacket::new(self.player_entity().geyser_id() as i64)
            .with_player_permission(if is_operator {
                AbilityPlayerPermission::Operator
            } else {
                AbilityPlayerPermission::Member
            })
            .with_command_permission(if is_operator {
                AbilityCommandPermission::GameDirectors
            } else {
                AbilityCommandPermission::Any
            });
        if is_spectator {
            packet = packet.add_layer(spectator_layer());
        }
        self.send_packet(&packet.add_layer(base));
    }

    /// How long the current swing animation plays already, -1 without one
    pub fn arm_animation_ticks(&self) -> i32 {
        self.movement.arm_animation_ticks.load(Ordering::Acquire)
    }

    /// The player swung their arm, which stops them from blocking
    pub fn activate_arm_animation_ticking(&self) {
        self.movement.arm_animation_ticks.store(0, Ordering::Release);
        if self.disable_blocking() {
            self.player_entity().update_bedrock_metadata(self);
        }
    }

    pub(super) fn tick_arm_animation(&self) {
        let ticks = self.arm_animation_ticks();
        if ticks < 0 {
            return;
        }
        let duration = {
            let effects = self.effect_cache().read();
            let haste = effects.haste().max(effects.conduit_power());
            if haste > 0 { 6 - haste } else { 6 + effects.mining_fatigue().max(0) * 2 }
        };
        if ticks + 1 < duration {
            self.movement.arm_animation_ticks.store(ticks + 1, Ordering::Release);
            return;
        }
        if self.sneaking() && self.attempt_to_block() {
            self.player_entity().update_bedrock_metadata(self);
        }
        self.movement.arm_animation_ticks.store(NO_SWING, Ordering::Release);
    }

    pub fn start_sneaking(&self, update_metadata: bool) {
        // Bedrock doesn't raise the shield during a swing either
        if self.arm_animation_ticks() < 0 {
            self.attempt_to_block();
        }
        self.change_sneaking(true, update_metadata);
    }

    pub fn stop_sneaking(&self, update_metadata: bool) {
        self.disable_blocking();
        self.change_sneaking(false, update_metadata);
    }

    fn change_sneaking(&self, sneaking: bool, update_metadata: bool) {
        self.set_sneaking(sneaking);
        let player = self.player_entity();
        player.base().set_flag(EntityFlag::Sneaking, sneaking);
        self.collision_manager().update_scaffolding_flags(self, false);
        if update_metadata {
            player.update_bedrock_metadata(self);
        }

        // What a click on a horse does depends on it
        let entity = self
            .mouseover_entity()
            .and_then(|id| self.entity_cache().read().get_entity_by_geyser_id(id));
        if let Some(entity) = entity {
            Cx::new(self, entity.as_ref()).update_interactive_tag();
        }
    }

    /// Raises a shield in one of the hands. Returns `false` if there is none.
    pub fn attempt_to_block(&self) -> bool {
        let player = self.player_entity();
        if player.is_inside_scaffolding() {
            return false;
        }
        let (main_hand, off_hand) = {
            let inventory = self.player_inventory().read();
            (inventory.item_in_hand().clone(), inventory.offhand().clone())
        };
        let shield = [(Hand::MainHand, main_hand), (Hand::OffHand, off_hand)]
            .into_iter()
            .find(|(_, item)| self.is_shield(item) && !self.world_cache().has_cooldown(self, item));
        let Some((hand, _)) = shield else { return false };
        self.use_item(hand);
        player.base().set_flag(EntityFlag::Blocking, true);
        true
    }

    /// Lowers the shield. Returns whether it was raised.
    fn disable_blocking(&self) -> bool {
        let base = self.player_entity().base();
        if !base.get_flag(EntityFlag::Blocking) {
            return false;
        }
        self.release_item();
        base.set_flag(EntityFlag::Blocking, false);
        true
    }

    pub fn is_shield(&self, item: &GeyserItemStack) -> bool {
        self.item_mappings()
            .get_mapping(item.java_id())
            .is_some_and(|mapping| mapping.java_identifier == "minecraft:shield")
    }

    /// Uses the item in a hand where the player looks, like a bow or food
    pub fn use_item(&self, hand: Hand) {
        let player = self.player_entity();
        self.use_item_towards(hand, player.java_yaw(), player.base().pitch());
    }

    /// Uses the item in a hand where the player tapped on the screen
    pub fn use_item_at_touch(&self, hand: Hand) {
        let (pitch, yaw) = self.player_entity().interact_rotation();
        self.use_item_towards(hand, yaw, pitch);
    }

    fn use_item_towards(&self, hand: Hand, yaw: f32, pitch: f32) {
        if self.player_entity().base().get_flag(EntityFlag::UsingItem) {
            return;
        }
        // A player who uses something else stops to use the shield
        self.disable_blocking();

        // The player still holds the button from loading the crossbow, that should not fire it
        if hand == Hand::MainHand && self.take_just_charged_projectiles() {
            // The client already fired it
            let slot = PlayerInventory::HOTBAR_START + self.player_inventory().read().held_item_slot();
            InventoryHolderRef::Player.update_slot(self, slot as i32);
            return;
        }

        let sequence = self.world_cache().next_prediction_sequence();
        self.send_java(ServerboundUseItemPacket::PACKET_ID, |buf| {
            ServerboundUseItemPacket::new(hand, sequence, yaw, pitch).encode(buf);
        });
    }

    /// Changes what the player may press. Call [`Self::update_input_locks`] to send it.
    pub fn set_input_lock(&self, flag: InputLocksFlag, locked: bool) {
        let mut locks = self.movement.input_locks.lock();
        let flags = if locked { locks.flags | flag.offset() } else { locks.flags & !flag.offset() };
        locks.changed |= flags != locks.flags;
        locks.flags = flags;
    }

    pub fn update_input_locks(&self) {
        let flags = {
            let mut locks = self.movement.input_locks.lock();
            if !std::mem::take(&mut locks.changed) {
                return;
            }
            locks.flags
        };
        self.send_packet(&UpdateClientInputLocksPacket {
            lock_component_data: flags,
            server_position: self.player_entity().bedrock_position(self).into(),
        });
    }

    /// The teleport the client did not do yet. Its movement does not count until then.
    pub fn unconfirmed_teleport(&self) -> Option<TeleportCache> {
        self.movement.unconfirmed_teleport.lock().clone()
    }

    pub fn set_unconfirmed_teleport(&self, teleport: Option<TeleportCache>) {
        *self.movement.unconfirmed_teleport.lock() = teleport;
    }

    /// Checks if the client arrived at the target of the last teleport, and sends it again if that
    /// takes too long
    pub fn confirm_teleport(&self, position: Vec3f) {
        let teleport = {
            let mut unconfirmed = self.movement.unconfirmed_teleport.lock();
            let Some(teleport) = unconfirmed.as_mut() else { return };
            if teleport.can_confirm(position) {
                *unconfirmed = None;
                return;
            }
            if !teleport.should_resend() {
                return;
            }
            teleport.clone()
        };
        tracing::debug!(?teleport, "The client did not teleport, sending it again");
        let player = self.player_entity();
        player.move_absolute(
            self,
            teleport.position,
            teleport.yaw,
            teleport.pitch,
            player.base().head_yaw(),
            player.base().is_on_ground(),
            true,
        );
        if teleport.teleport_type == TeleportType::KeepVelocity {
            self.send_packet(&SetEntityMotionPacket::new(
                player.geyser_id(),
                teleport.velocity.into(),
            ));
        }
    }

    /// The vehicle of the player, if we move it because the client doesn't do that itself
    pub fn simulated_vehicle(&self) -> Option<Arc<dyn Entity>> {
        self.player_entity()
            .vehicle_entity(self)
            .filter(|entity| vehicle::should_simulate(self, entity.as_ref()))
    }

    pub fn with_mounted_vehicle<T>(&self, get: impl FnOnce(&VehicleController) -> T) -> Option<T> {
        self.mounted_vehicle.read().as_deref().map(get)
    }

    pub fn simulated_vehicle_box(&self) -> Option<BoundingBox> {
        self.simulated_vehicle()?;
        self.with_mounted_vehicle(|vehicle| vehicle.component().bounding_box)
    }

    /// The box that moves through the world: the one of the vehicle if we simulate it, otherwise
    /// the one of the player
    pub fn active_bounding_box(&self) -> BoundingBox {
        self.simulated_vehicle_box()
            .unwrap_or_else(|| self.collision_manager().player_bounding_box())
    }

    pub fn update_active_bounding_box(&self, update: impl FnOnce(&mut BoundingBox)) {
        let mut bounding_box = self.active_bounding_box();
        update(&mut bounding_box);
        if self.simulated_vehicle().is_some() {
            if let Some(vehicle) = self.mounted_vehicle.write().as_mut() {
                vehicle.component_mut().bounding_box = bounding_box;
            }
        } else {
            self.collision_manager().set_player_bounding_box(bounding_box);
        }
    }
}

/// The game sends only these, all of them cause problems with the zoom
fn spectator_layer() -> AbilityLayer {
    let mut layer = AbilityLayer::new(AbilityLayerType::Spectator);
    for (ability, has_ability) in [
        (Ability::Build, false),
        (Ability::Mine, false),
        (Ability::DoorsAndSwitches, false),
        (Ability::OpenContainers, false),
        (Ability::AttackPlayers, false),
        (Ability::AttackMobs, false),
        (Ability::Invulnerable, true),
        (Ability::Flying, true),
        (Ability::MayFly, false),
        (Ability::Instabuild, false),
        (Ability::NoClip, true),
    ] {
        layer.set_ability(ability, true, has_ability);
    }
    layer
}
