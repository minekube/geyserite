//! Level events: particles, animations and sounds at a block
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelEventTranslator.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{
    sound_events, ClientboundUpdateSoundDataPacket, LevelEventGenericPacket, LevelEventPacket,
    LevelSoundEventPacket, PlaySoundPacket, RecordStartedPacket, SoundData, SpawnParticleEffectPacket,
    StopSoundPacket, TextPacket, TextType,
};
use bedrock_protocol_rs::types::{LevelEvent, ParticleType, Vector3f, Vector3i};
use geyserite_protocol_java::data::level::LevelEventType;
use nbtx::Value;

use crate::registry::java::JavaRegistries;
use crate::registry::{sound_level_event, ParticleEventType};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::text::convert_message;
use crate::util::sound::{play_sound_event, translate_play_sound};

pub use geyserite_protocol_java::packets::ClientboundLevelEventPacket;

pub struct JavaLevelEventTranslator;

impl PacketTranslator<ClientboundLevelEventPacket> for JavaLevelEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelEventPacket) {
        let Some(event) = LevelEventType::from_id(packet.event_id) else {
            return;
        };
        let pos = add(block_corner(&packet), 0.5, 0.5, 0.5);
        // Every record has its own sound on Bedrock
        if event == LevelEventType::SOUND_PLAY_JUKEBOX_SONG {
            play_jukebox_song(session, &packet, pos);
        } else if let Some(sound) = sound_level_event(event) {
            sound.translate(session, &packet);
        } else if let Some(effect) = translate_effect(session, event, &packet, pos) {
            // Bedrock versions without the particle don't get it
            if let Some(id) = effect.event.id_for_protocol(session.protocol_version()) {
                session.send_packet(&LevelEventPacket::new(id, effect.position, effect.data));
            }
        }
    }
}

struct Effect {
    event: ParticleEventType,
    position: Vector3f,
    data: i32,
}

