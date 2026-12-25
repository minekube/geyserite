//! Java game event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaGameEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaGameEventTranslator.java
//!
//! Handles game events from the Java server including:
//! - Weather changes (rain, thunder)
//! - Game mode changes
//! - Win game (credits)
//! - Immediate respawn setting

use bedrock_protocol_rs::packet::{
    CreditsStatus, EntityEventPacket, EntityEventType, GameRuleData, GameRulesChangedPacket,
    MoveMode, MovePlayerPacket, PlaySoundPacket, ShowCreditsPacket, TeleportationCause,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::clientbound::ClientboundGameEventPacket;
use geyserite_protocol_java::packets::common::GameMode;

use crate::entity::{Entity, Vec3f};
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::PacketTranslator;

/// The ordinals of `GameEvent` in MCProtocolLib
mod game_event {
    pub const NO_RESPAWN_BLOCK_AVAILABLE: u8 = 0;
    pub const START_RAINING: u8 = 1;
    pub const STOP_RAINING: u8 = 2;
    pub const CHANGE_GAME_MODE: u8 = 3;
    pub const WIN_GAME: u8 = 4;
    pub const PLAY_ARROW_HIT_SOUND: u8 = 6;
    pub const RAIN_LEVEL_CHANGE: u8 = 7;
    pub const THUNDER_LEVEL_CHANGE: u8 = 8;
    pub const GUARDIAN_ELDER_EFFECT: u8 = 10;
    pub const IMMEDIATE_RESPAWN: u8 = 11;
}

/// Translates events that affect the player or the whole world
pub struct JavaGameEventTranslator;

impl PacketTranslator<ClientboundGameEventPacket> for JavaGameEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundGameEventPacket) {
        let player = session.player_entity();
        match packet.event {
            // Yes, START_RAINING and STOP_RAINING are swapped in terms of what they cause the
            // client to do. This is how the Mojang mappings name them, so we go with it
            // It seems Mojang's intent was that START_RAINING would set the rain strength to 0 so
            // that it can then be incremented on a gradient by the server
            // The inverse is true for STOP_RAINING
            // This is indeed the behavior of the vanilla server
            // However, it seems most server software (at least Spigot and Paper) did not go along
            // with this. As a result many developers use these packets for the opposite of what
            // their names implies
            game_event::START_RAINING => session.update_rain(0.0),
            game_event::STOP_RAINING => session.update_rain(1.0),
            game_event::RAIN_LEVEL_CHANGE => session.update_rain(packet.value),
            game_event::THUNDER_LEVEL_CHANGE => session.update_thunder(packet.value),
            game_event::CHANGE_GAME_MODE => {
                let game_mode = GameMode::from_id(packet.value as i8).unwrap_or(GameMode::Survival);
                session.change_game_mode(game_mode);
                session.send_adventure_settings();

                if player.is_on_ground() && game_mode == GameMode::Spectator {
                    // Fix a bug where the player has glitched movement and thinks they are still on
                    // the ground
                    session.send_packet(&MovePlayerPacket {
                        runtime_entity_id: player.geyser_id(),
                        position: vector(player.bedrock_position()),
                        rotation: vector(player.base().bedrock_rotation()),
                        mode: MoveMode::Teleport,
                        on_ground: false,
                        riding_runtime_entity_id: 0,
                        teleportation_cause: TeleportationCause::Unknown,
                        entity_type: 0,
                        tick: 0,
                    });
                }

                // Update the crafting grid to add/remove barriers for creative inventory
                crate::translator::inventory::update_crafting_grid(session);
            }
            // The player has seen the credits before
            game_event::WIN_GAME if packet.value as i32 == 0 => session.send_respawn_request(),
            game_event::WIN_GAME => {
                session.send_packet(&ShowCreditsPacket {
                    runtime_entity_id: player.geyser_id(),
                    status: CreditsStatus::StartCredits,
                });
            }
            game_event::GUARDIAN_ELDER_EFFECT => {
                // The value determines if a sound should be made or not,
                // but that doesn't seem to be controllable on Bedrock Edition
                session.send_packet(&EntityEventPacket::new(
                    player.geyser_id(),
                    EntityEventType::ElderGuardianCurse,
                    0,
                ));
            }
            game_event::IMMEDIATE_RESPAWN => {
                let is_immediate = packet.value as i32 == 1;
                session.send_packet(&GameRulesChangedPacket {
                    game_rules: vec![GameRuleData::bool_rule("doimmediaterespawn", is_immediate)],
                });
            }
            game_event::NO_RESPAWN_BLOCK_AVAILABLE => {
                // Not sent as a proper message? Odd.
                session.send_message(&MinecraftLocale::get_locale_string(
                    "block.minecraft.spawn.not_valid",
                    &session.locale(),
                ));
            }
            game_event::PLAY_ARROW_HIT_SOUND => {
                session.send_packet(&PlaySoundPacket {
                    sound: "random.orb".to_string(),
                    position: vector(player.bedrock_position()),
                    volume: 0.5,
                    pitch: 0.5,
                    loop_count: 0,
                    server_sound_handle: None,
                });
            }
            // 5: Java demo, 9: sting of a pufferfish, 12: limited crafting, 13: chunks follow
            _ => {}
        }
    }
}

fn vector(it: Vec3f) -> Vector3f {
    Vector3f::new(it.x, it.y, it.z)
}
