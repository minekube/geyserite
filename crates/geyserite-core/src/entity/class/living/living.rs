//! Everything with health and equipment
//!
//! Ported from: org/geysermc/geyser/entity/type/LivingEntity.java

use bedrock_protocol_rs::packet::{
    AttributeData, MobArmorEquipmentPacket, MobEquipmentPacket, MoveEntityDeltaFlag, MoveEntityDeltaPacket,
    UpdateAttributesPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, Particle, ParticleData, ParticleType};
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass, Field, Root, Rotation};
use crate::entity::vehicle::{VehicleAttribute, VehicleKind};
use crate::entity::{riding, BedrockAttribute, EntityFlag, EquipmentSlot, GeyserAttributeType, Pose, Vec3f};
use crate::inventory::GeyserItemStack;
use crate::level::effect_type::EffectType;
use crate::origin::Shift;
use crate::session::cache::tags::ItemTag;
use crate::translator::protocol::java::update_attributes::{JavaAttribute, JavaAttributeType};
use crate::util::InteractionResult;

/// Entities further away than this from the player are not moved smoothly.
const MAX_LERP_DISTANCE_SQUARED: f32 = 64.0 * 64.0;
/// In how many ticks an entity moves to its new position
const LERP_STEPS: u8 = 3;

const INVENTORY: i8 = 0;
const OFFHAND: i8 = 119;

pub struct LivingEntity {
    parent: Root,
    /// Without the empty slots. Most entities have nothing.
    equipment: Field<Box<[(EquipmentSlot, GeyserItemStack)]>>,
    state: Field<State>,
}

#[derive(Clone)]
struct State {
    lerp: Lerp,
    health: f32,
    max_health: f32,
    is_frozen: bool,
}

#[derive(Clone, Copy, Default)]
struct Lerp {
    target: Vec3f,
    steps: u8,
    dirty_yaw: bool,
    dirty_pitch: bool,
    dirty_head_yaw: bool,
}

impl Default for LivingEntity {
    fn default() -> Self {
        Self {
            parent: Root,
            equipment: Field::default(),
            state: Field::new(State {
                lerp: Lerp::default(),
                // What Java has before the server sends anything
                health: 1.0,
                max_health: 20.0,
                is_frozen: false,
            }),
        }
    }
}