/// Sends the sound of an event, and returns the effect that is left to send
fn translate_effect(
    session: &GeyserSession,
    event: LevelEventType,
    packet: &ClientboundLevelEventPacket,
    pos: Vector3f,
) -> Option<Effect> {
    use LevelEventType as Java;

    let data = packet.data;
    let effect = |event, position, data| {
        Some(Effect { event: ParticleEventType::LevelEvent(event), position, data })
    };
    let particle = |particle| {
        Some(Effect { event: ParticleEventType::Particle(particle), position: pos, data: 0 })
    };
    let sound = |sound| {
        session.send_packet(&block_sound(sound, pos));
    };

    match event {
        Java::PARTICLES_AND_SOUND_BRUSH_BLOCK_COMPLETE => {
            play_sound_event(session, sound_events::BRUSH_COMPLETED, pos);
            particle(ParticleType::BrushDust)
        }
        Java::COMPOSTER_FILL => {
            sound(if data > 0 {
                sound_events::COMPOSTER_FILL_LAYER
            } else {
                sound_events::COMPOSTER_FILL
            });
            effect(LevelEvent::ParticleCropGrowth, pos, 0)
        }
        Java::LAVA_FIZZ => {
            sound(sound_events::EXTINGUISH_FIRE);
            effect(LevelEvent::ParticleEvaporate, add(pos, -0.5, 0.7, -0.5), 0)
        }
        Java::REDSTONE_TORCH_BURNOUT => {
            sound(sound_events::EXTINGUISH_FIRE);
            effect(LevelEvent::ParticleEvaporate, add(pos, -0.5, 0.0, -0.5), 0)
        }
        Java::END_PORTAL_FRAME_FILL => {
            sound(sound_events::BLOCK_END_PORTAL_FRAME_FILL);
            effect(LevelEvent::ParticleEvaporate, add(pos, -0.5, 0.3125, -0.5), 0)
        }
        Java::PARTICLES_SHOOT_SMOKE | Java::PARTICLES_SHOOT_WHITE_SMOKE => {
            // The remainder is the direction: down, up, north, south, west, east
            let (smoke, x, y, z) = match (data % 6).abs() {
                0 => (4, 0.0, -0.9, 0.0),
                1 => (4, 0.0, 0.5, 0.0),
                2 => (1, 0.0, -0.2, -0.7),
                3 => (7, 0.0, -0.2, 0.7),
                4 => (3, -0.7, -0.2, 0.0),
                _ => (5, 0.7, -0.2, 0.0),
            };
            let kind = if event == Java::PARTICLES_SHOOT_SMOKE {
                LevelEvent::ParticleShoot
            } else {
                LevelEvent::ParticleShootWhiteSmoke
            };
            effect(kind, add(pos, x, y, z), smoke)
        }
        // Servers send the one with a sound (2001) when others break a block. Geyser lost it by
        // mistake: MCProtocolLib renamed 2001 for 26.3 and gave its old name to the new 2014, which
        // is the only one Geyser handles since then. Nobody would see or hear blocks break.
        Java::PARTICLES_DESTROY_BLOCK | Java::PARTICLES_AND_SOUND_DESTROY_BLOCK => {
            effect(LevelEvent::ParticleDestroyBlock, pos, session.bedrock_block_id(data) as i32)
        }
        Java::PARTICLES_SPELL_POTION_SPLASH | Java::PARTICLES_INSTANT_POTION_SPLASH => {
            sound(sound_events::GLASS);
            effect(LevelEvent::ParticlePotionSplash, add(pos, 0.0, -0.5, 0.0), data)
        }
        Java::PARTICLES_EYE_OF_ENDER_DEATH => effect(LevelEvent::ParticleEyeOfEnderDeath, pos, 0),
        Java::PARTICLES_MOBBLOCK_SPAWN => effect(LevelEvent::ParticleMobBlockSpawn, pos, 0),
        Java::PARTICLES_AND_SOUND_PLANT_GROWTH => effect(LevelEvent::ParticleCropGrowth, pos, data),
        // Both are small green sparkles
        Java::PARTICLES_EGG_CRACK => particle(ParticleType::VillagerHappy),
        Java::PARTICLES_DRAGON_FIREBALL_SPLASH => {
            if data == 1 {
                sound(sound_events::EXPLODE);
            }
            effect(LevelEvent::ParticleEyeOfEnderDeath, pos, 0)
        }
        Java::PARTICLES_DRAGON_BLOCK_BREAK => particle(ParticleType::DragonDestroyBlock),
        Java::PARTICLES_WATER_EVAPORATING => {
            effect(LevelEvent::ParticleEvaporateWater, add(pos, -0.5, 0.5, -0.5), 0)
        }
        Java::ANIMATION_END_GATEWAY_SPAWN => {
            sound(sound_events::EXPLODE);
            effect(LevelEvent::ParticleExplosion, pos, 0)
        }
        Java::ANIMATION_SPAWN_COBWEB => effect(LevelEvent::AnimationSpawnCobweb, pos, 0),
        Java::ANIMATION_VAULT_ACTIVATE => effect(LevelEvent::AnimationVaultActivate, pos, 0),
        Java::ANIMATION_VAULT_DEACTIVATE => effect(LevelEvent::AnimationVaultDeactivate, pos, 0),
        Java::ANIMATION_VAULT_EJECT_ITEM => effect(LevelEvent::AnimationVaultEjectItem, pos, 0),
        Java::ANIMATION_TRIAL_SPAWNER_EJECT_ITEM => {
            send_trial_spawner_sound(session, "trial_spawner.eject_item", pos);
            None
        }
        Java::DRIPSTONE_DRIP => effect(LevelEvent::ParticleDripstoneDrip, pos, 0),
        Java::PARTICLES_ELECTRIC_SPARK => effect(LevelEvent::ParticleElectricSpark, pos, 0),
        Java::PARTICLES_WAX_ON => effect(LevelEvent::ParticleWaxOn, pos, 0),
        Java::PARTICLES_WAX_OFF => effect(LevelEvent::ParticleWaxOff, pos, 0),
        Java::PARTICLES_SCRAPE => effect(LevelEvent::ParticleScrape, pos, 0),
        Java::PARTICLES_SCULK_CHARGE => {
            session.send_packet(&sculk_charge(packet));
            None
        }
        Java::PARTICLES_SCULK_SHRIEK => {
            let tag = block_position(packet, ["originX", "originY", "originZ"]);
            session.send_packet(
                &LevelEventGenericPacket::new(LevelEvent::ParticleSculkShriek.id()).with_tag(tag),
            );
            session.send_packet(&block_sound(
                sound_events::SCULK_SHRIEKER_SHRIEK,
                block_corner(packet),
            ));
            None
        }
        // Bedrock's own server uses y - 0.5, but this is where Java shows it
        Java::PARTICLES_TRIAL_SPAWNER_DETECT_PLAYER => {
            effect(LevelEvent::ParticleTrialSpawnerDetection, add(pos, -0.5, -0.75, -0.5), data)
        }
        Java::PARTICLES_TRIAL_SPAWNER_DETECT_PLAYER_OMINOUS => {
            send_ominous_trial_spawner_particles(session, pos);
            effect(LevelEvent::ParticleTrialSpawnerDetectionCharged, add(pos, -0.5, -0.75, -0.5), 0)
        }
        Java::PARTICLES_TRIAL_SPAWNER_BECOME_OMINOUS => {
            send_ominous_trial_spawner_particles(session, pos);
            effect(LevelEvent::ParticleTrialSpawnerBecomeCharged, add(pos, -0.5, -0.5, -0.5), 0)
        }
        // The data is 0 for orange flames, and 1 for the blue ones of ominous spawners
        Java::PARTICLES_TRIAL_SPAWNER_SPAWN_MOB_AT => {
            effect(LevelEvent::ParticleTrialSpawnerSpawning, pos, data)
        }
        Java::PARTICLES_TRIAL_SPAWNER_SPAWN => {
            send_trial_spawner_sound(session, "trial_spawner.spawn_mob", pos);
            effect(LevelEvent::ParticleTrialSpawnerSpawning, pos, data)
        }
        Java::PARTICLES_TRIAL_SPAWNER_SPAWN_ITEM => {
            effect(LevelEvent::ParticleTrialSpawnerEjecting, pos, 0)
        }
        Java::SOUND_STOP_JUKEBOX_SONG if session.protocol_version() >= 2193 => {
            if let Some(id) = session.world_cache().remove_playing_record(packet.x, packet.y, packet.z) {
                session.send_packet(&ClientboundUpdateSoundDataPacket {
                    server_sound_handle: id,
                    changes: vec![SoundData::Stop],
                });
            }
            None
        }
        Java::SOUND_STOP_JUKEBOX_SONG => {
            match session.world_cache().remove_active_record(packet.x, packet.y, packet.z) {
                Some(custom_record) => {
                    session.send_packet(&StopSoundPacket::stop_sound(custom_record));
                }
                None => sound(sound_events::STOP_RECORD),
            }
            None
        }
        _ => {
            tracing::debug!("Unhandled level event: {event:?}");
            None
        }
    }
}

