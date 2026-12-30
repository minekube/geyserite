//! Everyone who looks like a player
//!
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java
//! Ported from: org/geysermc/geyser/entity/type/player/MannequinEntity.java
//! Ported from: org/geysermc/geyser/entity/type/player/PlayerEntity.java

use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{
    Ability, AbilityLayer, AbilityLayerType, AddPlayerPacket, EntityLinkData, EntityLinkType, ItemData, MoveMode,
    MovePlayerPacket, SetEntityLinkPacket, TeleportationCause, UpdateAbilitiesPacket, BUILD_PLATFORM_UNKNOWN,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_api::{EventBus, GeyserEntity, ServerAttachParrotsEvent};
use geyserite_protocol_java::data::ResolvableProfile;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::living::LivingEntity;
use super::{Cx, EntityClass, Field, Rotation};
use crate::entity::{
    base, BedrockAttribute, Entity, EntityApiView, EntityFlag, EquipmentSlot, GeyserAttributeType, JavaEntityType,
    NetworkEntity, Pose, SpawnContext, Vec3f, ENTITY_DEFINITIONS,
};
use crate::geyser::Geyser;
use crate::inventory::GeyserItemStack;
use crate::level::block::BlockState;
use crate::origin::Shift;
use crate::session::SessionConnection;
use crate::skin::manager::{profile_textures, request_and_handle_skin_and_cape, resolve_profile};
use crate::skin::{Avatar, Textures};
use crate::translator::protocol::java::update_attributes::{JavaAttribute, JavaAttributeType};
use crate::util::glider_utils::to_bedrock_chest;
use crate::util::player_list_utils::{batch_send_player_list_remove, should_limit_player_list_entries};

#[derive(Default)]
pub struct AvatarEntity {
    parent: LivingEntity,
    is_in_bed: Field<bool>,
}

impl EntityClass for AvatarEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Java hides all layers of the skin until the server says something else
        self.set_skin_visibility(cx, 0);
    }

    fn spawn(&self, cx: Cx) {
        // Bedrock shows them as a visitor if it doesn't know the abilities
        let mut abilities = AbilityLayer { layer_type: AbilityLayerType::Base, ..Default::default() };
        for &ability in Ability::ALL {
            abilities.set_ability(ability, true, true);
        }
        let base = cx.base();
        let geyser_id = base.geyser_id();
        let packet = AddPlayerPacket {
            uuid: base.uuid(),
            username: cx.username(),
            runtime_entity_id: geyser_id,
            // Only here, Bedrock has the position at the feet
            position: base::spawn_position(cx.session, base.position()).into(),
            motion: base.motion().into(),
            rotation: base.bedrock_rotation().into(),
            hand: cx.item_data(&cx.main_hand()),
            metadata: base.take_entity_data(),
            abilities: UpdateAbilitiesPacket::new(geyser_id as i64).add_layer(abilities),
            build_platform: BUILD_PLATFORM_UNKNOWN,
            ..Default::default()
        };
        base.set_valid(true);
        cx.session.send_packet(&packet);
    }

    fn show_again(&self, cx: Cx) {
        // The client teleports players, unlike all other entities, and would forget the skin
        cx.class().move_absolute_raw(cx, cx.base().position(), cx.rotation(), cx.base().is_on_ground(), true);
    }

    // The client already moves players smoothly, so Java doesn't either
    fn should_lerp(&self, _cx: Cx) -> bool {
        false
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        self.show_movement(cx, cx.base().position().add(delta), rotation, on_ground, false);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        self.show_movement(cx, position, rotation, on_ground, teleported);
        if teleported {
            // Teleports ignore the rotation of the head since 1.19.0
            cx.class().update_head_look_rotation(cx, rotation.head_yaw);
        }
    }

    fn set_pitch(&self, cx: Cx, pitch: f32) {
        cx.base().set_pitch(if cx.flag(EntityFlag::Crawling) { 0.0 } else { pitch });
    }

    fn set_bed_position(&self, cx: Cx, position: Option<(i32, i32, i32)>) {
        self.parent.set_bed_position(cx, position);
        self.is_in_bed.set(position.is_some());
        // This starts the sleep, the pose is optional. It has to be a byte.
        cx.put_byte(entity_data_id::PLAYER_FLAGS, if position.is_some() { 2 } else { 0 });
    }

    fn set_pose(&self, cx: Cx, pose: Pose) {
        self.parent.set_pose(cx, pose);
        // Java has the same pose for both
        let is_swimming = pose == Pose::Swimming;
        let block = BlockState::from_java_id(cx.block_at(cx.base().position()));
        let is_in_water = is_swimming && block.block().is_some_and(|block| block.id() == "water");
        cx.set_flag(EntityFlag::Swimming, is_in_water);
        cx.set_flag(EntityFlag::Crawling, is_swimming && !is_in_water);
        if is_swimming && !is_in_water {
            // Bedrock would turn the whole body to where they look
            cx.class().update_rotation(cx, cx.base().yaw(), 0.0, cx.base().is_on_ground());
        }
    }

    fn set_dimensions_from_pose(&self, cx: Cx, pose: Pose) {
        let width = cx.definition().width;
        match pose {
            Pose::Sneaking => cx.set_dimensions(width, 1.5),
            Pose::FallFlying | Pose::SpinAttack | Pose::Swimming => cx.set_dimensions(width, 0.6),
            Pose::Dying => cx.set_dimensions(0.2, 0.2),
            _ => self.parent.set_dimensions_from_pose(cx, pose),
        }
    }
}

