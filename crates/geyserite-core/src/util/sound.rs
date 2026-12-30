//! Sounds of Java and what Bedrock plays for them
//!
//! Ported from: org/geysermc/geyser/util/SoundUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SoundUtils.java

use bedrock_protocol_rs::packet::{LevelSoundEventPacket, PlaySoundPacket, SoundAttachOptions};
use bedrock_protocol_rs::types::Vector3f;
use nbtx::Value;

use crate::registry::r#type::SoundMapping;
use crate::registry::SoundRegistries;
use crate::session::{EntityRef, GeyserSession};
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::with_namespace;

/// Reads the `sound_event` in the data of a registry entry, which is a text or has a `sound_id`
///
/// Ported from: `SoundUtils.readSoundEvent`
pub fn read_sound_event(data: &Compound, context: &str) -> Option<String> {
    let sound = match data.get("sound_event") {
        Some(Value::String(sound)) => Some(sound.as_str()),
        Some(Value::Compound(sound)) => sound.string_or_none("sound_id"),
        _ => None,
    };
    if sound.is_none() {
        tracing::debug!("Unable to read the sound event of {context}");
    }
    sound.map(|sound| with_namespace(sound).into_owned())
}

/// What Bedrock plays for a sound of Java. Custom sounds have the same name in the resource pack.
pub fn translate_sound_event(java: &str) -> SoundMapping {
    let java = with_namespace(java);
    SoundRegistries::sound(&java).unwrap_or_else(|| {
        tracing::debug!("[PlaySound] Defaulting to sound server gave us for {java}");
        SoundMapping::new(java.strip_prefix("minecraft:").unwrap_or(&java).to_string())
    })
}

pub fn translate_play_sound(java: &str, position: Vector3f, volume: f32, pitch: f32) -> PlaySoundPacket {
    let mapping = translate_sound_event(java);
    PlaySoundPacket::new(mapping.sound, position, volume * mapping.volume, pitch * mapping.pitch)
}

/// Plays a sound of Java for the player
pub fn play_sound(session: &GeyserSession, java: &str, position: Vector3f, volume: f32, pitch: f32) {
    session.send_packet(&translate_play_sound(java, position, volume, pitch));
}

/// Plays a sound of Java that follows the entity, if the client can do that
pub fn play_entity_sound(session: &GeyserSession, java: &str, entity: &EntityRef, volume: f32, pitch: f32) {
    let position = entity.bedrock_position(session).into();
    session.send_packet(&PlaySoundPacket {
        sound_attach_options: Some(SoundAttachOptions { runtime_entity_id: entity.base().geyser_id() }),
        ..translate_play_sound(java, position, volume, pitch)
    });
}

/// `GeyserSession.playSoundEvent` of Java. `sound` is an id of `sound_events`.
pub fn play_sound_event(session: &GeyserSession, sound: u32, position: Vector3f) {
    session.send_packet(&LevelSoundEventPacket::new(sound, position).with_identifier(":").with_extra_data(-1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sounds_have_the_volume_and_pitch_of_the_mapping() {
        let position = Vector3f::new(1.0, 2.0, 3.0);
        let session = GeyserSession::for_test().await;
        for (java, bedrock, volume, pitch) in [
            ("minecraft:entity.pig.death", "mob.pig.death", 0.5, 1.5),
            // Builtin sounds come without a namespace
            ("entity.pig.death", "mob.pig.death", 0.5, 1.5),
            ("entity.parrot.imitate.evoker", "mob.evocation_illager.cast_spell", 0.5 * 0.6, 1.5 * 1.8),
            ("custom:sound", "custom:sound", 0.5, 1.5),
            ("minecraft:not_in_the_game", "not_in_the_game", 0.5, 1.5),
        ] {
            play_sound(&session, java, position, 0.5, 1.5);
            let expected = PlaySoundPacket::new(bedrock, position, volume, pitch);
            assert_eq!(session.take_sent::<PlaySoundPacket>(), [expected], "{java}");
        }
    }

    /// The sounds of Java's combat. Two of them come from the integrated pack, as Bedrock doesn't have them
    #[tokio::test]
    async fn every_attack_has_its_own_sound() {
        use std::io::Read;

        let session = GeyserSession::for_test().await;
        let pack = std::io::Cursor::new(crate::resources::read("GeyserIntegratedPack.mcpack").unwrap());
        let mut definitions = String::new();
        let mut pack = zip::ZipArchive::new(pack).unwrap();
        pack.by_name("sounds/sound_definitions.json").unwrap().read_to_string(&mut definitions).unwrap();
        let definitions: serde_json::Value = serde_json::from_str(&definitions).unwrap();
        for (java, bedrock) in [
            ("sweep", "geyseropt:entity.player.attack.sweep"),
            ("knockback", "geyseropt:entity.player.attack.knockback"),
            ("crit", "game.player.attack.critical"),
            ("strong", "game.player.attack.strong"),
            ("weak", "game.player.attack.nodamage"),
            ("nodamage", "game.player.attack.nodamage"),
        ] {
            let position = Vector3f::new(1.0, 2.0, 3.0);
            play_sound(&session, &format!("minecraft:entity.player.attack.{java}"), position, 1.0, 1.0);
            assert_eq!(session.take_sent::<PlaySoundPacket>()[0].sound, bedrock);
            if bedrock.starts_with("geyseropt:") {
                let sounds = &definitions["sound_definitions"][bedrock]["sounds"];
                for sound in sounds.as_array().unwrap() {
                    let file = format!("{}.ogg", sound["name"].as_str().unwrap());
                    assert!(pack.by_name(&file).unwrap().size() > 1000, "{file}");
                }
            }
        }
    }
}
