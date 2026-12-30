//! The behavior of the entity classes
//!
//! Every class of `org/geysermc/geyser/entity/type` is a struct that holds its own state and its
//! parent class. A method that a class doesn't have is looked up in its parent, which is the
//! inheritance of Java: `self.parent.x(..)` is `super.x(..)`, and `cx.class().x(..)` calls the
//! method of the actual class of the entity.
//!
//! Ported from: org/geysermc/geyser/entity/type/Leashable.java
//! Ported from: org/geysermc/geyser/entity/type/Tickable.java
//! Ported from: org/geysermc/geyser/entity/type/living/CreatureEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/FlyingEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/GolemEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantIntHolder.java

use std::any::Any;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, EntityEventPacket, EntityEventType, LevelEventPacket, PlaySoundPacket,
};
use bedrock_protocol_rs::types::{EntityDataValue, ItemData, ParticleType};
use geyserite_api::EntityPropertyValue;
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::clientbound::Direction;
use geyserite_protocol_java::packets::serverbound::Hand;
use geyserite_protocol_java::packets::ItemStackJava;
use parking_lot::Mutex;

use super::definitions::vanilla_identifier;
use super::{
    send_dirty_entity_properties, BedrockAttribute, Entity, EntityBase, EntityFlag, EquipmentSlot, GeyserAttributeType,
    Pose, Vec3f,
};
use crate::inventory::GeyserItemStack;
use crate::origin::Shift;
use crate::registry::java::RegistryUnit;
use crate::session::cache::tags::Tag;
use crate::session::GeyserSession;
use crate::translator::protocol::java::update_attributes::JavaAttribute;
use crate::util::{InteractionResult, InteractiveTag};

#[macro_use]
mod macros;

mod decoration;
mod entity;
mod items;
pub mod living;
mod player;
pub mod projectile;
pub mod variants;
pub mod vehicle;

pub use decoration::*;
pub use entity::{stop_riding, Root};
pub use player::{AvatarEntity, MannequinEntity, PlayerClass, SessionPlayerClass};

pub type FoodTag = Tag<RegistryUnit>;

/// The entity a method works on, and the session that sees it.
#[derive(Clone, Copy)]
pub struct Cx<'a> {
    pub session: &'a GeyserSession,
    pub entity: &'a dyn Entity,
}

/// Where an entity looks at
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rotation {
    pub yaw: f32,
    pub pitch: f32,
    pub head_yaw: f32,
}