impl EntityClass for LivingEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_int(entity_data_id::STRUCTURAL_INTEGRITY, 1);
    }

    fn is_alive(&self, cx: Cx) -> bool {
        cx.base().is_valid() && self.state.with(|state| state.health) > 0.0
    }

    fn equipment(&self, _cx: Cx, slot: EquipmentSlot) -> GeyserItemStack {
        self.equipment.with(|equipment| {
            let item = equipment.iter().find(|(other, _)| *other == slot);
            item.map_or(GeyserItemStack::EMPTY, |(_, item)| item.clone())
        })
    }

    fn set_equipment(&self, cx: Cx, slot: EquipmentSlot, item: GeyserItemStack) {
        self.equipment.with(|equipment| {
            let known = equipment.iter_mut().find(|(other, _)| *other == slot);
            if let Some((_, known)) = known.filter(|_| !item.is_empty()) {
                known.clone_from(&item);
                return;
            }
            let mut items = std::mem::take(equipment).into_vec();
            items.retain(|(other, _)| *other != slot);
            if !item.is_empty() {
                items.reserve_exact(1);
                items.push((slot, item.clone()));
            }
            *equipment = items.into_boxed_slice();
        });
        if slot == EquipmentSlot::Saddle {
            let saddled = cx.equippable(&item).is_some_and(|equippable| slot == equippable.slot.into());
            cx.class().update_saddled(cx, saddled);
        }
    }

    fn update_saddled(&self, cx: Cx, saddled: bool) {
        cx.set_flag(EntityFlag::Saddled, saddled);
        cx.update_bedrock_metadata();
        // Otherwise the button stays until the player looks at something else
        if cx.session.mouseover_entity() == Some(cx.entity.geyser_id()) {
            cx.update_interactive_tag();
        }
    }

    fn passengers_changed(&self, cx: Cx) {
        crate::entity::refresh_nametag_after_passengers_change(cx.session, cx.entity);
    }

    fn set_health(&self, cx: Cx, health: f32) {
        let health = health.max(0.0);
        self.state.with(|state| {
            state.health = health;
            // The server can send the new health before the new maximum
            state.max_health = state.max_health.max(health);
        });
        cx.send_attributes(&[self.health_attribute()]);
    }

    fn health(&self, _cx: Cx) -> f32 {
        self.state.with(|state| state.health)
    }

    fn max_health(&self, _cx: Cx) -> f32 {
        self.state.with(|state| state.max_health)
    }

    fn set_living_entity_flags(&self, cx: Cx, flags: i8) {
        let is_using_item = flags & 0x01 != 0;
        let is_using_off_hand = flags & 0x02 != 0;
        let slot = if is_using_off_hand { EquipmentSlot::OffHand } else { EquipmentSlot::MainHand };
        let item = cx.equipment(slot);
        let is_shield = cx.is(&item, "shield");
        // Bedrock would show the use of these in a wrong way
        let has_other_animation = cx.is(&item, "ender_eye") || has_charged_projectiles(cx, &item);

        cx.set_flag(EntityFlag::UsingItem, is_using_item && !is_shield && !has_other_animation);
        cx.set_flag(EntityFlag::Blocking, is_using_item && is_shield);
        // Riptide
        cx.set_flag(EntityFlag::DamageNearbyMobs, flags & 0x04 != 0);
        // Seems to be the flag for the off hand
        cx.set_flag(EntityFlag::Emerging, is_using_item && is_using_off_hand);
    }

    fn set_bed_position(&self, cx: Cx, position: Option<(i32, i32, i32)>) {
        if let Some((x, y, z)) = position {
            cx.put(entity_data_id::BED_POSITION, EntityDataValue::Vector3i(x, y, z));
            cx.base().set_position(Vec3f::new(x as f32 + 0.5, y as f32 + 0.6875, z as f32 + 0.5));
        }
    }

    fn is_shaking(&self, _cx: Cx) -> bool {
        self.state.with(|state| state.is_frozen)
    }

    fn set_dimensions_from_pose(&self, cx: Cx, pose: Pose) {
        if pose == Pose::Sleeping {
            cx.set_dimensions(0.2, 0.2);
        } else {
            self.parent.set_dimensions_from_pose(cx, pose);
        }
    }

    fn set_freezing(&self, cx: Cx, ticks: i32) -> f32 {
        let frozen = self.parent.set_freezing(cx, ticks);
        self.state.with(|state| state.is_frozen = frozen >= 1.0);
        cx.update_shaking();
        frozen
    }

    fn interact(&self, cx: Cx, hand: Hand) -> InteractionResult {
        let item = cx.item_in_hand(hand);
        if cx.is(&item, "name_tag") {
            let result = cx.interact_with_name_tag(&item);
            if result.consumes_action() {
                return result;
            }
        }
        if let Some(equippable) = cx.equippable(&item) {
            let slot = equippable.slot.into();
            if equippable.equip_on_interact
                && cx.class().is_alive(cx)
                && self.is_equippable_in_slot(cx, &item, slot)
                && cx.equipment(slot).is_empty()
            {
                return InteractionResult::Success;
            }
        }
        self.parent.interact(cx, hand)
    }

    fn move_relative(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        if cx.is_simulated() {
            return;
        }
        let (position, previous) = cx.base().position_and_rotation();
        if delta == Vec3f::zero() || !cx.class().should_lerp(cx) || !is_near_player(cx, position) {
            self.parent.move_relative(cx, delta, rotation, on_ground);
            return;
        }
        let lerp = self.state.with(|state| state.lerp);
        let start = if lerp.steps == 0 { position } else { lerp.target };
        cx.session.move_client_vehicle(cx.entity, delta.to_f64());
        self.start_lerp(
            cx,
            rotation,
            on_ground,
            Lerp {
                target: start.add(delta),
                steps: LERP_STEPS,
                dirty_yaw: rotation.yaw != previous.y,
                dirty_pitch: rotation.pitch != previous.x,
                dirty_head_yaw: rotation.head_yaw != previous.z,
            },
        );
    }

    fn move_absolute(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        if cx.class().should_lerp(cx)
            && position.distance_squared(cx.base().position()) < MAX_LERP_DISTANCE_SQUARED
            && is_near_player(cx, position)
        {
            self.start_lerp(
                cx,
                rotation,
                on_ground,
                Lerp { target: position, steps: LERP_STEPS, dirty_yaw: true, dirty_pitch: true, dirty_head_yaw: true },
            );
        } else {
            self.parent.move_absolute(cx, position, rotation, on_ground, teleported);
        }
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.state.with(|state| state.lerp.target = by.vec(state.lerp.target));
    }

    fn should_lerp(&self, cx: Cx) -> bool {
        // The client moves the vehicle it controls by itself
        !cx.is_client_vehicle()
            || !cx.session.should_simulate_vehicle(cx.entity.geyser_id()) && !cx.session.in_client_predicted_vehicle()
    }

    fn tick(&self, cx: Cx) {
        let lerp = self.state.with(|state| state.lerp);
        if lerp.steps == 0 {
            return;
        }
        self.state.with(|state| state.lerp = Lerp { target: lerp.target, steps: lerp.steps - 1, ..Default::default() });

        let base = cx.base();
        let previous = base.position();
        let part = 1.0 / f32::from(lerp.steps);
        let position = previous.lerp(lerp.target, part);
        base.set_position(position);

        let bedrock_position = cx.entity.bedrock_position();
        let rotation = cx.rotation();
        let mut packet = MoveEntityDeltaPacket {
            runtime_entity_id: base.geyser_id(),
            x: bedrock_position.x,
            y: bedrock_position.y,
            z: bedrock_position.z,
            pitch: rotation.pitch,
            yaw: rotation.yaw,
            head_yaw: rotation.head_yaw,
            ..Default::default()
        };
        // Without `force_move`, as in Java, clients since 26.40 move it smoothly between the steps
        packet.set_flag(MoveEntityDeltaFlag::Teleporting, true);
        packet.set_flag(MoveEntityDeltaFlag::OnGround, base.is_on_ground());
        packet.set_flag(MoveEntityDeltaFlag::HasX, position.x != previous.x);
        packet.set_flag(MoveEntityDeltaFlag::HasY, position.y != previous.y);
        packet.set_flag(MoveEntityDeltaFlag::HasZ, position.z != previous.z);
        packet.set_flag(MoveEntityDeltaFlag::HasYaw, lerp.dirty_yaw);
        packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, lerp.dirty_head_yaw);
        packet.set_flag(MoveEntityDeltaFlag::HasPitch, lerp.dirty_pitch);
        cx.session.queue_packet_immediately(&packet);
    }

    fn show_again(&self, cx: Cx) {
        // Some have others when they appear
        let known = cx.session.origin().map(|origin| origin.known(cx.entity.geyser_id())).unwrap_or_default();
        self.parent.show_again(cx);
        if !cx.base().is_valid() {
            return;
        }
        if self.equipment.with(|equipment| !equipment.is_empty()) {
            cx.class().update_armor(cx);
            cx.class().update_main_hand(cx);
            cx.class().update_off_hand(cx);
        }
        cx.send_attributes(&known.attributes);
        for effect in &known.effects {
            cx.session.send_packet(effect);
        }
    }

    fn update_armor(&self, cx: Cx) {
        if !cx.base().is_valid() {
            return;
        }
        let item = |slot| cx.equipment(slot);
        let is_banner = |item: &GeyserItemStack| cx.is_in_tag(item, &ItemTag::BANNERS);
        let mut helmet = item(EquipmentSlot::Helmet);
        let mut chestplate = item(EquipmentSlot::Chestplate);
        // Banners are worn on the head on Java, and on the chest on Bedrock
        if chestplate.is_empty() && is_banner(&helmet) {
            chestplate = std::mem::replace(&mut helmet, GeyserItemStack::EMPTY);
        } else if is_banner(&chestplate) {
            chestplate = GeyserItemStack::EMPTY;
        }
        let translate = |item: &GeyserItemStack, slot| cx.class().translate_equipment(cx, item, slot);
        cx.session.send_packet(&MobArmorEquipmentPacket {
            runtime_entity_id: cx.entity.geyser_id(),
            helmet: translate(&helmet, EquipmentSlot::Helmet),
            chestplate: translate(&chestplate, EquipmentSlot::Chestplate),
            leggings: translate(&item(EquipmentSlot::Leggings), EquipmentSlot::Leggings),
            boots: translate(&item(EquipmentSlot::Boots), EquipmentSlot::Boots),
            body: translate(&item(EquipmentSlot::Body), EquipmentSlot::Body),
        });
    }

    fn update_main_hand(&self, cx: Cx) {
        cx.send_main_hand(&cx.equipment(EquipmentSlot::MainHand), u8::MAX);
    }

    fn update_off_hand(&self, cx: Cx) {
        cx.send_hand(&cx.equipment(EquipmentSlot::OffHand), EquipmentSlot::OffHand, u8::MAX);
    }

    fn update_attribute(&self, cx: Cx, attribute: &JavaAttribute, bedrock: &mut Vec<BedrockAttribute>) {
        let java_type = attribute.attribute_type;
        let value = attribute.calculate_value();
        if let Some(vehicle_attribute) = vehicle_attribute(java_type) {
            cx.session.change_vehicle(cx.entity, |it| it.set_attribute(vehicle_attribute, value));
        }
        match java_type {
            JavaAttributeType::MaxHealth => {
                // Bedrock kills entities without any
                self.state.with(|state| state.max_health = (value as f32).max(1.0));
                bedrock.push(self.health_attribute());
            }
            JavaAttributeType::Scale => {
                let range = GeyserAttributeType::Scale;
                cx.base().set_attribute_scale((value as f32).clamp(range.minimum(), range.maximum()));
                cx.update_bedrock_metadata();
            }
            _ => {
                let bedrock_type = java_type.to_geyser_type();
                bedrock.extend(
                    bedrock_type
                        .and_then(|bedrock_type| cx.class().calculate_attribute(cx, bedrock_type, value as f32)),
                );
            }
        }
    }
}

