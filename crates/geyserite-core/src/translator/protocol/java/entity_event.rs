//! Short animations, sounds and particles of entities
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaEntityEventTranslator.java

use bedrock_protocol_rs::packet::{
    sound_events, EntityEventType, InventoryContentPacket, LevelSoundEventPacket, PlaySoundPacket, SetEntityDataPacket,
    SetEntityMotionPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue, ParticleType};
use geyserite_protocol_java::packets::clientbound::ClientboundEntityEventPacket;

use crate::entity::class::living::{ArmadilloEntity, CreakingEntity, LivingEntity, WardenEntity};
use crate::entity::class::projectile::{FishingHookEntity, ThrowableEggEntity};
use crate::entity::class::{Cx, EvokerFangsEntity};
use crate::entity::{EntityFlag, JavaEntityType};
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;

/// The numbers of the events we use, from `EntityEvent` in MCProtocolLib
mod event {
    pub const RABBIT_JUMP_OR_MINECART_SPAWNER_DELAY_RESET: i8 = 1;
    pub const LIVING_DEATH: i8 = 3;
    pub const ATTACK: i8 = 4;
    pub const TAMEABLE_TAMING_FAILED: i8 = 6;
    pub const TAMEABLE_TAMING_SUCCEEDED: i8 = 7;
    pub const WOLF_SHAKE_WATER: i8 = 8;
    pub const PLAYER_FINISH_USING_ITEM: i8 = 9;
    pub const SHEEP_GRAZE_OR_TNT_CART_EXPLODE: i8 = 10;
    pub const IRON_GOLEM_HOLD_POPPY: i8 = 11;
    pub const VILLAGER_MATE: i8 = 12;
    pub const VILLAGER_ANGRY: i8 = 13;
    pub const VILLAGER_HAPPY: i8 = 14;
    pub const WITCH_EMIT_PARTICLES: i8 = 15;
    pub const ZOMBIE_VILLAGER_CURE: i8 = 16;
    pub const FIREWORK_EXPLODE: i8 = 17;
    pub const ANIMAL_EMIT_HEARTS: i8 = 18;
    pub const PLAYER_ENABLE_REDUCED_DEBUG: i8 = 22;
    pub const PLAYER_DISABLE_REDUCED_DEBUG: i8 = 23;
    pub const PLAYER_SET_NO_PERMISSIONS: i8 = 24;
    pub const PLAYER_SET_OWNER: i8 = 28;
    pub const FISHING_HOOK_PULL_PLAYER: i8 = 31;
    pub const IRON_GOLEM_EMPTY_HAND: i8 = 34;
    pub const TOTEM_OF_UNDYING_MAKE_SOUND: i8 = 35;
    pub const VILLAGER_SWEAT: i8 = 42;
    pub const LIVING_EQUIPMENT_BREAK_MAIN_HAND: i8 = 47;
    pub const LIVING_EQUIPMENT_BREAK_FEET: i8 = 52;
    pub const PLAYER_SWAP_SAME_ITEM: i8 = 55;
    pub const WOLF_SHAKE_WATER_STOP: i8 = 56;
    pub const GOAT_LOWERING_HEAD: i8 = 58;
    pub const GOAT_STOP_LOWERING_HEAD: i8 = 59;
    pub const MAKE_POOF_PARTICLES: i8 = 60;
    pub const WARDEN_RECEIVE_SIGNAL: i8 = 61;
    pub const WARDEN_SONIC_BOOM: i8 = 62;
    pub const ARMADILLO_PEEKING: i8 = 64;
    pub const LIVING_EQUIPMENT_BREAK_BODY: i8 = 65;
    pub const SHAKE: i8 = 66;
    pub const SADDLE_BREAK: i8 = 68;
}

pub struct JavaEntityEventTranslator;

impl PacketTranslator<ClientboundEntityEventPacket> for JavaEntityEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundEntityEventPacket) {
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let cx = entity.cx(session);
        let class = cx.class();
        let only_if = |condition, event| if condition { Some(event) } else { None };

