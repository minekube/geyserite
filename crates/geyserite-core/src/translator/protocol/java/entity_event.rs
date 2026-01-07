//! Java entity event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaEntityEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaEntityEventTranslator.java
//!
//! Handles various entity events like death, taming, eating, etc.
//! This is a simplified version - the full Java implementation has complex entity-specific handling.

use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};

use geyserite_protocol_java::packets::clientbound::ClientboundEntityEventPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java entity event IDs (from MCProtocolLib EntityEvent enum)
/// These are the ordinal values of the enum
#[repr(i8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum JavaEntityEvent {
    TippedArrowEmitParticles = 0,
    RabbitJumpOrMinecartSpawnerDelayReset = 1,
    LivingHurt = 2,
    LivingDeath = 3,
    Attack = 4,
    StopAttack = 5,
    TameableTamingFailed = 6,
    TameableTamingSucceeded = 7,
    WolfShakeWater = 8,
    PlayerFinishUsingItem = 9,
    SheepGrazeOrTntCartExplode = 10,
    IronGolemHoldPoppy = 11,
    VillagerMate = 12,
    VillagerAngry = 13,
    VillagerHappy = 14,
    WitchEmitParticles = 15,
    ZombieVillagerCure = 16,
    FireworkExplode = 17,
    AnimalEmitHearts = 18,
    SquidResetRotation = 19,
    MobEmitSmoke = 20,
    GuardianMakeSound = 21,
    PlayerEnableReducedDebug = 22,
    PlayerDisableReducedDebug = 23,
    PlayerOpPermissionLevel0 = 24,
    PlayerOpPermissionLevel1 = 25,
    PlayerOpPermissionLevel2 = 26,
    PlayerOpPermissionLevel3 = 27,
    PlayerOpPermissionLevel4 = 28,
    LivingShieldBlock = 29,
    LivingShieldBreak = 30,
    FishingHookPullPlayer = 31,
    ArmorStandHit = 32,
    LivingHurtThorns = 33,
    IronGolemEmptyHand = 34,
    TotemOfUndyingMakeSound = 35,
    LivingDrown = 36,
    LivingBurn = 37,
    DolphinHappy = 38,
    RavagerStunned = 39,
    OcelotTamingFailed = 40,
    OcelotTamingSucceeded = 41,
    VillagerSweat = 42,
    PlayerEmitCloud = 43,
    LivingHurtSweetBerryBush = 44,
    FoxEating = 45,
    LivingTeleport = 46,
    LivingEquipmentBreakMainHand = 47,
    LivingEquipmentBreakOffHand = 48,
    LivingEquipmentBreakHead = 49,
    LivingEquipmentBreakChest = 50,
    LivingEquipmentBreakLegs = 51,
    LivingEquipmentBreakFeet = 52,
    HoneyBlockSlide = 53,
    HoneyBlockLand = 54,
    PlayerSwapSameItem = 55,
    WolfShakeWaterStop = 56,
    LivingFreeze = 57,
    GoatLoweringHead = 58,
    GoatStopLoweringHead = 59,
    MakePoofParticles = 60,
    WardenReceiveSignal = 61,
    WardenSonicBoom = 62,
    SnifferMakeSound = 63,
    ArmadilloPeeking = 64,
    LivingEquipmentBreakBody = 65,
    Shake = 66,
    DrownParticles = 67,
    SaddleBreak = 68,
    RavagerRoared = 69,
}

impl JavaEntityEvent {
    fn from_id(id: i8) -> Option<Self> {
        if id >= 0 && id <= 69 {
            // Safe because we checked bounds
            Some(unsafe { std::mem::transmute(id) })
        } else {
            None
        }
    }
}

/// Translates Java entity event packets
///
/// This handles a wide variety of entity events. The full implementation
/// in Java Geyser has entity-specific handling, but this basic version
/// handles the most common events.
pub struct JavaEntityEventTranslator;