impl LivingEntity {
    /// Shows the effects of the entity, which Java only sends as particles.
    pub fn set_particles(&self, cx: Cx, particles: Vec<Particle>) {
        // Bedrock shows at most this many
        const MAX_EFFECTS: usize = 8;
        // Java gives the particles of ambient effects 15 % opacity
        const AMBIENT_ALPHA: u32 = 38;
        let effects: Vec<u64> = particles
            .iter()
            .filter_map(|particle| {
                let mut ambient = false;
                let effect = match particle.particle_type {
                    ParticleType::EntityEffect => match particle.data {
                        ParticleData::Color(color) => {
                            ambient = (color as u32) >> 24 == AMBIENT_ALPHA;
                            EffectType::from_color(color)
                        }
                        _ => return None,
                    },
                    ParticleType::Infested => EffectType::Infested,
                    ParticleType::ItemSlime => EffectType::Oozing,
                    ParticleType::ItemCobweb => EffectType::Weaving,
                    ParticleType::SmallGust => EffectType::WindCharged,
                    ParticleType::TrialOmen => EffectType::TrialOmen,
                    ParticleType::RaidOmen => EffectType::RaidOmen,
                    _ => return None,
                };
                // The lowest bit tells if the effect is ambient
                Some((effect.bedrock_id() as u64 & 0x3f) << 1 | u64::from(ambient))
            })
            .take(MAX_EFFECTS)
            .collect();
        if effects.is_empty() && !particles.is_empty() {
            return;
        }
        let visible = effects.iter().fold(0, |visible, effect| visible << 7 | effect);
        cx.put(entity_data_id::VISIBLE_MOB_EFFECTS, EntityDataValue::Long(visible as i64));
    }

