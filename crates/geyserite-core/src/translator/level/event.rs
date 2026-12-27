//! Translators for the Java level events that play a sound
//!
//! Ported from: org/geysermc/geyser/translator/level/event/LevelEventTranslator.java,
//!              org/geysermc/geyser/translator/level/event/PlaySoundEventTranslator.java,
//!              org/geysermc/geyser/translator/level/event/SoundEventEventTranslator.java,
//!              org/geysermc/geyser/translator/level/event/SoundLevelEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/level/event

use bedrock_protocol_rs::packet::{LevelEventPacket, LevelSoundEventPacket, PlaySoundPacket};
use bedrock_protocol_rs::types::{LevelEvent, Vector3f};
use geyserite_protocol_java::packets::ClientboundLevelEventPacket;

use crate::session::GeyserSession;

/// What Bedrock gets for a level event of effects.json
#[derive(Debug, Clone, PartialEq)]
pub enum LevelEventTranslator {
    SoundLevel {
        event: LevelEvent,
        data: i32,
    },
    /// `sound` is an id of `sound_events`
    SoundEvent {
        sound: u32,
        identifier: String,
        extra_data: i32,
    },
    /// `relative` sounds play at the block, the others at the player
    PlaySound {
        name: String,
        volume: f32,
        pitch_sub: bool,
        pitch_mul: f32,
        pitch_add: f32,
        relative: bool,
    },
}

impl LevelEventTranslator {
    pub fn translate(&self, session: &GeyserSession, packet: &ClientboundLevelEventPacket) {
        let position = Vector3f::new(packet.x as f32 + 0.5, packet.y as f32 + 0.5, packet.z as f32 + 0.5);
        match self {
            Self::SoundLevel { event, data } => {
                session.send_packet(&LevelEventPacket::new(event.id(), position, *data));
            }
            Self::SoundEvent { sound, identifier, extra_data } => {
                session.send_packet(&LevelSoundEventPacket {
                    relative_volume_disabled: packet.broadcast,
                    ..LevelSoundEventPacket::new(*sound, position)
                        .with_identifier(identifier)
                        .with_extra_data(*extra_data)
                });
            }
            Self::PlaySound { name, volume, pitch_sub, pitch_mul, pitch_add, relative } => {
                let position = if *relative {
                    position
                } else {
                    let player = session.player_entity().bedrock_position(session);
                    Vector3f::new(player.x, player.y, player.z)
                };
                // Replicates the randomness of the Java client
                let mut random = rand::random::<f32>();
                if *pitch_sub {
                    random -= rand::random::<f32>();
                }
                let pitch = random * pitch_mul + pitch_add;
                session.send_packet(&PlaySoundPacket::new(name.clone(), position, *volume, pitch));
            }
        }
    }
}