impl AvatarEntity {
    /// Shows only some layers of the skin, like the hat or the jacket. A set bit means that Java
    /// shows the layer. The optional pack of Geyser reads the inverted bits, so that players on
    /// other servers, where nothing is set, have all of them.
    pub fn set_skin_visibility(&self, cx: Cx, layers: i8) {
        cx.put_int(entity_data_id::MARK_VARIANT, (!layers as u8).into());
    }

    pub fn is_in_bed(&self) -> bool {
        self.is_in_bed.get()
    }

    fn show_movement(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let base = cx.base();
        cx.class().set_yaw(cx, rotation.yaw);
        cx.class().set_pitch(cx, rotation.pitch);
        cx.class().set_head_yaw(cx, rotation.head_yaw);
        base.set_position(position);
        base.set_on_ground(on_ground);
        let (mode, teleportation_cause) = if teleported {
            (MoveMode::Teleport, TeleportationCause::Behavior)
        } else {
            (MoveMode::Normal, TeleportationCause::Unknown)
        };
        cx.session.send_packet(&MovePlayerPacket {
            runtime_entity_id: base.geyser_id(),
            position: cx.bedrock_position().into(),
            rotation: base.bedrock_rotation().into(),
            on_ground,
            mode,
            teleportation_cause,
            ..Default::default()
        });
    }
}

impl Cx<'_> {
    /// Only real players have one
    fn username(self) -> String {
        let is_player = self.java_type() == JavaEntityType::Player;
        is_player.then(|| self.entity.team_identifier()).flatten().unwrap_or_default()
    }
}

/// Looks like a player, but doesn't do anything
#[derive(Default)]
pub struct MannequinEntity {
    parent: AvatarEntity,
    textures: Field<Option<Arc<Textures>>>,
}

impl EntityClass for MannequinEntity {
    inherit!();
}

impl MannequinEntity {
    pub fn set_profile(&self, cx: Cx, profile: ResolvableProfile) {
        let geyser_id = cx.entity.geyser_id();
        let Some(session) = cx.session.get_arc() else { return };
        let profile = resolve_profile(&profile);
        tokio::spawn(async move {
            let textures = profile_textures(&profile.await);
            session.schedule_in_event_loop(Duration::ZERO, move |session| {
                let entity = session.entity_cache().read().get_entity_by_geyser_id(geyser_id);
                if let Some(entity) = &entity {
                    if let Some(mannequin) = entity.class().find::<Self>() {
                        mannequin.set_textures(Cx::new(&session, entity.as_ref()), textures);
                    }
                }
            });
        });
    }

    fn set_textures(&self, cx: Cx, textures: Option<Textures>) {
        let textures = textures.map(Arc::new);
        if self.textures.replace(textures.clone()) != textures {
            let avatar = Avatar::other(cx.base().uuid(), String::new(), cx.entity.geyser_id(), textures);
            request_and_handle_skin_and_cape(cx.session, avatar);
        }
    }
}

