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
    level_events, CreditsStatus, EntityEventPacket, EntityEventType, GameRuleData, GameRuleValue,
    GameRulesChangedPacket, LevelEventPacket, MoveMode, MovePlayerPacket, PlaySoundPacket,
    SetPlayerGameTypePacket, ShowCreditsPacket, TeleportationCause, TextPacket, TextType,
};
use bedrock_protocol_rs::types::Vector3f;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Game event types from Java server
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GameEvent {
    /// Start rain (sets rain strength to 0)
    StartRaining,
    /// Stop rain (sets rain strength to 1)
    StopRaining,
    /// Change rain strength
    RainLevelChange(f32),
    /// Change thunder strength
    ThunderLevelChange(f32),
    /// Change game mode
    ChangeGameMode(JavaGameMode),
    /// Win game (show credits)
    WinGame(WinGameValue),
    /// Elder guardian curse effect
    ElderGuardianEffect,
    /// Set immediate respawn gamerule
    ImmediateRespawn(bool),
    /// No respawn block available message
    NoRespawnBlockAvailable,
    /// Arrow hit player sound
    ArrowHitSound,
}

/// Java game modes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaGameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl JavaGameMode {
    /// Convert to Bedrock game type integer
    /// 0=Survival, 1=Creative, 2=Adventure, 6=Spectator
    pub fn to_bedrock(&self) -> i32 {
        match self {
            JavaGameMode::Survival => 0,
            JavaGameMode::Creative => 1,
            JavaGameMode::Adventure => 2,
            JavaGameMode::Spectator => 6,
        }
    }

    /// Get the numeric ID for session storage
    pub fn id(&self) -> u32 {
        match self {
            JavaGameMode::Survival => 0,
            JavaGameMode::Creative => 1,
            JavaGameMode::Adventure => 2,
            JavaGameMode::Spectator => 3,
        }
    }
}

/// Win game values
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinGameValue {
    /// Player has seen credits before
    SeenBefore,
    /// First time seeing credits
    FirstTime,
}

/// Simple game event packet for translation
pub struct GameEventPacket {
    pub event: GameEvent,
}

/// Translates Java game event packets
pub struct JavaGameEventTranslator;