    pub fn set_max_health(&self, max_health: f32) {
        self.state.with(|state| state.max_health = max_health);
    }

    pub fn has_body_armor(&self, cx: Cx) -> bool {
        let slot = EquipmentSlot::Body;
        let item = cx.equipment(slot);
        cx.equippable(&item).is_some() && self.is_equippable_in_slot(cx, &item, slot)
    }

    pub fn is_equippable_in_slot(&self, cx: Cx, item: &GeyserItemStack, slot: EquipmentSlot) -> bool {
        let Some(equippable) = cx.equippable(item) else {
            return slot == EquipmentSlot::MainHand && cx.class().can_use_slot(cx, slot);
        };
        slot == equippable.slot.into() && cx.class().can_use_slot(cx, slot) && cx.can_equip(&equippable)
    }

    /// Tells the client about a rotation that the server didn't send.
    pub fn show_rotation(&self, cx: Cx, dirty_pitch: bool, dirty_yaw: bool) {
        let is_moving = self.state.with(|State { lerp, .. }| {
            // The next step of the movement sends it otherwise
            (lerp.dirty_pitch, lerp.dirty_yaw) = (dirty_pitch, dirty_yaw);
            lerp.steps != 0
        });
        if is_moving || !dirty_pitch && !dirty_yaw {
            return;
        }
        let mut packet = MoveEntityDeltaPacket {
            runtime_entity_id: cx.entity.geyser_id(),
            pitch: cx.base().pitch(),
            yaw: cx.base().yaw(),
            ..Default::default()
        };
        packet.set_flag(MoveEntityDeltaFlag::HasPitch, dirty_pitch);
        packet.set_flag(MoveEntityDeltaFlag::HasYaw, dirty_yaw);
        cx.session.send_packet(&packet);
    }