entity_methods! {
    /// Sets what Bedrock has to know about a new entity.
    fn initialize_metadata(cx) { entity::initialize_metadata(cx) }
    /// Adds the entity on Bedrock.
    fn spawn(cx) { entity::spawn(cx) }
    fn add_spawn_data(_cx, _packet: &mut AddEntityPacket) {}
    /// Removes the entity from Bedrock.
    fn despawn(cx) { entity::despawn(cx) }

    /// Moves everything it knows, but not what the client knows. Only for [`crate::origin`].
    fn shift(cx, by: Shift) { cx.base().set_position(by.vec(cx.base().position())) }
    /// Shows it at its new place after that.
    fn show_again(cx) { entity::show_again(cx) }
    /// Adds the entity on Bedrock, which already had it.
    fn spawn_again(cx) { cx.class().spawn(cx) }

    fn tick(_cx) {}
    /// Like `tick`, but also while the server is frozen
    fn draw_tick(_cx) {}

    fn move_relative(cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        cx.class().move_relative_raw(cx, delta, rotation, on_ground);
    }
    fn move_relative_raw(cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        entity::move_relative_raw(cx, delta, rotation, on_ground);
    }
    fn move_absolute(cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        cx.class().move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }
    fn move_absolute_raw(cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        entity::move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }
    fn update_position_and_rotation(cx, delta: Vec3f, yaw: f32, pitch: f32, on_ground: bool) {
        cx.class().move_relative(cx, delta, Rotation { yaw, pitch, head_yaw: cx.base().head_yaw() }, on_ground);
    }
    fn update_rotation(cx, yaw: f32, pitch: f32, on_ground: bool) {
        cx.class().update_position_and_rotation(cx, Vec3f::zero(), yaw, pitch, on_ground);
    }
    fn update_head_look_rotation(cx, head_yaw: f32) {
        let rotation = Rotation { head_yaw, ..cx.rotation() };
        cx.class().move_relative_raw(cx, Vec3f::zero(), rotation, cx.base().is_on_ground());
    }
    /// Moves a projectile or something else that is simulated every tick.
    fn move_absolute_immediate(cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        cx.class().move_absolute_raw(cx, position, rotation, on_ground, teleported);
    }
    fn set_yaw(cx, yaw: f32) { cx.base().set_yaw(yaw) }
    fn set_pitch(cx, pitch: f32) { cx.base().set_pitch(pitch) }
    fn set_head_yaw(cx, head_yaw: f32) { cx.base().set_head_yaw(head_yaw) }
    fn set_motion(cx, motion: Vec3f) { cx.base().set_motion(motion) }
    /// The motion that Bedrock should know
    fn motion(cx) -> Vec3f { cx.base().motion() }
    /// Pitch, yaw and head yaw
    fn bedrock_rotation(cx) -> Vec3f { cx.base().bedrock_rotation() }
    fn should_lerp(_cx) -> bool { false }
    // What a projectile is slowed down by every tick
    fn gravity(_cx) -> f32 { 0.0 }
    fn drag(_cx) -> f32 { 1.0 }
    fn is_in_water(cx) -> bool { crate::level::block::get_water_level(cx.block_at(cx.base().position())).is_some() }

    /// The size for everything that sits on the entity
    fn bounding_box_width(cx) -> f32 { cx.base().bounding_box_width() }
    fn bounding_box_height(cx) -> f32 { cx.base().bounding_box_height() }

    /// Sends the changed metadata.
    fn update_bedrock_metadata(cx) { super::send_dirty_entity_data(cx.session, cx.entity) }
    /// Hides the entity from the player who looks through its eyes, or shows it again. Its flags
    /// stay the same.
    fn send_spectate_invisible(cx, hidden: bool) { entity::send_spectate_invisible(cx, hidden) }
    fn set_flags(cx, flags: i8) { entity::set_flags(cx, flags) }
    fn set_invisible(cx, invisible: bool) { cx.set_flag(EntityFlag::Invisible, invisible) }
    fn set_sneaking(cx, sneaking: bool) { cx.set_flag(EntityFlag::Sneaking, sneaking) }
    fn set_air_supply(cx, amount: i32) { cx.base().set_air_supply(amount) }
    fn max_air(_cx) -> i16 { 300 }
    fn set_custom_name(cx, name: Option<String>) { entity::set_custom_name(cx, name) }
    fn set_custom_name_visible(cx, visible: bool) { entity::set_custom_name_visible(cx, visible) }
    fn set_gravity(cx, no_gravity: bool) { cx.set_flag(EntityFlag::HasGravity, !no_gravity) }
    fn set_pose(cx, pose: Pose) { entity::set_pose(cx, pose) }
    fn set_dimensions_from_pose(cx, _pose: Pose) {
        cx.set_dimensions(cx.definition().width, cx.definition().height);
    }
    /// Returns how frozen the entity is, from 0 to 1.
    fn set_freezing(cx, ticks: i32) -> f32 { entity::set_freezing(cx, ticks) }
    fn is_shaking(_cx) -> bool { false }
    fn does_jump_dismount(_cx) -> bool { true }
    fn set_vehicle(cx, vehicle: Option<u64>) { cx.base().set_vehicle(vehicle) }
    /// Called after the entities that ride this one changed
    fn passengers_changed(_cx) {}

    fn is_alive(cx) -> bool { cx.base().is_valid() }
    /// The button Bedrock shows while looking at the entity. Must not change anything.
    fn test_interaction(cx, hand: Hand) -> InteractiveTag { entity::test_interaction(cx, hand) }
    /// What Java would do on an interaction, to know if the other hand has to be tried as well
    fn interact(cx, hand: Hand) -> InteractionResult { entity::interact(cx, hand) }
    fn interact_at(_cx, _hand: Hand) -> InteractionResult { InteractionResult::Pass }

    // Leashable
    fn can_be_leashed(_cx) -> bool { true }
    /// Only stores and shows it, use `Cx::set_leash_holder`
    fn set_leash_holder_id(_cx, _holder: i64) {}

    // LivingEntity
    fn equipment(_cx, _slot: EquipmentSlot) -> GeyserItemStack { GeyserItemStack::EMPTY }
    fn set_equipment(_cx, _slot: EquipmentSlot, _item: GeyserItemStack) {}
    fn update_saddled(_cx, _saddled: bool) {}
    fn update_armor(_cx) {}
    /// How Bedrock should see an item in this slot
    fn translate_equipment(cx, item: &GeyserItemStack, _slot: EquipmentSlot) -> ItemData { cx.item_data(item) }
    fn update_main_hand(_cx) {}
    fn update_off_hand(_cx) {}
    fn can_use_slot(_cx, _slot: EquipmentSlot) -> bool { true }
    fn use_arm_swing_attack(_cx) -> bool { false }
    fn set_health(_cx, _health: f32) {}
    fn health(_cx) -> f32 { 0.0 }
    fn max_health(_cx) -> f32 { 0.0 }
    fn update_attribute(_cx, _attribute: &JavaAttribute, _bedrock: &mut Vec<BedrockAttribute>) {}
    fn calculate_attribute(_cx, kind: GeyserAttributeType, value: f32) -> Option<BedrockAttribute> {
        BedrockAttribute::from_type(kind, value)
    }
    fn set_living_entity_flags(_cx, _flags: i8) {}
    fn show_absorption(_cx, _hearts: f32) {}
    fn set_bed_position(_cx, _position: Option<(i32, i32, i32)>) {}

    // Single classes that others inherit from
    fn set_thrown_item(_cx, _item: ItemStackJava) {}
    fn set_direction(_cx, _direction: Direction) {}
    fn set_custom_block(_cx, _java_state: i32) {}
    fn set_custom_block_offset(_cx, _offset: i32) {}
    fn set_cube_scale(_cx, _size: i32) {}
    fn set_horse_flags(_cx, _flags: i8) {}
    fn set_tameable_flags(_cx, _flags: i8) {}

    // MobEntity
    fn set_mob_flags(_cx, _flags: i8) {}
    fn is_enemy(_cx) -> bool { false }
    fn test_mob_interaction(_cx, _hand: Hand, _item: &GeyserItemStack) -> InteractiveTag { InteractiveTag::None }
    fn mob_interact(_cx, _hand: Hand, _item: &GeyserItemStack) -> InteractionResult { InteractionResult::Pass }

    // AgeableEntity and AnimalEntity
    fn set_baby(_cx, _baby: bool) {}
    fn is_baby(cx) -> bool { cx.flag(EntityFlag::Baby) }
    fn adult_size(_cx) -> f32 { 1.0 }
    fn baby_size(_cx) -> f32 { 0.5 }
    /// The items the animal eats
    fn food_tag(_cx) -> Option<FoodTag> { None }
}