/// What the entities of the own player and of all others have in common
#[derive(Default)]
pub struct PlayerClass {
    parent: AvatarEntity,
    /// The ones on the left and the right shoulder, which are entities of their own on Bedrock
    parrots: Field<[Option<Arc<NetworkEntity>>; 2]>,
}

impl EntityClass for PlayerClass {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.base().set_nametag_always_show(true);
    }

    fn spawn(&self, cx: Cx) {
        // The same entity is used again when the player comes back
        cx.class().initialize_metadata(cx);
        self.parent.spawn(cx);
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.for_parrots(cx, |parrot| parrot.class().shift(parrot, by));
    }

    fn show_again(&self, cx: Cx) {
        self.parent.show_again(cx);
        self.show_parrots_again(cx);
    }

    fn despawn(&self, cx: Cx) {
        self.parent.despawn(cx);
        if let Some(player) = cx.entity.as_player() {
            // They are only in a limited list because they were sent together with their skin
            if should_limit_player_list_entries(cx.session) {
                batch_send_player_list_remove(cx.session, vec![player.listing().tab_list_uuid()]);
            }
            player.reset();
        }
        self.set_left_parrot(cx, None);
        self.set_right_parrot(cx, None);
        self.parent.parent.reset();
        self.parent.is_in_bed.set(false);
    }

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        self.parent.move_relative_raw(cx, delta, rotation, on_ground);
        self.for_parrots(cx, |parrot| parrot.class().move_relative_raw(parrot, delta, rotation, true));
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        self.parent.move_absolute_raw(cx, position, rotation, on_ground, teleported);
        self.move_parrots(cx, teleported);
    }

    // Java ignores both as well, the name of a player is always their username
    fn set_custom_name(&self, _cx: Cx, _name: Option<String>) {}
    // As in Java
    fn set_custom_name_visible(&self, _cx: Cx, _visible: bool) {}
}

impl PlayerClass {
    /// Extra hearts, which are an attribute on Bedrock
    pub fn set_absorption_hearts(&self, cx: Cx, hearts: f32) {
        cx.class().show_absorption(cx, hearts);
    }

    pub fn set_left_parrot(&self, cx: Cx, variant: Option<i32>) {
        self.set_parrot(cx, variant, false);
    }

    pub fn set_right_parrot(&self, cx: Cx, variant: Option<i32>) {
        self.set_parrot(cx, variant, true);
    }

    /// Moves them to where the player is.
    pub fn move_parrots(&self, cx: Cx, teleported: bool) {
        let (position, rotation) = (cx.base().position(), cx.rotation());
        self.for_parrots(cx, |parrot| {
            parrot.class().move_absolute_raw(parrot, position, rotation, true, teleported);
        });
    }

    pub fn show_parrots_again(&self, cx: Cx) {
        for (parrot, is_right) in self.parrots.get().into_iter().zip([false, true]) {
            let Some(parrot) = parrot else { continue };
            let entity = Cx::new(cx.session, parrot.as_ref());
            entity.class().show_again(entity);
            put_on_shoulder(cx, &parrot, is_right);
        }
    }

    fn for_parrots(&self, cx: Cx, action: impl Fn(Cx)) {
        for parrot in self.parrots.get().iter().flatten() {
            action(Cx::new(cx.session, parrot.as_ref()));
        }
    }

    fn set_parrot(&self, cx: Cx, variant: Option<i32>, is_right: bool) {
        let shoulder = usize::from(is_right);
        let current = self.parrots.get()[shoulder].clone();
        let new = match (current, variant) {
            // A parrot can't change its color
            (Some(_), Some(_)) | (None, None) => return,
            (Some(parrot), None) => {
                let parrot = Cx::new(cx.session, parrot.as_ref());
                parrot.class().despawn(parrot);
                None
            }
            (None, Some(variant)) => spawn_parrot(cx, variant, is_right),
        };
        self.parrots.with(|parrots| parrots[shoulder] = new);
    }
}

/// Without a delay, players who were just spawned don't get their parrots.
const LINK_DELAY: Duration = Duration::from_millis(500);