    fn start_lerp(&self, cx: Cx, rotation: Rotation, on_ground: bool, lerp: Lerp) {
        cx.class().set_yaw(cx, rotation.yaw);
        cx.class().set_pitch(cx, rotation.pitch);
        cx.class().set_head_yaw(cx, rotation.head_yaw);
        cx.base().set_on_ground(on_ground);
        self.state.with(|state| state.lerp = lerp);
    }

    pub fn send_health(&self, cx: Cx) {
        cx.send_attributes(&[self.health_attribute()]);
    }

    /// Forgets what the entity wears, for players who go away and come back.
    pub fn reset(&self) {
        self.equipment.set(Box::default());
        self.state.with(|state| state.lerp = Lerp::default());
    }

    pub fn switch_hands(&self) {
        use EquipmentSlot::{MainHand, OffHand};
        self.equipment.with(|equipment| {
            for (slot, _) in equipment {
                *slot = match slot {
                    MainHand => OffHand,
                    OffHand => MainHand,
                    _ => *slot,
                };
            }
        });
    }

    pub fn health_attribute(&self) -> BedrockAttribute {
        let (health, max_health) = self.state.with(|state| (state.health, state.max_health));
        // Rounded up, as Bedrock takes less than half a heart for dead
        let health = health.ceil();
        BedrockAttribute::new("minecraft:health", 0.0, max_health, health, max_health)
    }
}

fn is_near_player(cx: Cx, position: Vec3f) -> bool {
    position.distance_squared(cx.session.player_entity().position()) < MAX_LERP_DISTANCE_SQUARED
}

/// Whether the item is a loaded crossbow
fn has_charged_projectiles(cx: Cx, item: &GeyserItemStack) -> bool {
    match cx.component(item, DataComponentType::ChargedProjectiles) {
        Some(DataComponentValue::ItemStackList(projectiles)) => !projectiles.is_empty(),
        _ => false,
    }
}