fn play_jukebox_song(session: &GeyserSession, packet: &ClientboundLevelEventPacket, pos: Vector3f) {
    let registries = session.java_registries();
    let songs = registries.registry(JavaRegistries::JUKEBOX_SONG);
    let Some(song) = songs.get(packet.data) else { return };
    let Some(sound_event) = &song.sound_event else { return };
    let mut sound = translate_play_sound(sound_event, pos, 4.0, 1.0);
    if session.protocol_version() >= 2193 {
        let id = session.world_cache().add_playing_record(packet.x, packet.y, packet.z);
        sound.server_sound_handle = Some(id);
        session.send_packet(&sound);
        session.send_packet(&RecordStartedPacket {
            block_pos: Vector3i::new(packet.x, packet.y, packet.z),
            server_sound_handle: id,
        });
    } else {
        session.send_packet(&sound);
        // To stop it when the record is taken out
        session.world_cache().add_active_record(packet.x, packet.y, packet.z, sound.sound);
    }
    // Bedrock shows the names of its own songs
    if songs.key(packet.data).is_some_and(|key| !key.starts_with("minecraft:")) {
        session.send_packet(&TextPacket {
            text_type: TextType::JukeboxPopup,
            needs_translation: true,
            message: "record.nowPlaying".to_string(),
            parameters: vec![convert_message(&song.description, &session.locale())],
            ..Default::default()
        });
    }
}