impl dyn EntityClass {
    /// The part of this class that is a `T`, if it inherits from it. `instanceof` in Java.
    pub fn find<T: EntityClass>(&self) -> Option<&T> {
        let mut class = self;
        loop {
            let any: &dyn Any = class;
            if let Some(found) = any.downcast_ref() {
                return Some(found);
            }
            class = class.parent()?;
        }
    }

    pub fn is<T: EntityClass>(&self) -> bool {
        self.find::<T>().is_some()
    }
}

/// A field of an entity class, as entities are shared
#[derive(Default)]
pub struct Field<T>(Mutex<T>);

impl<T: Clone> Field<T> {
    pub fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    pub fn get(&self) -> T {
        self.0.lock().clone()
    }

    pub fn set(&self, value: T) {
        *self.0.lock() = value;
    }

    /// Returns the value before.
    pub fn replace(&self, value: T) -> T {
        std::mem::replace(&mut *self.0.lock(), value)
    }
}

impl<T> Field<T> {
    /// Changes the value. The entity must not be used inside of the function.
    pub fn with<R>(&self, change: impl FnOnce(&mut T) -> R) -> R {
        change(&mut self.0.lock())
    }
}

impl<'a> Cx<'a> {
    pub fn new(session: &'a GeyserSession, entity: &'a dyn Entity) -> Self {
        Self { session, entity }
    }