impl PacketTranslator<ClientboundEntityEventPacket> for JavaEntityEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundEntityEventPacket) {
        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("Received entity event for unknown entity {}", packet.entity_id);
                return;
            }
        };

        let geyser_id = entity.geyser_id();
        drop(entity_cache);

        let java_event = match JavaEntityEvent::from_id(packet.event_id) {
            Some(e) => e,
            None => {
                tracing::debug!("Unknown entity event ID: {}", packet.event_id);
                return;
            }
        };

        // Map Java entity event to Bedrock actor event
        let bedrock_event = match java_event {
            // Player debug/permission events - these affect session state, not visual
            JavaEntityEvent::PlayerEnableReducedDebug => {
                session.set_reduced_debug_info(true);
                return;
            }
            JavaEntityEvent::PlayerDisableReducedDebug => {
                session.set_reduced_debug_info(false);
                return;
            }
            JavaEntityEvent::PlayerOpPermissionLevel0 => {
                session.set_op_permission_level(0);
                return;
            }
            JavaEntityEvent::PlayerOpPermissionLevel1 => {
                session.set_op_permission_level(1);
                return;
            }
            JavaEntityEvent::PlayerOpPermissionLevel2 => {
                session.set_op_permission_level(2);
                return;
            }
            JavaEntityEvent::PlayerOpPermissionLevel3 => {
                session.set_op_permission_level(3);
                return;
            }
            JavaEntityEvent::PlayerOpPermissionLevel4 => {
                session.set_op_permission_level(4);
                return;
            }

            // Standard events that map directly
            JavaEntityEvent::LivingDeath => EntityEventType::Death,
            JavaEntityEvent::LivingHurt | JavaEntityEvent::LivingHurtThorns |
            JavaEntityEvent::LivingHurtSweetBerryBush | JavaEntityEvent::LivingDrown |
            JavaEntityEvent::LivingBurn | JavaEntityEvent::LivingFreeze => EntityEventType::Hurt,
            JavaEntityEvent::WolfShakeWater => EntityEventType::ShakeWetness,
            JavaEntityEvent::TameableTamingFailed | JavaEntityEvent::OcelotTamingFailed => EntityEventType::TameFailed,
            JavaEntityEvent::TameableTamingSucceeded | JavaEntityEvent::OcelotTamingSucceeded => EntityEventType::TameSucceeded,
            JavaEntityEvent::VillagerAngry => EntityEventType::VillagerAngry,
            JavaEntityEvent::VillagerHappy => EntityEventType::VillagerHappy,
            JavaEntityEvent::VillagerMate | JavaEntityEvent::AnimalEmitHearts => EntityEventType::LoveParticles,
            JavaEntityEvent::WitchEmitParticles => EntityEventType::WitchHatMagic,
            JavaEntityEvent::FireworkExplode => EntityEventType::FireworkExplode,
            JavaEntityEvent::IronGolemHoldPoppy => EntityEventType::GolemFlowerOffer,
            JavaEntityEvent::IronGolemEmptyHand => EntityEventType::GolemFlowerWithdraw,
            JavaEntityEvent::Attack => EntityEventType::AttackStart,
            JavaEntityEvent::StopAttack => EntityEventType::AttackStop,
            JavaEntityEvent::GoatLoweringHead => EntityEventType::AttackStart,
            JavaEntityEvent::GoatStopLoweringHead => EntityEventType::AttackStop,
            JavaEntityEvent::WardenReceiveSignal => EntityEventType::VibrationDetected,
            JavaEntityEvent::MakePoofParticles => EntityEventType::DeathSmokeCloud,
            JavaEntityEvent::WolfShakeWaterStop => EntityEventType::ShakeWetnessStop,

            // Events that need special handling or aren't directly mapped
            JavaEntityEvent::PlayerFinishUsingItem => {
                // Clear USING_ITEM flag on entity
                use crate::entity::base::EntityFlag;
                let entity_cache = session.entity_cache().read();
                if let Some(entity) = entity_cache.get_entity_by_geyser_id(geyser_id) {
                    entity.base().set_flag(EntityFlag::UsingItem, false);
                }
                drop(entity_cache);
                EntityEventType::WitchDrinkPotion
            }
            JavaEntityEvent::SheepGrazeOrTntCartExplode => {
                // TODO: Check entity type - sheep eat grass, TNT cart explodes
                EntityEventType::EatGrass
            }
            JavaEntityEvent::TotemOfUndyingMakeSound => {
                // TODO: Complex handling with inventory workaround
                tracing::debug!("Totem of undying event not fully implemented");
                return;
            }

            // Events we don't handle yet
            JavaEntityEvent::SquidResetRotation |
            JavaEntityEvent::TippedArrowEmitParticles |
            JavaEntityEvent::RabbitJumpOrMinecartSpawnerDelayReset |
            JavaEntityEvent::ZombieVillagerCure |
            JavaEntityEvent::MobEmitSmoke |
            JavaEntityEvent::GuardianMakeSound |
            JavaEntityEvent::LivingShieldBlock |
            JavaEntityEvent::LivingShieldBreak |
            JavaEntityEvent::FishingHookPullPlayer |
            JavaEntityEvent::ArmorStandHit |
            JavaEntityEvent::DolphinHappy |
            JavaEntityEvent::RavagerStunned |
            JavaEntityEvent::VillagerSweat |
            JavaEntityEvent::PlayerEmitCloud |
            JavaEntityEvent::FoxEating |
            JavaEntityEvent::LivingTeleport |
            JavaEntityEvent::LivingEquipmentBreakMainHand |
            JavaEntityEvent::LivingEquipmentBreakOffHand |
            JavaEntityEvent::LivingEquipmentBreakHead |
            JavaEntityEvent::LivingEquipmentBreakChest |
            JavaEntityEvent::LivingEquipmentBreakLegs |
            JavaEntityEvent::LivingEquipmentBreakFeet |
            JavaEntityEvent::LivingEquipmentBreakBody |
            JavaEntityEvent::HoneyBlockSlide |
            JavaEntityEvent::HoneyBlockLand |
            JavaEntityEvent::PlayerSwapSameItem |
            JavaEntityEvent::Shake |
            JavaEntityEvent::WardenSonicBoom |
            JavaEntityEvent::SnifferMakeSound |
            JavaEntityEvent::ArmadilloPeeking |
            JavaEntityEvent::DrownParticles |
            JavaEntityEvent::SaddleBreak |
            JavaEntityEvent::RavagerRoared => {
                tracing::trace!("Unhandled entity event: {:?}", java_event);
                return;
            }
        };

        tracing::debug!(
            "Sending entity event {:?} -> {:?} for entity {}",
            java_event,
            bedrock_event,
            packet.entity_id
        );

        let event_packet = EntityEventPacket {
            runtime_entity_id: geyser_id,
            event_type: bedrock_event,
            data: 0,
        };

        if session.is_spawned() {
            session.send_packet(&event_packet);
        } else {
            session.queue_post_start_game_packet(&event_packet);
        }
    }
}