/// The upper bits of the data are the charge, the lower six the faces of the block
fn sculk_charge(packet: &ClientboundLevelEventPacket) -> LevelEventGenericPacket {
    let charge = packet.data >> 6;
    let mut tag = block_position(packet, ["x", "y", "z"]);
    if charge <= 0 {
        return LevelEventGenericPacket::new(LevelEvent::SculkChargePop.id()).with_tag(tag);
    }
    // The Bedrock bit of down, up, north, south, west and east
    let facing = [0, 1, 4, 2, 3, 5]
        .into_iter()
        .enumerate()
        .filter(|(java, _)| packet.data >> java & 1 != 0)
        .fold(0, |facing, (_, bedrock)| facing | 1 << bedrock);
    tag.insert("charge".to_string(), Value::Short(charge as i16));
    tag.insert("facing".to_string(), Value::Short(facing));
    LevelEventGenericPacket::new(LevelEvent::SculkCharge.id()).with_tag(tag)
}

fn block_position(packet: &ClientboundLevelEventPacket, keys: [&str; 3]) -> HashMap<String, Value> {
    let values = [packet.x, packet.y, packet.z].map(Value::Int);
    keys.map(str::to_string).into_iter().zip(values).collect()
}

fn block_corner(packet: &ClientboundLevelEventPacket) -> Vector3f {
    Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32)
}

fn add(pos: Vector3f, x: f32, y: f32, z: f32) -> Vector3f {
    Vector3f::new(pos.x + x, pos.y + y, pos.z + z)
}

fn block_sound(sound: u32, pos: Vector3f) -> LevelSoundEventPacket {
    LevelSoundEventPacket::new(sound, pos).with_identifier("").with_extra_data(-1)
}

fn send_trial_spawner_sound(session: &GeyserSession, sound: &str, pos: Vector3f) {
    let pitch = 0.8 + rand::random::<f32>() * 0.3;
    session.send_packet(&PlaySoundPacket::new(sound, pos, 1.0, pitch));
}

