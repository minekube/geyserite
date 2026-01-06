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

use bedrockrs_proto::v786::enums::{GameType, LevelEvent as BedrockLevelEvent};
use bedrockrs_proto::v786::packets::{LevelEventPacket, SetPlayerGameTypePacket, ShowCreditsPacket, CreditsState};
use bedrockrs_proto::v786::types::ActorRuntimeID;
use bedrockrs_proto::v786::GamePackets;
use vek::Vec3;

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
    /// Convert to Bedrock GameType
    pub fn to_bedrock(&self) -> GameType {
        match self {
            JavaGameMode::Survival => GameType::Survival,
            JavaGameMode::Creative => GameType::Creative,
            JavaGameMode::Adventure => GameType::Adventure,
            JavaGameMode::Spectator => GameType::Spectator,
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
                    event_id: BedrockLevelEvent::StopRaining as i32,
                    position: Vec3::zero(),
                    data: 10000, // Duration/intensity value
                };
                session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
            }
            GameEvent::StopRaining => {
                // STOP_RAIN actually sets rain to 1 (counterintuitive naming from Mojang)
                // This means "full rain" - send StartRaining to Bedrock
                tracing::debug!("Stop raining event (setting rain strength to 1 = full rain)");
                let level_event = LevelEventPacket {
                    event_id: BedrockLevelEvent::StartRaining as i32,
                    position: Vec3::zero(),
                    data: 65535, // Full intensity
                };
                session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
            }
            GameEvent::RainLevelChange(strength) => {
                tracing::debug!("Rain level change: {}", strength);
                // strength > 0 means raining, strength == 0 means not raining
                if strength > 0.0 {
                    let level_event = LevelEventPacket {
                        event_id: BedrockLevelEvent::StartRaining as i32,
                        position: Vec3::zero(),
                        data: (strength * 65535.0) as i32, // Scale to Bedrock intensity
                    };
                    session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
                } else {
                    let level_event = LevelEventPacket {
                        event_id: BedrockLevelEvent::StopRaining as i32,
                        position: Vec3::zero(),
                        data: 0,
                    };
                    session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
                }
            }
            GameEvent::ThunderLevelChange(strength) => {
                tracing::debug!("Thunder level change: {}", strength);
                // strength > 0 means thundering, strength == 0 means not thundering
                if strength > 0.0 {
                    let level_event = LevelEventPacket {
                        event_id: BedrockLevelEvent::StartThunderstorm as i32,
                        position: Vec3::zero(),
                        data: (strength * 65535.0) as i32,
                    };
                    session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
                } else {
                    let level_event = LevelEventPacket {
                        event_id: BedrockLevelEvent::StopThunderstorm as i32,
                        position: Vec3::zero(),
                        data: 0,
                    };
                    session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
                }
            }
            GameEvent::ChangeGameMode(game_mode) => {
                let bedrock_mode = game_mode.to_bedrock();

                let set_game_type = SetPlayerGameTypePacket {
                    player_game_type: bedrock_mode,
                };

                tracing::debug!("Changing game mode to {:?}", game_mode);
                session.queue_upstream_packet(GamePackets::SetPlayerGameType(set_game_type));

                // Update session game mode and send adventure settings
                session.set_game_mode(game_mode.id());
                session.send_adventure_settings();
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
                            player_runtime_id: ActorRuntimeID(session.geyser_id()),
                            credits_state: CreditsState::Start,
                        };

                        tracing::debug!("Win game - first time, showing credits");
                        session.queue_upstream_packet(GamePackets::ShowCredits(show_credits));
                    }
                }
            }
            GameEvent::ElderGuardianEffect => {
                // Send ActorEventPacket with GuardianMiningFatigue to show the elder guardian ghost
                use bedrockrs_proto::v786::packets::ActorEventPacket;
                use bedrockrs_proto::v786::enums::ActorEvent;

                let packet = ActorEventPacket {
                    target_runtime_id: ActorRuntimeID(session.geyser_id()),
                    event_id: ActorEvent::GuardianMiningFatigue,
                    data: 0,
                };
                session.queue_upstream_packet(GamePackets::ActorEvent(packet));
                tracing::debug!("Sent elder guardian curse effect");
            }
            GameEvent::ImmediateRespawn(immediate) => {
                // Send GameRulesChangedPacket to update the immediateRespawn gamerule
                use bedrockrs_proto::v786::packets::GameRulesChangedPacket;
                use bedrockrs_proto::v786::types::{GameRulesChangedPacketData, GameRuleChanged, Type};

                let packet = GameRulesChangedPacket {
                    rules_data: GameRulesChangedPacketData {
                        rules_list: vec![GameRuleChanged {
                            rule_name: "doimmediaterespawn".to_string(),
                            can_be_modified_by_player: false,
                            rule_type: Type::Bool(immediate),
                        }],
                    },
                };
                session.queue_upstream_packet(GamePackets::GameRulesChanged(packet));
                tracing::debug!("Set immediate respawn gamerule to {}", immediate);
            }
            GameEvent::NoRespawnBlockAvailable => {
                // Send message to player that their respawn point was obstructed
                use bedrockrs_proto::v786::packets::TextPacket;
                use bedrockrs_proto::v786::enums::TextPacketType;

                // Use translation key for localized message
                let packet = TextPacket {
                    message_type: TextPacketType::Translate {
                        message: "block.minecraft.spawn.not_valid".to_string(),
                        parameter_list: vec![],
                    },
                    localize: true,
                    sender_xuid: String::new(),
                    platform_id: String::new(),
                    filtered_message: String::new(),
                };
                session.queue_upstream_packet(GamePackets::Text(packet));
                tracing::debug!("Sent no respawn block available message");
            }
            GameEvent::ArrowHitSound => {
                // Send PlaySoundPacket for arrow hitting player
                use bedrockrs_proto::v786::packets::PlaySoundPacket;
                use bedrockrs_proto::v786::types::NetworkBlockPosition;

                // Get player position for sound location
                let pos = session.player_entity().base().position();
                let packet = PlaySoundPacket {
                    name: "random.orb".to_string(), // Arrow hit sound
                    position: NetworkBlockPosition {
                        x: (pos.x * 8.0) as i32, // Bedrock uses fixed-point
                        y: pos.y as u32,
                        z: (pos.z * 8.0) as i32,
                    },
                    volume: 0.5,
                    pitch: 0.6, // Lower pitch for arrow hit
                };
                session.queue_upstream_packet(GamePackets::PlaySound(packet));
                tracing::debug!("Sent arrow hit sound");
            }
        }
    }
}