/// Returns `None` if a plugin doesn't want it.
fn spawn_parrot(cx: Cx, variant: i32, is_right: bool) -> Option<Arc<NetworkEntity>> {
    let definition = ENTITY_DEFINITIONS.get(JavaEntityType::Parrot)?;
    let mut context = SpawnContext::inherited(definition, cx.base(), cx.base().position());
    let player = EntityApiView::by_geyser_id(cx.session, cx.entity.geyser_id())?;
    let mut event = ServerAttachParrotsEvent::new(
        Box::new(SessionConnection::new(cx.session.get_arc()?)),
        player,
        variant,
        is_right,
        context.bedrock_definition,
    );
    Geyser::instance().event_bus().fire(&mut event);
    context.bedrock_definition = event.definition().filter(|_| !event.is_cancelled())?.clone();

    let entity = NetworkEntity::new(cx.session, context);
    let parrot = Cx::new(cx.session, entity.as_ref());
    parrot.put_int(entity_data_id::VARIANT, variant);
    let view: Arc<dyn GeyserEntity> = Arc::new(EntityApiView::other(cx.session, entity.clone()));
    event.invoke_pre_spawn_consumers(&view);
    parrot.class().spawn(parrot);

    let to_the_side = if is_right { -0.4 } else { 0.4 };
    parrot.put_vector(entity_data_id::SEAT_OFFSET, Vec3f::new(to_the_side, -0.22, -0.1));
    parrot.put(entity_data_id::SEAT_LOCK_RIDER_ROTATION, EntityDataValue::Byte(1));
    parrot.update_bedrock_metadata();

    put_on_shoulder(cx, &entity, is_right);
    Some(entity)
}

fn put_on_shoulder(cx: Cx, parrot: &NetworkEntity, is_right: bool) {
    let link_type = if is_right { EntityLinkType::Passenger } else { EntityLinkType::Rider };
    let link = EntityLinkData::new(cx.entity.geyser_id() as i64, parrot.base().geyser_id() as i64, link_type);
    cx.session.schedule_in_event_loop(LINK_DELAY, move |session| {
        session.send_packet(&SetEntityLinkPacket::new(link));
    });
}

/// The own player of a session, who is always there and moves by themselves
///
/// Ported from: org/geysermc/geyser/entity/type/player/SessionPlayerEntity.java
#[derive(Default)]
pub struct SessionPlayerClass {
    parent: PlayerClass,
}