/// Bedrock only plays the sound for ominous trial spawners, see
/// https://bugs.mojang.com/browse/MCPE-181465
fn send_ominous_trial_spawner_particles(session: &GeyserSession, pos: Vector3f) {
    session.send_packet(&SpawnParticleEffectPacket::new(
        session.bedrock_dimension() as u8,
        add(pos, -0.5, -0.75, -0.5),
        "minecraft:trial_spawner_detection_ominous",
    ));
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::VersionedPacket;

    use super::*;

    fn send<P: VersionedPacket>(session: &GeyserSession, event: LevelEventType, data: i32) -> Vec<P> {
        let packet = ClientboundLevelEventPacket {
            event_id: event as i32,
            x: 1,
            y: 2,
            z: 3,
            data,
            broadcast: true,
        };
        JavaLevelEventTranslator.translate(session, packet);
        session.take_sent()
    }

    #[tokio::test]
    async fn effects_have_the_type_place_and_data_of_java() {
        use LevelEventType as Java;

        let session = GeyserSession::for_test().await;
        let version = session.protocol_version();
        let bedrock = |event: LevelEvent| event.id();
        let particle = |particle: ParticleType| 0x4000 + particle.id(version).unwrap();
        for (event, data, id, position, bedrock_data) in [
            (Java::COMPOSTER_FILL, 1, bedrock(LevelEvent::ParticleCropGrowth), (1.5, 2.5, 3.5), 0),
            (Java::LAVA_FIZZ, 0, bedrock(LevelEvent::ParticleEvaporate), (1.0, 3.2, 3.0), 0),
            (Java::REDSTONE_TORCH_BURNOUT, 0, bedrock(LevelEvent::ParticleEvaporate), (1.0, 2.5, 3.0), 0),
            (Java::PARTICLES_SHOOT_SMOKE, 3, bedrock(LevelEvent::ParticleShoot), (1.5, 2.3, 4.2), 7),
            (Java::PARTICLES_SHOOT_WHITE_SMOKE, -4, bedrock(LevelEvent::ParticleShootWhiteSmoke), (0.8, 2.3, 3.5), 3),
            (Java::PARTICLES_SPELL_POTION_SPLASH, 0xABCD, bedrock(LevelEvent::ParticlePotionSplash), (1.5, 2.0, 3.5), 0xABCD),
            (Java::PARTICLES_AND_SOUND_PLANT_GROWTH, 15, bedrock(LevelEvent::ParticleCropGrowth), (1.5, 2.5, 3.5), 15),
            (Java::PARTICLES_EGG_CRACK, 0, particle(ParticleType::VillagerHappy), (1.5, 2.5, 3.5), 0),
            (Java::PARTICLES_DRAGON_BLOCK_BREAK, 0, particle(ParticleType::DragonDestroyBlock), (1.5, 2.5, 3.5), 0),
            (Java::PARTICLES_AND_SOUND_BRUSH_BLOCK_COMPLETE, 9, particle(ParticleType::BrushDust), (1.5, 2.5, 3.5), 0),
            (Java::PARTICLES_WAX_ON, 0, 2030, (1.5, 2.5, 3.5), 0),
            (Java::ANIMATION_VAULT_ACTIVATE, 0, 9811, (1.5, 2.5, 3.5), 0),
            (Java::PARTICLES_TRIAL_SPAWNER_DETECT_PLAYER, 2, 3611, (1.0, 1.75, 3.0), 2),
            (Java::PARTICLES_TRIAL_SPAWNER_DETECT_PLAYER_OMINOUS, 2, 3615, (1.0, 1.75, 3.0), 0),
            (Java::PARTICLES_TRIAL_SPAWNER_BECOME_OMINOUS, 1, 3616, (1.0, 2.0, 3.0), 0),
            (Java::PARTICLES_TRIAL_SPAWNER_SPAWN, 1, 3612, (1.5, 2.5, 3.5), 1),
        ] {
            let sent: Vec<LevelEventPacket> = send(&session, event, data);
            assert_eq!(sent.len(), 1, "{event:?}");
            let LevelEventPacket { event_type, position: at, data } = &sent[0];
            assert_eq!((*event_type, *data), (id, bedrock_data), "{event:?}");
            let distance = (at.x - position.0).abs() + (at.y - position.1).abs() + (at.z - position.2).abs();
            assert!(distance < 0.001, "{event:?} is at {at:?}");
        }
    }

    #[tokio::test]
    async fn blocks_that_others_break_are_seen_and_heard() {
        let session = GeyserSession::for_test().await;
        let block = 9;
        for event in [2001, 2014] {
            let event = LevelEventType::from_id(event).unwrap();
            let sent: Vec<LevelEventPacket> = send(&session, event, block);
            let [LevelEventPacket { event_type, data, .. }] = sent.as_slice() else { panic!("{sent:?}") };
            let expected = (LevelEvent::ParticleDestroyBlock.id(), session.bedrock_block_id(block) as i32);
            assert_eq!((*event_type, *data), expected);
        }
    }

    #[tokio::test]
    async fn effects_have_the_sound_of_java() {
        use LevelEventType as Java;

        let session = GeyserSession::for_test().await;
        for (event, data, sound) in [
            (Java::COMPOSTER_FILL, 0, Some(sound_events::COMPOSTER_FILL)),
            (Java::COMPOSTER_FILL, 1, Some(sound_events::COMPOSTER_FILL_LAYER)),
            (Java::LAVA_FIZZ, 0, Some(sound_events::EXTINGUISH_FIRE)),
            (Java::PARTICLES_INSTANT_POTION_SPLASH, 0, Some(sound_events::GLASS)),
            (Java::PARTICLES_DRAGON_FIREBALL_SPLASH, 0, None),
            (Java::PARTICLES_DRAGON_FIREBALL_SPLASH, 1, Some(sound_events::EXPLODE)),
            (Java::PARTICLES_SCULK_SHRIEK, 0, Some(sound_events::SCULK_SHRIEKER_SHRIEK)),
            // One of effects.json
            (Java::SOUND_BAT_LIFTOFF, 0, Some(sound_events::TAKEOFF)),
        ] {
            let sent: Vec<LevelSoundEventPacket> = send(&session, event, data);
            assert_eq!(sent.first().map(|sent| sent.sound), sound, "{event:?}");
        }
        let sent: Vec<PlaySoundPacket> = send(&session, Java::ANIMATION_TRIAL_SPAWNER_EJECT_ITEM, 0);
        assert_eq!(sent[0].sound, "trial_spawner.eject_item");
        assert!((0.8..=1.1).contains(&sent[0].pitch));
    }

    #[tokio::test]
    async fn sculk_spreads_on_the_faces_of_the_block() {
        let session = GeyserSession::for_test().await;
        // Up and north
        let data = 5 << 6 | 1 << 1 | 1 << 2;
        let sent: Vec<LevelEventGenericPacket> =
            send(&session, LevelEventType::PARTICLES_SCULK_CHARGE, data);
        assert_eq!(sent[0].event_type, LevelEvent::SculkCharge.id());
        assert_eq!(sent[0].tag["y"], Value::Int(2));
        assert_eq!(sent[0].tag["charge"], Value::Short(5));
        assert_eq!(sent[0].tag["facing"], Value::Short(1 << 1 | 1 << 4));

        let sent: Vec<LevelEventGenericPacket> =
            send(&session, LevelEventType::PARTICLES_SCULK_CHARGE, 3);
        assert_eq!(sent[0].event_type, LevelEvent::SculkChargePop.id());
        assert_eq!(sent[0].tag.len(), 3);
    }

    async fn session_with_records() -> GeyserSession {
        let session = GeyserSession::for_test().await;
        let song = |fields: &[(&str, &str)]| {
            let fields = fields.iter().map(|(key, value)| (key.to_string(), Value::String(value.to_string())));
            Some(Value::Compound(fields.collect()))
        };
        let songs = [
            ("cat", None),
            ("custom:song", song(&[("sound_event", "custom:song"), ("description", "A song")])),
            ("custom:silent", song(&[("description", "Nothing")])),
        ];
        session.java_registry_cache().set_for_test(&[(JavaRegistries::JUKEBOX_SONG.name, &songs)]);
        session
    }

    const PLAY: LevelEventType = LevelEventType::SOUND_PLAY_JUKEBOX_SONG;
    const STOP: LevelEventType = LevelEventType::SOUND_STOP_JUKEBOX_SONG;

    #[tokio::test]
    async fn records_play_until_they_are_taken_out() {
        let session = session_with_records().await;
        session.upstream().write().set_protocol_version(2169);
        for (id, name) in [(0, "record.cat"), (1, "custom:song")] {
            let sent: Vec<PlaySoundPacket> = send(&session, PLAY, id);
            assert_eq!(sent, [PlaySoundPacket::new(name, Vector3f::new(1.5, 2.5, 3.5), 4.0, 1.0)]);
            let sent: Vec<StopSoundPacket> = send(&session, STOP, 0);
            assert_eq!(sent[0].sound_name, name);
        }
        // Nothing plays anymore
        let sent: Vec<LevelSoundEventPacket> = send(&session, STOP, 0);
        assert_eq!((sent.len(), sent[0].sound), (1, sound_events::STOP_RECORD));
    }

    #[tokio::test]
    async fn records_have_an_id_since_26_50() {
        let session = session_with_records().await;
        for id in 0..2 {
            let sent: Vec<PlaySoundPacket> = send(&session, PLAY, 0);
            assert_eq!((sent[0].sound.as_str(), sent[0].server_sound_handle), ("record.cat", Some(id)));
            let started = session.take_sent::<RecordStartedPacket>();
            assert_eq!(started, [RecordStartedPacket { block_pos: Vector3i::new(1, 2, 3), server_sound_handle: id }]);
            let stopped: Vec<ClientboundUpdateSoundDataPacket> = send(&session, STOP, 0);
            assert_eq!(stopped[0].server_sound_handle, id);
        }
        // Nothing plays anymore
        assert!(send::<ClientboundUpdateSoundDataPacket>(&session, STOP, 0).is_empty());
    }

    /// Everything that a version gets, in the order in which it gets it
    #[tokio::test]
    async fn every_version_gets_the_packets_of_records_that_it_knows() {
        use bedrock_protocol_rs::codec::codec;
        use bedrock_protocol_rs::types::VarIntRead;
        use bytes::Buf;

        const PLAY_SOUND: u32 = 86;
        const STOP_SOUND: u32 = 87;
        const UPDATE_SOUND: u32 = 348;
        const RECORD_STARTED: u32 = 352;

        for (protocol, game_version, has_handles) in [
            (2168, "1.26.40", false),
            (2168, "1.26.44", false),
            (2169, "1.26.45", false),
            (2193, "1.26.50", true),
            (2225, "1.26.60", true),
            (2259, "1.26.70", true),
        ] {
            let session = session_with_records().await;
            session.upstream().write().set_protocol_version(protocol);
            session.upstream().write().update_codec(game_version);
            session.sent_packets.lock().clear();
            let version = session.upstream().read().codec_version();
            let sent = |event, x| {
                let packet = ClientboundLevelEventPacket { event_id: event as i32, x, y: 2, z: 3, data: 0, broadcast: true };
                JavaLevelEventTranslator.translate(&session, packet);
                let sent = std::mem::take(&mut *session.sent_packets.lock());
                let ids = sent.into_iter().map(|mut packet| {
                    let id = packet.read_unsigned_var_int().unwrap();
                    assert!(codec(version).unwrap().definition(id).is_some(), "{game_version} has no packet {id}");
                    let handle = match id {
                        PLAY_SOUND => {
                            let sound = PlaySoundPacket::deserialize(&mut packet, version).unwrap();
                            assert_eq!(sound.sound, "record.cat");
                            sound.server_sound_handle
                        }
                        STOP_SOUND => {
                            let sound = StopSoundPacket::deserialize(&mut packet, version).unwrap();
                            assert_eq!(sound.sound_name, "record.cat");
                            None
                        }
                        UPDATE_SOUND => {
                            let handle = packet.get_i64_le();
                            // Up to 26.52 every kind of change has its place, and all of them are to stop. Since
                            // then there is one change, whose number comes twice.
                            assert_eq!(packet.split_off(0), [0; 7][..if version < 2225 { 7 } else { 2 }], "{game_version}");
                            Some(handle)
                        }
                        RECORD_STARTED => {
                            let record = RecordStartedPacket::deserialize(&mut packet, version).unwrap();
                            assert_eq!(record.block_pos, Vector3i::new(x, 2, 3));
                            Some(record.server_sound_handle)
                        }
                        _ => panic!("{game_version} got packet {id}"),
                    };
                    assert!(packet.is_empty(), "{game_version} {id}");
                    (id, handle)
                });
                ids.collect::<Vec<_>>()
            };

            // Two jukeboxes at once, the first one is emptied first
            if has_handles {
                assert_eq!(sent(PLAY, 1), [(PLAY_SOUND, Some(0)), (RECORD_STARTED, Some(0))], "{game_version}");
                assert_eq!(sent(PLAY, 5), [(PLAY_SOUND, Some(1)), (RECORD_STARTED, Some(1))], "{game_version}");
                assert_eq!(sent(STOP, 1), [(UPDATE_SOUND, Some(0))], "{game_version}");
                assert_eq!(sent(STOP, 5), [(UPDATE_SOUND, Some(1))], "{game_version}");
            } else {
                for (event, id) in [(PLAY, PLAY_SOUND), (STOP, STOP_SOUND)] {
                    assert_eq!([sent(event, 1), sent(event, 5)], [[(id, None)], [(id, None)]], "{game_version}");
                }
            }
        }
    }

    #[tokio::test]
    async fn only_custom_records_show_their_name() {
        let session = session_with_records().await;
        let sent: Vec<TextPacket> = send(&session, PLAY, 1);
        assert_eq!((sent[0].text_type, sent[0].needs_translation), (TextType::JukeboxPopup, true));
        assert_eq!((sent[0].message.as_str(), &sent[0].parameters[0][..]), ("record.nowPlaying", "§rA song"));
        assert!(send::<TextPacket>(&session, PLAY, 0).is_empty());
        // Without a sound there is no song, and 77 isn't one at all
        for id in [2, 77] {
            session.sent_packets.lock().clear();
            assert!(send::<TextPacket>(&session, PLAY, id).is_empty());
            assert!(session.sent_packets.lock().is_empty());
        }
    }
}
