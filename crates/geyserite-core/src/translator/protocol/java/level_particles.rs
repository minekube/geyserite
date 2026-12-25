//! Particles that the server shows
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java

use bedrock_protocol_rs::packet::{
    LevelEventGenericPacket, LevelEventPacket, SpawnParticleEffectPacket,
};
use bedrock_protocol_rs::types::{LevelEvent, ParticleType as BedrockParticle, Vector3f};
use nbtx::Value;

use crate::inventory::GeyserItemStack;
use crate::registry::{ParticleEventType, ParticleRegistries};
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;
use crate::util::nbt_map::Compound;

pub use geyserite_protocol_java::data::{Particle, ParticleData, ParticleType, PositionSource};
pub use geyserite_protocol_java::packets::ClientboundLevelParticlesPacket;

const MAX_PARTICLES: i32 = 100;

pub struct JavaLevelParticlesTranslator;

impl PacketTranslator<ClientboundLevelParticlesPacket> for JavaLevelParticlesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelParticlesPacket) {
        let Some(show) = particle_sender(session, &packet.particle) else {
            tracing::debug!("Unhandled particle: {:?}", packet.particle);
            return;
        };
        if packet.amount == 0 {
            // Then the offset does not count
            show(Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32));
        }
        for _ in 0..packet.amount.min(MAX_PARTICLES) {
            let near = |center: f64, offset: f32| (center + gaussian() * f64::from(offset)) as f32;
            show(Vector3f::new(
                near(packet.x, packet.offset_x),
                near(packet.y, packet.offset_y),
                near(packet.z, packet.offset_z),
            ));
        }
    }
}

/// A random number of the standard normal distribution, by the Box-Muller transform
fn gaussian() -> f64 {
    let radius = (-2.0 * (1.0 - rand::random::<f64>()).ln()).sqrt();
    radius * (std::f64::consts::TAU * rand::random::<f64>()).cos()
}

/// Shows a particle at the position it is called with
pub type ParticleSender<'a> = Box<dyn Fn(Vector3f) + 'a>;