    pub fn base(self) -> &'a EntityBase {
        self.entity.base()
    }

    pub fn class(self) -> &'a dyn EntityClass {
        self.entity.class()
    }

    pub fn definition(self) -> &'static super::EntityDefinition {
        self.entity.definition()
    }

    pub fn java_type(self) -> EntityType {
        self.definition().entity_type
    }

    pub fn flag(self, flag: EntityFlag) -> bool {
        self.base().get_flag(flag)
    }

    pub fn set_flag(self, flag: EntityFlag, value: bool) {
        self.base().set_flag(flag, value);
    }

    pub fn put(self, id: u32, value: EntityDataValue) {
        self.base().set_entity_data(id, value);
    }

    pub fn put_int(self, id: u32, value: i32) {
        self.put(id, EntityDataValue::Int(value));
    }

    pub fn put_byte(self, id: u32, value: i8) {
        self.put(id, EntityDataValue::Byte(value));
    }

    pub fn put_float(self, id: u32, value: f32) {
        self.put(id, EntityDataValue::Float(value));
    }

    pub fn put_long(self, id: u32, value: i64) {
        self.put(id, EntityDataValue::Long(value));
    }

    pub fn put_vector(self, id: u32, value: Vec3f) {
        self.put(id, EntityDataValue::Vector3f(value.x, value.y, value.z));
    }

    /// Sets a property of Bedrock and tells the client, before anything else that has changed.
    pub fn set_property(self, name: &str, value: EntityPropertyValue) {
        self.prepare_property(name, value);
        send_dirty_entity_properties(self.session, self.entity);
    }

    /// Sets a property of Bedrock, which the definition of the entity has to declare. It is sent with
    /// the next data of the entity.
    pub fn prepare_property(self, name: &str, value: EntityPropertyValue) {
        if let Err(error) = self.base().update_entity_property(&vanilla_identifier(name), Some(value)) {
            tracing::debug!("Can't set the property {name} of {}: {error}", self.java_type().name());
        }
    }

    pub fn set_enum_property(self, name: &str, value: &str) {
        self.set_property(name, EntityPropertyValue::Enum(value.to_string()));
    }

    /// Sets the value that Java knows by its number. New ones of Java are shown as the first.
    pub fn set_property_by_id(self, name: &str, values: &[&str], id: i32) {
        let value = usize::try_from(id).ok().and_then(|id| values.get(id)).unwrap_or(&values[0]);
        self.set_enum_property(name, value);
    }

    /// The state of the block at a position
    pub fn block_at(self, position: Vec3f) -> i32 {
        let (x, y, z) = position.block();
        self.session.get_block_at(x, y, z)
    }

    pub fn show_particle(self, particle: ParticleType, position: Vec3f, data: i32) {
        let Vec3f { x, y, z } = position;
        match LevelEventPacket::particle_type(particle, x, y, z, data, self.session.protocol_version()) {
            Ok(packet) => {
                self.session.send_packet(&packet);
            }
            Err(error) => tracing::debug!("Can't show a particle: {error}"),
        }
    }

    /// Where Bedrock has the entity. The player is already at the target of a teleport.
    pub fn bedrock_position(self) -> Vec3f {
        let player = self.session.player_entity();
        if self.base().geyser_id() == player.geyser_id() {
            player.bedrock_position(self.session)
        } else {
            self.entity.bedrock_position()
        }
    }

    pub fn play_sound(self, sound: &str, volume: f32, pitch: f32) {
        self.session.send_packet(&PlaySoundPacket {
            sound: sound.to_string(),
            position: self.bedrock_position().into(),
            volume,
            pitch,
            ..Default::default()
        });
    }

    pub fn rotation(self) -> Rotation {
        let Vec3f { x: pitch, y: yaw, z: head_yaw } = self.base().bedrock_rotation();
        Rotation { yaw, pitch, head_yaw }
    }

    /// Another entity that Bedrock knows by this id. The session player isn't one.
    pub fn entity_by_geyser_id(self, id: u64) -> Option<Arc<dyn Entity>> {
        self.session.entity_cache().read().get_entity_by_geyser_id(id)
    }

    pub fn has_passengers(self) -> bool {
        !self.base().passengers().is_empty()
    }

    /// Whether the session player rides and controls this entity
    pub fn is_ridden_by_player(self) -> bool {
        self.base().passengers().first() == Some(&self.session.player_entity().geyser_id())
    }

    pub fn is_alive(self) -> bool {
        self.class().is_alive(self)
    }

    /// Tells the client which button to show for this entity
    ///
    /// Ported from: `InteractiveTagManager` and `BedrockInteractTranslator`
    pub fn update_interactive_tag(self) {
        let tag = [Hand::MainHand, Hand::OffHand]
            .into_iter()
            .map(|hand| self.class().test_interaction(self, hand))
            .find(|tag| *tag != InteractiveTag::None)
            .unwrap_or(InteractiveTag::None);
        self.session.player_entity().set_interact_text(tag.value());
        self.session.update_player_metadata();
    }

    pub fn play_entity_event(self, event: EntityEventType, data: i32) {
        self.session.send_packet(&EntityEventPacket::new(self.entity.geyser_id(), event, data));
    }
}