impl PacketTranslator<GameEventPacket> for JavaGameEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: GameEventPacket) {
        match packet.event {
            GameEvent::StartRaining => {
                // START_RAIN actually sets rain to 0 (counterintuitive naming from Mojang)
                // This means "no rain" - send StopRaining to Bedrock
                tracing::debug!("Start raining event (setting rain strength to 0 = no rain)");
                let level_event = LevelEventPacket {
                    event_type: level_events::STOP_RAIN,
                    position: Vector3f::default(),
                    data: 10000, // Duration/intensity value
                };
                session.send_packet(&level_event);
            }
            GameEvent::StopRaining => {
                // STOP_RAIN actually sets rain to 1 (counterintuitive naming from Mojang)
                // This means "full rain" - send StartRaining to Bedrock
                tracing::debug!("Stop raining event (setting rain strength to 1 = full rain)");
                let level_event = LevelEventPacket {
                    event_type: level_events::START_RAIN,
                    position: Vector3f::default(),
                    data: 65535, // Full intensity
                };
                session.send_packet(&level_event);
            }
            GameEvent::RainLevelChange(strength) => {
                tracing::debug!("Rain level change: {}", strength);
                // strength > 0 means raining, strength == 0 means not raining
                if strength > 0.0 {
                    let level_event = LevelEventPacket {
                        event_type: level_events::START_RAIN,
                        position: Vector3f::default(),
                        data: (strength * 65535.0) as i32, // Scale to Bedrock intensity
                    };
                    session.send_packet(&level_event);
                } else {
                    let level_event = LevelEventPacket {
                        event_type: level_events::STOP_RAIN,
                        position: Vector3f::default(),
                        data: 0,
                    };
                    session.send_packet(&level_event);
                }
            }
            GameEvent::ThunderLevelChange(strength) => {
                tracing::debug!("Thunder level change: {}", strength);
                // strength > 0 means thundering, strength == 0 means not thundering
                if strength > 0.0 {
                    let level_event = LevelEventPacket {
                        event_type: level_events::START_THUNDER,
                        position: Vector3f::default(),
                        data: (strength * 65535.0) as i32,
                    };
                    session.send_packet(&level_event);
                } else {
                    let level_event = LevelEventPacket {
                        event_type: level_events::STOP_THUNDER,
                        position: Vector3f::default(),
                        data: 0,
                    };
                    session.send_packet(&level_event);
                }
            }
            GameEvent::ChangeGameMode(game_mode) => {
                let bedrock_mode = game_mode.to_bedrock();

                let set_game_type = SetPlayerGameTypePacket {
                    game_type: bedrock_mode,
                };

                tracing::debug!("Changing game mode to {:?}", game_mode);
                session.send_packet(&set_game_type);

                // Update session game mode and send adventure settings
                session.set_game_mode(game_mode.id());
                session.send_adventure_settings();

                let player = session.player_entity();
                if player.base().is_on_ground() && session.is_spectator() {
                    // The client would move strangely, because it thinks it is still on the ground
                    session.send_packet(&MovePlayerPacket {
                        runtime_entity_id: player.geyser_id(),
                        position: player.bedrock_position(session).into(),
                        rotation: player.base().bedrock_rotation().into(),
                        mode: MoveMode::Teleport,
                        teleportation_cause: TeleportationCause::Unknown,
                        on_ground: false,
                        ..Default::default()
                    });
                }

                // Creative players cannot use the crafting grid of their inventory
                crate::translator::inventory::update_crafting_grid(session);
            }
            GameEvent::WinGame(value) => {
                match value {
                    WinGameValue::SeenBefore => {
                        // Auto-respawn if player has seen credits before
                        tracing::debug!("Win game - seen before, sending respawn");
                        session.send_respawn_request();
                    }
                    WinGameValue::FirstTime => {
                        // Show credits for first time
                        let show_credits = ShowCreditsPacket {
                            runtime_entity_id: session.geyser_id(),
                            status: CreditsStatus::StartCredits,
                        };

                        tracing::debug!("Win game - first time, showing credits");
                        session.send_packet(&show_credits);
                    }
                }
            }
            GameEvent::ElderGuardianEffect => {
                // Send EntityEventPacket with ElderGuardianCurse to show the elder guardian ghost
                let packet = EntityEventPacket {
                    runtime_entity_id: session.geyser_id(),
                    event_type: EntityEventType::ElderGuardianCurse,
                    data: 0,
                    fire_at_position: None,
                };
                session.send_packet(&packet);
                tracing::debug!("Sent elder guardian curse effect");
            }
            GameEvent::ImmediateRespawn(immediate) => {
                // Send GameRulesChangedPacket to update the immediateRespawn gamerule
                let packet = GameRulesChangedPacket {
                    game_rules: vec![GameRuleData {
                        name: "doimmediaterespawn".to_string(),
                        editable: false,
                        value: GameRuleValue::Bool(immediate),
                    }],
                };
                session.send_packet(&packet);
                tracing::debug!("Set immediate respawn gamerule to {}", immediate);
            }
            GameEvent::NoRespawnBlockAvailable => {
                // Send message to player that their respawn point was obstructed
                // Use translation key for localized message
                let text_packet = TextPacket {
                    text_type: TextType::Translation,
                    needs_translation: true,
                    source_name: String::new(),
                    message: "block.minecraft.spawn.not_valid".to_string(),
                    parameters: vec![],
                    xuid: String::new(),
                    platform_chat_id: String::new(),
                    filtered_message: String::new(),
                };
                session.send_packet(&text_packet);
                tracing::debug!("Sent no respawn block available message");
            }
            GameEvent::ArrowHitSound => {
                // Send PlaySoundPacket for arrow hitting player
                let sound_packet = PlaySoundPacket {
                    sound: "random.orb".to_string(), // Arrow hit sound
                    position: session.player_entity().bedrock_position(session).into(),
                    volume: 0.5,
                    pitch: 0.6, // Lower pitch for arrow hit
                    loop_count: 0,
                    server_sound_handle: None,
                };
                session.send_packet(&sound_packet);
                tracing::debug!("Sent arrow hit sound");
            }
        }
    }
}