/// `createParticle` of Java. There is none for particles that Bedrock can not show.
pub fn particle_sender<'a>(
    session: &'a GeyserSession,
    particle: &Particle,
) -> Option<ParticleSender<'a>> {
    let level_event = |event: ParticleEventType, data| -> Option<ParticleSender<'a>> {
        let id = event.id_for_protocol(session.protocol_version())?;
        Some(Box::new(move |position| {
            session.send_packet(&LevelEventPacket::new(id, position, data));
        }))
    };
    let bedrock_block = |java_block: i32| session.bedrock_block_id(java_block) as i32;

    match (particle.particle_type, &particle.data) {
        (ParticleType::Block, ParticleData::Block(block)) => level_event(
            ParticleEventType::LevelEvent(LevelEvent::ParticleCrackBlock),
            bedrock_block(*block),
        ),
        (ParticleType::FallingDust, ParticleData::Block(block)) => {
            level_event(ParticleEventType::Particle(BedrockParticle::FallingDust), bedrock_block(*block))
        }
        (ParticleType::Item, ParticleData::Item(item)) => {
            let item = GeyserItemStack::with_data_components(
                item.item_id,
                item.count,
                item.data_components.clone(),
            );
            let item = ItemTranslator::translate_to_bedrock(session, &item);
            level_event(
                ParticleEventType::Particle(BedrockParticle::IconCrack),
                item.runtime_id << 16 | i32::from(item.damage),
            )
        }
        (
            ParticleType::Dust | ParticleType::DustColorTransition,
            ParticleData::Dust { color, .. } | ParticleData::DustColorTransition { color, .. },
        ) => level_event(ParticleEventType::Particle(BedrockParticle::FallingDust), *color),
        (ParticleType::Vibration, ParticleData::Vibration { source, arrival_ticks }) => {
            let target = vibration_target(session, source)?;
            let time_to_live = *arrival_ticks as f32 / 20.0;
            Some(Box::new(move |position| {
                let tag = Compound::from([
                    ("origin".to_string(), position_tag(position)),
                    ("target".to_string(), position_tag(target)),
                    ("speed".to_string(), Value::Float(20.0)),
                    ("timeToLive".to_string(), Value::Float(time_to_live)),
                ]);
                session.send_packet(
                    &LevelEventGenericPacket::new(LevelEvent::ParticleVibrationSignal.id())
                        .with_tag(tag),
                );
            }))
        }
        (ParticleType::Firework, _) => Some(effect(session, "minecraft:sparkler_emitter", || {
            let white = [(".r", 1.0), (".g", 1.0), (".b", 1.0), (".a", 1.0)];
            Some(format!("[{}]", members("variable.color", &white)))
        })),
        (ParticleType::TintedLeaves, ParticleData::Color(color)) => {
            let color = rgb(*color);
            Some(effect(session, "minecraft:biome_tinted_leaves_particle", move || {
                Some(color_molang(color))
            }))
        }
        // The Java client chooses a light or a dark color for each of these
        (ParticleType::Glow, _) => Some(effect(session, "minecraft:glow_particle", || {
            Some(color_molang(if rand::random() { [0.6, 1.0, 0.8] } else { [0.08, 0.4, 0.4] }))
        })),
        (ParticleType::Scrape, _) => Some(effect(session, "minecraft:wax_particle", || {
            Some(color_molang(if rand::random() { [0.29, 0.58, 0.51] } else { [0.43, 0.77, 0.62] }))
        })),
        (ParticleType::WaxOn, _) => Some(effect(session, "minecraft:wax_particle", || {
            Some(color_molang([0.91, 0.55, 0.08]))
        })),
        (ParticleType::WaxOff, _) => Some(effect(session, "minecraft:wax_particle", || {
            Some(color_molang([1.0, 0.9, 1.0]))
        })),
        (
            ParticleType::Trail,
            ParticleData::Trail { target_x, target_y, target_z, color, duration },
        ) => {
            let target = Vector3f::new(*target_x as f32, *target_y as f32, *target_z as f32);
            let (color, lifetime) = (rgb(*color), (*duration).max(1) as f32 / 20.0);
            let dimension = session.bedrock_dimension() as u8;
            Some(Box::new(move |position| {
                session.send_packet(&SpawnParticleEffectPacket {
                    molang_variables_json: Some(trail_molang(position, target, color, lifetime)),
                    ..SpawnParticleEffectPacket::new(
                        dimension,
                        position,
                        "minecraft:creaking_heart_trail",
                    )
                });
            }))
        }
        (particle_type, _) => {
            let mapping = ParticleRegistries::particles().get(&java_name(particle_type))?;
            match mapping.event_type {
                Some(event) => level_event(event, 0),
                None => mapping.bedrock_identifier.map(|name| effect(session, name, || None)),
            }
        }
    }
}

/// A particle effect of Bedrock, with the variables that `molang` gives for each of them
fn effect<'a>(
    session: &'a GeyserSession,
    identifier: impl Into<String>,
    molang: impl Fn() -> Option<String> + 'a,
) -> ParticleSender<'a> {
    let dimension = session.bedrock_dimension() as u8;
    let identifier = identifier.into();
    Box::new(move |position| {
        session.send_packet(&SpawnParticleEffectPacket {
            molang_variables_json: molang(),
            ..SpawnParticleEffectPacket::new(dimension, position, identifier.as_str())
        });
    })
}

fn vibration_target(session: &GeyserSession, source: &PositionSource) -> Option<Vector3f> {
    match source {
        PositionSource::Block(block) => Some(Vector3f::new(
            block.x as f32 + 0.5,
            block.y as f32 + 0.5,
            block.z as f32 + 0.5,
        )),
        // Bedrock could follow an entity, but not with a height
        PositionSource::Entity { entity_id, y_offset } => {
            let position = session.get_entity_by_java_id(*entity_id)?.bedrock_position(session);
            Some(Vector3f::new(position.x, position.y + y_offset, position.z))
        }
    }
}

fn position_tag(position: Vector3f) -> Value {
    Value::Compound(Compound::from([
        ("type".to_string(), Value::String("vec3".to_string())),
        ("x".to_string(), Value::Float(position.x)),
        ("y".to_string(), Value::Float(position.y)),
        ("z".to_string(), Value::Float(position.z)),
    ]))
}

/// The name that the Java enum has, `ElderGuardian` is `ELDER_GUARDIAN`
fn java_name(particle_type: ParticleType) -> String {
    let mut name = String::new();
    for character in format!("{particle_type:?}").chars() {
        if character.is_ascii_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(character.to_ascii_uppercase());
    }
    name
}

fn rgb(color: i32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (color >> shift & 0xFF) as f32 / 255.0)
}

fn color_molang(color: [f32; 3]) -> String {
    format!("[{}]", color_variable(color))
}