fn vehicle_attribute(attribute: JavaAttributeType) -> Option<VehicleAttribute> {
    Some(match attribute {
        JavaAttributeType::MovementSpeed => VehicleAttribute::MovementSpeed,
        JavaAttributeType::FlyingSpeed => VehicleAttribute::FlyingSpeed,
        JavaAttributeType::JumpStrength => VehicleAttribute::JumpStrength,
        JavaAttributeType::StepHeight => VehicleAttribute::StepHeight,
        JavaAttributeType::Gravity => VehicleAttribute::Gravity,
        JavaAttributeType::Scale => VehicleAttribute::Scale,
        JavaAttributeType::WaterMovementEfficiency => VehicleAttribute::WaterMovementEfficiency,
        JavaAttributeType::CameraDistance => VehicleAttribute::CameraDistance,
        JavaAttributeType::MovementEfficiency => VehicleAttribute::MovementEfficiency,
        _ => return None,
    })
}

impl Cx<'_> {
    pub fn set_scale(self, scale: f32) {
        self.base().set_scale(scale);
    }

    /// Sets how large the entity is, for the client and for where the passengers sit.
    pub fn set_dimensions(self, width: f32, height: f32) {
        self.set_width(width);
        self.set_height(height);
    }

    pub fn set_width(self, width: f32) {
        if width != self.base().bounding_box_width() {
            self.base().set_bounding_box_width(width);
            self.session.resize_client_vehicle(self.entity);
        }
    }

    pub fn set_height(self, height: f32) {
        if height != self.base().bounding_box_height() {
            self.base().set_bounding_box_height(height);
            self.session.resize_client_vehicle(self.entity);
            riding::update_seats(self.session, self.entity);
        }
    }

    pub fn update_shaking(self) {
        self.set_flag(EntityFlag::Shaking, self.class().is_shaking(self));
    }

    pub fn update_bedrock_metadata(self) {
        self.class().update_bedrock_metadata(self);
    }

    /// Whether the client can move this entity when it rides it
    pub fn is_client_vehicle(self) -> bool {
        VehicleKind::from_java_type(self.java_type()).is_some()
    }

    /// Whether the session player steers this entity and we move it. For most entities that needs no look at the player.
    ///
    /// Ported from: `this instanceof ClientVehicle clientVehicle && clientVehicle.shouldSimulateMovement()`
    pub fn is_simulated(self) -> bool {
        self.is_client_vehicle() && self.session.should_simulate_vehicle(self.entity.geyser_id())
    }

    pub fn send_main_hand(self, item: &GeyserItemStack, hotbar_slot: u8) {
        self.send_hand(item, EquipmentSlot::MainHand, hotbar_slot);
    }

    pub fn send_hand(self, item: &GeyserItemStack, slot: EquipmentSlot, hotbar_slot: u8) {
        if self.base().is_valid() {
            let item = self.class().translate_equipment(self, item, slot);
            let container = if slot == EquipmentSlot::OffHand { OFFHAND } else { INVENTORY };
            self.session.send_packet(
                &MobEquipmentPacket::new(self.entity.geyser_id(), item)
                    .with_inventory_slot(0)
                    .with_hotbar_slot(hotbar_slot)
                    .with_container_id(container),
            );
        }
    }

    pub fn send_attributes(self, attributes: &[BedrockAttribute]) {
        if self.base().is_valid() && !attributes.is_empty() {
            self.send_attribute_list(attributes);
        }
    }

    /// Also sends an empty list
    pub fn send_attribute_list(self, attributes: &[BedrockAttribute]) {
        if let Some(origin) = self.session.origin() {
            origin.attributes_sent(self.entity.geyser_id(), attributes);
        }
        let attributes = attributes
            .iter()
            .map(|attribute| AttributeData {
                name: attribute.name.to_string(),
                minimum: attribute.min,
                maximum: attribute.max,
                value: attribute.value,
                default_minimum: attribute.min,
                default_maximum: attribute.max,
                default_value: attribute.default,
                modifiers: Vec::new(),
            })
            .collect();
        self.session.send_packet(&UpdateAttributesPacket {
            runtime_entity_id: self.entity.geyser_id(),
            attributes,
            tick: 0,
        });
    }
}