        let event = match packet.event_id {
            event::PLAYER_ENABLE_REDUCED_DEBUG => return session.set_reduced_debug_info(true),
            event::PLAYER_DISABLE_REDUCED_DEBUG => return session.set_reduced_debug_info(false),
            level @ event::PLAYER_SET_NO_PERMISSIONS..=event::PLAYER_SET_OWNER => {
                session.set_op_permission_level((level - event::PLAYER_SET_NO_PERMISSIONS).into());
                session.send_adventure_settings();
                return;
            }
            event::LIVING_DEATH => {
                show_break_particles(cx);
                Some(EntityEventType::Death)
            }
            event::WOLF_SHAKE_WATER => Some(EntityEventType::ShakeWetness),
            event::WOLF_SHAKE_WATER_STOP => Some(EntityEventType::ShakeWetnessStop),
            event::PLAYER_FINISH_USING_ITEM => {
                if entity.is_session_player() {
                    cx.set_flag(EntityFlag::UsingItem, false);
                }
                Some(EntityEventType::UseItem)
            }
            event::FISHING_HOOK_PULL_PLAYER => return pull_player(cx),
            event::TAMEABLE_TAMING_FAILED => Some(EntityEventType::TameFailed),
            event::TAMEABLE_TAMING_SUCCEEDED => Some(EntityEventType::TameSucceeded),
            event::ZOMBIE_VILLAGER_CURE => return play_sound(cx, sound_events::REMEDY),
            event::VILLAGER_MATE | event::ANIMAL_EMIT_HEARTS => Some(EntityEventType::LoveParticles),
            event::FIREWORK_EXPLODE => Some(EntityEventType::FireworkExplode),
            event::WITCH_EMIT_PARTICLES => Some(EntityEventType::WitchHatMagic),
            event::TOTEM_OF_UNDYING_MAKE_SOUND => return use_totem(cx),
            event::SHEEP_GRAZE_OR_TNT_CART_EXPLODE if cx.java_type() == JavaEntityType::Sheep => {
                Some(EntityEventType::EatGrass)
            }
            event::SHEEP_GRAZE_OR_TNT_CART_EXPLODE => Some(EntityEventType::PrimeTntMinecart),
            event::IRON_GOLEM_HOLD_POPPY => Some(EntityEventType::GolemFlowerOffer),
            event::IRON_GOLEM_EMPTY_HAND => Some(EntityEventType::GolemFlowerWithdraw),
            event::VILLAGER_ANGRY => Some(EntityEventType::VillagerAngry),
            event::VILLAGER_HAPPY => Some(EntityEventType::VillagerHappy),
            event::VILLAGER_SWEAT => {
                let above_head = entity.position().up(cx.base().bounding_box_height());
                return cx.show_particle(ParticleType::WaterSplash, above_head, 0);
            }
            event::ATTACK => {
                if let Some(fangs) = class.find::<EvokerFangsEntity>() {
                    fangs.start_attack(cx);
                }
                let attacks = [JavaEntityType::IronGolem, JavaEntityType::EvokerFangs, JavaEntityType::Warden];
                only_if(attacks.contains(&cx.java_type()), EntityEventType::AttackStart)
            }
            event::RABBIT_JUMP_OR_MINECART_SPAWNER_DELAY_RESET => {
                if cx.java_type() == JavaEntityType::Rabbit {
                    start_jump(cx);
                }
                None
            }
            event::LIVING_EQUIPMENT_BREAK_MAIN_HAND..=event::LIVING_EQUIPMENT_BREAK_FEET
            | event::LIVING_EQUIPMENT_BREAK_BODY
            | event::SADDLE_BREAK => return play_sound(cx, sound_events::BREAK),
            // Not just used for players
            event::PLAYER_SWAP_SAME_ITEM => {
                if let Some(living) = class.find::<LivingEntity>() {
                    living.switch_hands();
                    class.update_main_hand(cx);
                    class.update_off_hand(cx);
                }
                return;
            }
            event::GOAT_LOWERING_HEAD => {
                only_if(cx.java_type() == JavaEntityType::Goat, EntityEventType::AttackStart)
            }
            event::GOAT_STOP_LOWERING_HEAD => {
                only_if(cx.java_type() == JavaEntityType::Goat, EntityEventType::AttackStop)
            }
            // It usually makes a noise, but all entities are silent on the client
            event::MAKE_POOF_PARTICLES => only_if(class.is::<LivingEntity>(), EntityEventType::DeathSmokeCloud),
            event::WARDEN_RECEIVE_SIGNAL => {
                only_if(cx.java_type() == JavaEntityType::Warden, EntityEventType::VibrationDetected)
            }
            event::WARDEN_SONIC_BOOM => {
                if let Some(warden) = class.find::<WardenEntity>() {
                    warden.on_sonic_boom(cx);
                }
                None
            }
            event::ARMADILLO_PEEKING => {
                if let Some(armadillo) = class.find::<ArmadilloEntity>() {
                    armadillo.on_peeking(cx);
                }
                None
            }
            event::SHAKE => {
                if let Some(creaking) = class.find::<CreakingEntity>() {
                    creaking.create_particle_beam(cx);
                }
                None
            }
            // Bedrock has nothing for the others
            _ => None,
        };
        if let Some(event) = event {
            cx.play_entity_event(event, 0);
        }
    }
}