fn color_variable([red, green, blue]: [f32; 3]) -> String {
    members("variable.color", &[(".r", red), (".g", green), (".b", blue)])
}

/// The particle flies in a direction, so that it reaches the target at the end of its life
fn trail_molang(position: Vector3f, target: Vector3f, color: [f32; 3], lifetime: f32) -> String {
    let [x, y, z] = [target.x - position.x, target.y - position.y, target.z - position.z];
    let distance = (x * x + y * y + z * z).sqrt();
    let [x, y, z] = [x, y, z].map(|part| if distance > 0.0 { part / distance } else { 0.0 });
    format!(
        "[{},{},{},{}]",
        members("variable.direction", &[(".x", x), (".y", y), (".z", z)]),
        color_variable(color),
        variable("variable.max_lifetime", &float(lifetime)),
        variable("variable.particle_initial_speed", &float(distance / lifetime)),
    )
}

fn members(name: &str, members: &[(&str, f32)]) -> String {
    let members: Vec<String> =
        members.iter().map(|(name, value)| variable(name, &float(*value))).collect();
    variable(name, &format!(r#"{{"type":"member_array","value":[{}]}}"#, members.join(",")))
}

fn variable(name: &str, value: &str) -> String {
    format!(r#"{{"name":"{name}","value":{value}}}"#)
}

fn float(value: f32) -> String {
    format!(r#"{{"type":"float","value":{value:?}}}"#)
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::VersionedPacket;
    use geyserite_protocol_java::packets::clientbound::ParticleRandomization;
    use geyserite_protocol_java::packets::BlockPos;

    use super::*;

    #[test]
    fn particle_ids_are_the_ones_of_java_26_4() {
        assert_eq!(ParticleType::Block as i32, 1);
        assert_eq!(ParticleType::Flame as i32, 40);
        assert_eq!(ParticleType::Explosion as i32, 30);
    }

    async fn session() -> GeyserSession {
        static PARTICLES: std::sync::Once = std::sync::Once::new();
        PARTICLES.call_once(ParticleRegistries::load);
        GeyserSession::for_test().await
    }

    fn show<P: VersionedPacket>(
        session: &GeyserSession,
        amount: i32,
        particle_type: ParticleType,
        data: ParticleData,
    ) -> Vec<P> {
        let packet = ClientboundLevelParticlesPacket {
            long_distance: false,
            always_show: false,
            x: 1.0,
            y: 2.0,
            z: 3.0,
            offset_x: 0.5,
            offset_y: 0.0,
            offset_z: 0.0,
            max_speed_x: 0.0,
            max_speed_y: 0.0,
            max_speed_z: 0.0,
            randomization: ParticleRandomization::Default,
            amount,
            particle: Particle::with_data(particle_type, data),
        };
        JavaLevelParticlesTranslator.translate(session, packet);
        session.take_sent()
    }

    #[tokio::test]
    async fn the_amount_decides_whether_particles_spread() {
        let session = session().await;
        let flame = |amount| {
            show::<LevelEventPacket>(&session, amount, ParticleType::Flame, ParticleData::None)
        };
        let exact = flame(0);
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].position, Vector3f::new(1.0, 2.0, 3.0));
        assert_eq!(
            exact[0].particle_type_for_version(session.protocol_version()),
            Some(BedrockParticle::Flame)
        );

        let spread = flame(1000);
        assert_eq!(spread.len(), 100);
        assert!(spread.iter().all(|event| event.position.y == 2.0 && event.position.z == 3.0));
        // Normally distributed around the center: some are farther away than the offset
        let far = spread.iter().filter(|event| (event.position.x - 1.0).abs() > 0.5).count();
        assert!((5..75).contains(&far), "{far}");
        assert!(flame(-1).is_empty());
    }

    #[tokio::test]
    async fn dust_has_its_color_and_items_their_id() {
        let session = session().await;
        let version = session.protocol_version();
        let dust = ParticleData::Dust { color: 0x12_34_56, scale: 1.0 };
        let dust: Vec<LevelEventPacket> = show(&session, 0, ParticleType::Dust, dust);
        assert_eq!(dust[0].particle_type_for_version(version), Some(BedrockParticle::FallingDust));
        assert_eq!(dust[0].data, 0x12_34_56);

        let mapping = session.item_mappings().get_mapping(5).unwrap();
        let mut item = bytes::Bytes::from(vec![ParticleType::Item as u8, 5, 1, 0, 0]);
        let particle = Particle::read(&mut item).unwrap();
        let item: Vec<LevelEventPacket> = show(&session, 0, ParticleType::Item, particle.data);
        assert_eq!(item[0].particle_type_for_version(version), Some(BedrockParticle::IconCrack));
        assert_eq!(item[0].data >> 16, mapping.bedrock_runtime_id);
    }

    #[tokio::test]
    async fn a_vibration_flies_to_its_target() {
        let session = session().await;
        let vibration = |source| ParticleData::Vibration { source, arrival_ticks: 10 };
        let block = vibration(PositionSource::Block(BlockPos::new(4, 5, 6)));
        let sent: Vec<LevelEventGenericPacket> = show(&session, 0, ParticleType::Vibration, block);
        assert_eq!(sent[0].event_type, LevelEvent::ParticleVibrationSignal.id());
        assert_eq!(sent[0].tag["origin"], position_tag(Vector3f::new(1.0, 2.0, 3.0)));
        assert_eq!(sent[0].tag["target"], position_tag(Vector3f::new(4.5, 5.5, 6.5)));
        assert_eq!(sent[0].tag["timeToLive"], Value::Float(0.5));

        let unknown = vibration(PositionSource::Entity { entity_id: 12345, y_offset: 1.0 });
        let sent: Vec<LevelEventGenericPacket> = show(&session, 0, ParticleType::Vibration, unknown);
        assert!(sent.is_empty());
    }

    #[tokio::test]
    async fn effects_have_the_variables_of_java() {
        let session = session().await;
        let effect = |particle_type, data| {
            let mut sent: Vec<SpawnParticleEffectPacket> = show(&session, 0, particle_type, data);
            let sent = sent.remove(0);
            let molang = sent.molang_variables_json.map(|json| {
                serde_json::from_str::<serde_json::Value>(&json).unwrap()
            });
            (sent.identifier, molang)
        };
        let float = |value: f64| serde_json::json!({"type": "float", "value": value});
        let color = |r, g, b| {
            serde_json::json!({"name": "variable.color", "value": {"type": "member_array", "value": [
                {"name": ".r", "value": float(r)},
                {"name": ".g", "value": float(g)},
                {"name": ".b", "value": float(b)},
            ]}})
        };
        assert_eq!(
            effect(ParticleType::WaxOn, ParticleData::None),
            ("minecraft:wax_particle".to_string(), Some(serde_json::json!([color(0.91, 0.55, 0.08)])))
        );
        assert_eq!(
            effect(ParticleType::TintedLeaves, ParticleData::Color(0xFF00_00FF_u32 as i32)),
            (
                "minecraft:biome_tinted_leaves_particle".to_string(),
                Some(serde_json::json!([color(0.0, 0.0, 1.0)]))
            )
        );
        assert_eq!(effect(ParticleType::Ash, ParticleData::None), ("geyseropt:ash".to_string(), None));
        let (firework, molang) = effect(ParticleType::Firework, ParticleData::None);
        assert_eq!(firework, "minecraft:sparkler_emitter");
        assert_eq!(molang.unwrap()[0]["value"]["value"][3]["name"], ".a");

        // 5 blocks in one tick, which is the shortest time
        let trail = ParticleData::Trail {
            target_x: 4.0,
            target_y: 6.0,
            target_z: 3.0,
            color: 0xFF,
            duration: 0,
        };
        assert_eq!(
            effect(ParticleType::Trail, trail),
            (
                "minecraft:creaking_heart_trail".to_string(),
                Some(serde_json::json!([
                    {"name": "variable.direction", "value": {"type": "member_array", "value": [
                        {"name": ".x", "value": float(0.6)},
                        {"name": ".y", "value": float(0.8)},
                        {"name": ".z", "value": float(0.0)},
                    ]}},
                    color(0.0, 0.0, 1.0),
                    {"name": "variable.max_lifetime", "value": float(0.05)},
                    {"name": "variable.particle_initial_speed", "value": float(100.0)},
                ]))
            )
        );
    }

    #[tokio::test]
    async fn every_mapped_particle_is_one_of_java() {
        let _session = session().await;
        let known = (0..)
            .map_while(ParticleType::from_id)
            .filter(|particle| ParticleRegistries::particles().contains(&java_name(*particle)))
            .count();
        assert_eq!(known, ParticleRegistries::particles().len());
    }
}