impl EntityClass for SessionPlayerClass {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Players in a block are slowly pushed out of it, and not moved at once
        cx.set_flag(EntityFlag::PushTowardsClosestSpace, true);
        // They hear their own steps
        cx.set_flag(EntityFlag::Silent, false);
    }

    fn set_dimensions_from_pose(&self, cx: Cx, pose: Pose) {
        cx.session.player_entity().set_dimensions_from_pose(cx.session, pose);
    }

    /// Empty in Java too, as the client already has its own player
    fn spawn(&self, _cx: Cx) {}

    /// It isn't in the entity cache. In Java a server that removes the player takes it from the client.
    fn despawn(&self, _cx: Cx) {}

    fn move_relative_raw(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        self.move_absolute_raw(cx, cx.base().position().add(delta), rotation, on_ground, false);
    }

    fn move_absolute_raw(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        let Rotation { yaw, pitch, head_yaw } = rotation;
        let player = cx.session.player_entity();
        player.move_absolute(cx.session, position, yaw, pitch, head_yaw, on_ground, teleported);
    }

    fn update_head_look_rotation(&self, cx: Cx, head_yaw: f32) {
        if cx.session.player_entity().is_in_vehicle() {
            // The client would leave the vehicle if it got a rotation
            cx.base().set_head_yaw(head_yaw);
        } else {
            self.parent.update_head_look_rotation(cx, head_yaw);
        }
    }

    fn set_flags(&self, cx: Cx, flags: i8) {
        cx.session.player_entity().set_java_flags(cx.session, flags);
    }

    fn set_air_supply(&self, cx: Cx, amount: i32) {
        cx.session.player_entity().set_air_supply(amount);
    }

    fn set_vehicle(&self, cx: Cx, vehicle: Option<u64>) {
        cx.session.player_entity().set_vehicle(cx.session, vehicle);
    }

    fn set_pose(&self, cx: Cx, pose: Pose) {
        cx.session.player_entity().set_pose(cx.session, pose);
    }

    fn set_bed_position(&self, cx: Cx, position: Option<(i32, i32, i32)>) {
        cx.session.player_entity().set_bed_position(cx.session, position);
    }

    fn set_health(&self, cx: Cx, health: f32) {
        let player = cx.session.player_entity();
        let health = health.max(0.0);
        if health > player.max_health() {
            player.set_max_health(health);
        }
        player.set_health(health);
        player.send_health(cx.session);
    }

    fn health(&self, cx: Cx) -> f32 {
        cx.session.player_entity().health()
    }

    fn max_health(&self, cx: Cx) -> f32 {
        cx.session.player_entity().max_health()
    }

    fn is_alive(&self, cx: Cx) -> bool {
        self.health(cx) > 0.0
    }

    // What the player holds is in the inventory
    fn equipment(&self, cx: Cx, slot: EquipmentSlot) -> GeyserItemStack {
        match slot {
            EquipmentSlot::MainHand => cx.session.player_inventory().read().item_in_hand().clone(),
            EquipmentSlot::OffHand => cx.session.player_inventory().read().offhand().clone(),
            _ => self.parent.equipment(cx, slot),
        }
    }

    // But it is shown what the server says
    fn update_main_hand(&self, cx: Cx) {
        cx.send_main_hand(&self.parent.equipment(cx, EquipmentSlot::MainHand), u8::MAX);
    }

    fn update_off_hand(&self, cx: Cx) {
        cx.send_hand(&self.parent.equipment(cx, EquipmentSlot::OffHand), EquipmentSlot::OffHand, u8::MAX);
    }

    fn translate_equipment(&self, cx: Cx, item: &GeyserItemStack, slot: EquipmentSlot) -> ItemData {
        let data = self.parent.translate_equipment(cx, item, slot);
        if slot == EquipmentSlot::Chestplate {
            to_bedrock_chest(cx.session, item, data)
        } else {
            data
        }
    }

    fn set_living_entity_flags(&self, cx: Cx, flags: i8) {
        self.parent.set_living_entity_flags(cx, flags);
        let (hand, slot) = if flags & 0x02 != 0 {
            (Hand::OffHand, EquipmentSlot::OffHand)
        } else {
            (Hand::MainHand, EquipmentSlot::MainHand)
        };
        cx.session.player_entity().set_used_item_hand(hand);
        if cx.session.world_cache().has_cooldown(cx.session, &cx.equipment(slot)) {
            cx.set_flag(EntityFlag::Blocking, false);
        }
        // The client may already use an item we don't know of. Then it has to hear that it doesn't.
        cx.base().force_flag_update();
    }

    fn show_absorption(&self, cx: Cx, hearts: f32) {
        cx.session.player_entity().set_absorption(cx.session, hearts);
    }

    fn update_attribute(&self, cx: Cx, attribute: &JavaAttribute, bedrock: &mut Vec<BedrockAttribute>) {
        let value = attribute.calculate_value();
        let player = cx.session.player_entity();
        match attribute.attribute_type {
            JavaAttributeType::AttackSpeed => cx.session.set_attack_speed(value),
            JavaAttributeType::MaxHealth => {
                // Bedrock kills players without any
                player.set_max_health((value as f32).max(1.0));
                bedrock.push(player.health_attribute());
            }
            JavaAttributeType::Scale => {
                self.parent.update_attribute(cx, attribute, bedrock);
                let collision = cx.session.collision_manager();
                collision.set_scale(cx.base().attribute_scale());
                collision.move_player_bounding_box(player, player.position());
            }
            kind => {
                if !player.set_java_attribute(kind, value as f32) {
                    self.parent.update_attribute(cx, attribute, bedrock);
                }
            }
        }
    }

    fn calculate_attribute(&self, cx: Cx, kind: GeyserAttributeType, value: f32) -> Option<BedrockAttribute> {
        let attribute = self.parent.calculate_attribute(cx, kind, value)?;
        Some(cx.session.player_entity().remember_attribute(kind, attribute))
    }
}