/// Bedrock only shows them if it throws the item by itself.
fn show_break_particles(cx: Cx) {
    let position = cx.entity.bedrock_position();
    if let Some(egg) = cx.class().find::<ThrowableEggEntity>() {
        let item = egg.item().map_or(0, |item| cx.bedrock_item_id(&item));
        for _ in 0..6 {
            cx.show_particle(ParticleType::IconCrack, position, item << 16);
        }
    } else if cx.java_type() == JavaEntityType::Snowball {
        for _ in 0..8 {
            cx.show_particle(ParticleType::SnowballPoof, position, 0);
        }
    }
}

/// Java clients calculate by themselves how a fishing rod pulls them.
fn pull_player(cx: Cx) {
    let player = cx.session.player_entity();
    let Some(hook) = cx.class().find::<FishingHookEntity>() else { return };
    if hook.target_geyser_id() != Some(player.geyser_id()) {
        return;
    }
    if let Some(owner) = hook.owner_geyser_id().and_then(|id| cx.entity_by_geyser_id(id)) {
        let motion = owner.position().sub(player.position()).mul(0.1);
        cx.session.send_packet(&SetEntityMotionPacket::new(player.geyser_id(), motion.into()));
    }
}

fn play_sound(cx: Cx, sound: u32) {
    cx.session.send_packet(&LevelSoundEventPacket {
        sound,
        position: cx.entity.bedrock_position().into(),
        extra_data: -1,
        ..Default::default()
    });
}

/// Bedrock knows how long a rabbit jumps, Java only that it does.
fn start_jump(cx: Cx) {
    let mut metadata = EntityDataMap::default();
    metadata.entries.insert(entity_data_id::JUMP_DURATION, EntityDataValue::Byte(3));
    cx.session.send_packet(&SetEntityDataPacket {
        runtime_entity_id: cx.entity.geyser_id(),
        metadata,
        ..Default::default()
    });
}

fn use_totem(cx: Cx) {
    /// `ContainerId.OFFHAND`
    const OFFHAND: u32 = 119;
    let session = cx.session;
    // Bedrock shows the animation only if a totem is in the hand. A server can use it from
    // elsewhere, so the client gets one for this moment.
    // https://github.com/GeyserMC/Geyser/issues/2446
    let has_totem = session.player_inventory().read().is_holding_totem(session.item_mappings());
    if !has_totem {
        let totem = session.item_mappings().get_totem_item_data();
        session.send_packet(&InventoryContentPacket::with_contents(OFFHAND, vec![totem]));
    }
    session.send_packet(&PlaySoundPacket::new(
        "random.totem",
        cx.entity.bedrock_position().into(),
        1.0,
        1.0 + rand::random::<f32>() * 0.1 - 0.05,
    ));
    cx.play_entity_event(EntityEventType::ConsumeTotem, 0);
    if !has_totem {
        let offhand = session.player_inventory().read().offhand().clone();
        let offhand = ItemTranslator::translate_to_bedrock(session, &offhand).to_item_data();
        session.send_packet(&InventoryContentPacket::with_contents(OFFHAND, vec![offhand]));
    }
}
