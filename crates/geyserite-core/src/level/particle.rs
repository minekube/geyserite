//! What Bedrock shows for a particle of Java
//!
//! Ported from:
//! - org/geysermc/geyser/level/particle/ParticleMapping.java
//! - org/geysermc/geyser/level/particle/BuiltInParticleMapping.java
//! - org/geysermc/geyser/level/particle/ParticleColor.java
//! - org/geysermc/geyser/level/particle/ParticleHelper.java
//! - org/geysermc/geyser/level/particle/ParticleRandomization.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/particle

use bedrock_protocol_rs::packet::{LevelEventGenericPacket, LevelEventPacket, SpawnParticleEffectPacket};
use bedrock_protocol_rs::types::{LevelEvent, ParticleType as BedrockParticle, Vector3f};
use geyserite_protocol_java::data::{Particle, ParticleData, ParticleType, PositionSource};
use geyserite_protocol_java::packets::clientbound::ParticleRandomization as RandomizationType;
use geyserite_protocol_java::packets::ClientboundLevelParticlesPacket;
use nbtx::Value;
use rand::Rng;

use crate::inventory::GeyserItemStack;
use crate::registry::{particle_dust_color, particle_mapping, ParticleEventType};
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::util::nbt_map::Compound;

const COLOR: &str = "variable.color";

/// An entry of `particles.json`
#[derive(Debug, Clone, PartialEq)]
pub enum ParticleMapping {
    /// A particle effect, which may be one of our resource pack
    Effect {
        identifier: String,
        color: Option<ParticleColor>,
    },
    Event(ParticleEventType),
    /// Depends on the data of the particle, see [`particle_sender`]
    BuiltIn,
}

impl ParticleMapping {
    /// The particle for those who can only show one of the old numbered ones, such as area effect clouds
    pub fn particle_type(&self) -> Option<BedrockParticle> {
        match self {
            // Most effects have the name of a particle
            Self::Effect { identifier, .. } => {
                let (_, name) = identifier.split_once(':')?;
                BedrockParticle::value_of(&name.to_uppercase())
            }
            Self::Event(ParticleEventType::Particle(particle)) => Some(*particle),
            Self::Event(ParticleEventType::LevelEvent(_)) | Self::BuiltIn => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleColor {
    /// The Molang variable that the particle effect reads
    pub variable: String,
    /// One of these for each particle. If there are none, it's any color.
    pub values: Vec<i32>,
}

impl ParticleColor {
    /// Ported from: `ParticleColor.parseColorFromMappings`
    pub fn parse(json: &serde_json::Value) -> Option<Self> {
        let rgb = |value: &serde_json::Value| i32::try_from(value.as_i64()?).ok();
        if let Some(value) = rgb(json) {
            return Some(Self { variable: COLOR.to_string(), values: vec![value] });
        }
        let variable = json.get("variable").map_or(Some(COLOR), |variable| variable.as_str())?;
        let values = match json.get("type")?.as_str()? {
            "constant" => vec![rgb(json.get("value")?)?],
            "random" => match json.get("values") {
                Some(values) => values.as_array()?.iter().map(rgb).collect::<Option<_>>()?,
                None => Vec::new(),
            },
            _ => return None,
        };
        Some(Self { variable: variable.to_string(), values })
    }

    fn pick(&self, particle: &ParticleRandomization) -> i32 {
        if self.values.is_empty() {
            // The formula of the Java client for notes, which has nicer colors than random ones
            let part = |shift: f64| {
                let wave = ((particle.speed[0] + shift) * std::f64::consts::TAU).sin();
                ((wave * 0.65 + 0.35).max(0.0) * 255.0) as i32
            };
            return part(0.0) << 16 | part(0.33333334) << 8 | part(0.6666667);
        }
        self.values[rand::thread_rng().gen_range(0..self.values.len())]
    }
}

/// Where one of the particles appears and how fast it is
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleRandomization {
    pub position: Vector3f,
    pub speed: [f64; 3],
}

impl ParticleRandomization {
    pub fn of_static(position: Vector3f) -> Self {
        Self { position, speed: [0.0; 3] }
    }

    /// Ported from: `ParticleRandomization.ofPacket`, which does the same as the Java client
    pub fn of_packet(packet: &ClientboundLevelParticlesPacket) -> Self {
        let offsets = [packet.offset_x, packet.offset_y, packet.offset_z].map(f64::from);
        let speeds = [packet.max_speed_x, packet.max_speed_y, packet.max_speed_z].map(f64::from);
        let mut moved = [0.0; 3];
        let mut speed = [0.0; 3];
        for axis in 0..3 {
            let (offset, max_speed) = (offsets[axis], speeds[axis]);
            (moved[axis], speed[axis]) = match packet.randomization {
                // Then the offset is a direction
                _ if packet.amount == 0 => (0.0, max_speed * offset),
                RandomizationType::Default => (gaussian() * offset, gaussian() * max_speed),
                RandomizationType::Alternative => (rand::random::<f64>() * offset, max_speed),
                RandomizationType::AlternativeWithSpeed => {
                    (rand::random::<f64>() * offset, rand::random::<f64>() * max_speed)
                }
            };
        }
        let position =
            Vector3f::new((packet.x + moved[0]) as f32, (packet.y + moved[1]) as f32, (packet.z + moved[2]) as f32);
        Self { position, speed }
    }
}

/// A random number of the standard normal distribution, by the Box-Muller transform
fn gaussian() -> f64 {
    let radius = (-2.0 * (1.0 - rand::random::<f64>()).ln()).sqrt();
    radius * (std::f64::consts::TAU * rand::random::<f64>()).cos()
}

/// Shows one particle to the player
pub type ParticleSender<'a> = Box<dyn Fn(&ParticleRandomization) + 'a>;

/// `None` for particles that Bedrock can't show
///
/// Ported from: `ParticleMapping.mapParticle`
pub fn particle_sender<'a>(session: &'a GeyserSession, particle: &Particle) -> Option<ParticleSender<'a>> {
    match particle_mapping(particle.particle_type)? {
        ParticleMapping::Effect { identifier, color } => Some(effect(session, identifier, move |particle| {
            color.as_ref().map(|color| format!("[{}]", color_variable(&color.variable, rgb(color.pick(particle)))))
        })),
        ParticleMapping::Event(event) => level_event(session, *event, 0),
        ParticleMapping::BuiltIn => built_in(session, particle),
    }
}

/// Ported from: `BuiltInParticleMapping.getOrThrow`
fn built_in<'a>(session: &'a GeyserSession, particle: &Particle) -> Option<ParticleSender<'a>> {
    let bedrock_block = |java_block: i32| session.bedrock_block_id(java_block) as i32;
    match (particle.particle_type, &particle.data) {
        (ParticleType::Block, ParticleData::Block(block)) => {
            let event = ParticleEventType::LevelEvent(LevelEvent::ParticleCrackBlock);
            level_event(session, event, bedrock_block(*block))
        }
        (
            kind @ (ParticleType::Geyser
            | ParticleType::GeyserPlume
            | ParticleType::GeyserBase
            | ParticleType::GeyserPoof),
            ParticleData::Geyser { water_blocks } | ParticleData::GeyserBase { water_blocks, .. },
        ) => {
            // Bedrock always shows the full geyser where Java only shows the plume
            let identifier = match kind {
                ParticleType::GeyserBase => "minecraft:geyser_base",
                ParticleType::GeyserPoof => "minecraft:geyser_poof",
                _ => "minecraft:geyser_plume",
            };
            // The height is the one of the Java client
            let water = *water_blocks as f32;
            let molang = format!(
                "[{},{}]",
                variable("variable.plume_height", &float(5.0 * water.max(1.0))),
                variable("variable.active_time", &float(water * 5.0 / 20.0)),
            );
            Some(effect(session, identifier, move |_| Some(molang.clone())))
        }
        (ParticleType::FallingDust, ParticleData::Block(block)) => {
            // White for blocks of mods
            let color = particle_dust_color(*block).unwrap_or(0xFF_FF_FF);
            Some(colored_effect(session, "minecraft:falling_dust", color))
        }
        (ParticleType::Dust, ParticleData::Dust { color, scale }) => Some(dust(session, [*color; 2], *scale)),
        (ParticleType::DustColorTransition, ParticleData::DustColorTransition { color, new_color, scale }) => {
            Some(dust(session, [*color, *new_color], *scale))
        }
        (ParticleType::Item, ParticleData::Item(item)) => {
            let item = GeyserItemStack::with_data_components(item.item_id, item.count, item.data_components.clone());
            let item = ItemTranslator::translate_to_bedrock(session, &item);
            let event = ParticleEventType::Particle(BedrockParticle::IconCrack);
            level_event(session, event, item.runtime_id << 16 | i32::from(item.damage))
        }
        // The effect of Bedrock doesn't have a power. Instant ones have none of their own.
        (ParticleType::Effect | ParticleType::InstantEffect, ParticleData::Spell { color, .. }) => {
            Some(colored_effect(session, "minecraft:mobspell_emitter", *color))
        }
        (ParticleType::TintedLeaves, ParticleData::Color(color)) => {
            Some(colored_effect(session, "minecraft:biome_tinted_leaves_particle", *color))
        }
        (ParticleType::Vibration, ParticleData::Vibration { source, arrival_ticks }) => {
            let target = vibration_target(session, source);
            let time_to_live = *arrival_ticks as f32 / 20.0;
            Some(Box::new(move |particle| {
                let tag = Compound::from([
                    ("origin".to_string(), position_tag(particle.position)),
                    ("target".to_string(), position_tag(target.unwrap_or(particle.position))),
                    ("speed".to_string(), Value::Float(20.0)),
                    ("timeToLive".to_string(), Value::Float(time_to_live)),
                ]);
                session
                    .send_packet(&LevelEventGenericPacket::new(LevelEvent::ParticleVibrationSignal.id()).with_tag(tag));
            }))
        }
        (ParticleType::Trail, ParticleData::Trail { target_x, target_y, target_z, color, duration }) => {
            let target = Vector3f::new(*target_x as f32, *target_y as f32, *target_z as f32);
            let (color, lifetime) = (*color, (*duration).max(1) as f32 / 20.0);
            Some(effect(session, "minecraft:creaking_heart_trail", move |particle| {
                Some(trail_molang(particle.position, target, color, lifetime))
            }))
        }
        // Without a direction, Bedrock lets it fly the wrong way
        (ParticleType::Enchant, _) => Some(effect(session, "minecraft:enchanting_table_particle", |_| {
            Some(format!("[{}]", vector_variable("variable.direction", [0.0; 3])))
        })),
        _ => None,
    }
}

/// Dust that goes from one color to the other. Our resource pack changes the effect of Bedrock, so that it
/// has these variables.
///
/// Ported from: `BuiltInParticleMapping.translateDustParticle`
fn dust(session: &GeyserSession, colors: [i32; 2], scale: f32) -> ParticleSender<'_> {
    effect(session, "minecraft:sculk_sensor_redstone_particle", move |_| {
        Some(dust_molang(colors, scale, &mut rand::thread_rng()))
    })
}

/// Each particle is a bit darker than its color, as in the Java client
fn dust_molang([from, to]: [i32; 2], scale: f32, random: &mut impl Rng) -> String {
    let brightness = random.gen::<f32>() * 0.4 + 0.6;
    let mut darker = |color| rgb(color).map(|part| (random.gen::<f32>() * 0.2 + 0.8) * part * brightness);
    format!(
        "[{},{},{}]",
        color_variable("variable.geyseropt_from_color", darker(from)),
        color_variable("variable.geyseropt_to_color", darker(to)),
        variable("variable.geyseropt_scale", &float(scale)),
    )
}

fn level_event(session: &GeyserSession, event: ParticleEventType, data: i32) -> Option<ParticleSender<'_>> {
    let id = event.id_for_protocol(session.protocol_version())?;
    Some(Box::new(move |particle| {
        session.send_packet(&LevelEventPacket::new(id, particle.position, data));
    }))
}

fn colored_effect<'a>(session: &'a GeyserSession, identifier: &'static str, color: i32) -> ParticleSender<'a> {
    effect(session, identifier, move |_| Some(format!("[{}]", color_variable(COLOR, rgb(color)))))
}

/// A particle effect of Bedrock, with the variables that `molang` gives for each of them
fn effect<'a>(
    session: &'a GeyserSession,
    identifier: &'static str,
    molang: impl Fn(&ParticleRandomization) -> Option<String> + 'a,
) -> ParticleSender<'a> {
    let dimension = session.bedrock_dimension() as u8;
    Box::new(move |particle| {
        session.send_packet(&SpawnParticleEffectPacket {
            molang_variables_json: molang(particle),
            ..SpawnParticleEffectPacket::new(dimension, particle.position, identifier)
        });
    })
}

fn vibration_target(session: &GeyserSession, source: &PositionSource) -> Option<Vector3f> {
    match source {
        PositionSource::Block(block) => {
            Some(Vector3f::new(block.x as f32 + 0.5, block.y as f32 + 0.5, block.z as f32 + 0.5))
        }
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

fn rgb(color: i32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (color >> shift & 0xFF) as f32 / 255.0)
}

fn color_variable(name: &str, [red, green, blue]: [f32; 3]) -> String {
    members(name, &[(".r", red), (".g", green), (".b", blue), (".a", 1.0)])
}

fn vector_variable(name: &str, [x, y, z]: [f32; 3]) -> String {
    members(name, &[(".x", x), (".y", y), (".z", z)])
}

/// The particle flies in a direction, so that it reaches the target at the end of its life
fn trail_molang(position: Vector3f, target: Vector3f, color: i32, lifetime: f32) -> String {
    let [x, y, z] = [target.x - position.x, target.y - position.y, target.z - position.z];
    let distance = (x * x + y * y + z * z).sqrt();
    let direction = [x, y, z].map(|part| if distance > 0.0 { part / distance } else { 0.0 });
    format!(
        "[{},{},{},{}]",
        vector_variable("variable.direction", direction),
        color_variable(COLOR, rgb(color)),
        variable("variable.max_lifetime", &float(lifetime)),
        variable("variable.particle_initial_speed", &float(distance / lifetime)),
    )
}

fn members(name: &str, members: &[(&str, f32)]) -> String {
    let members: Vec<String> = members.iter().map(|(name, value)| variable(name, &float(*value))).collect();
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
    use geyserite_protocol_java::packets::BlockPos;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use serde_json::json;

    use super::*;

    async fn show<P: VersionedPacket>(particle_type: ParticleType, data: ParticleData) -> Vec<P> {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let particle = Particle::with_data(particle_type, data);
        let show = particle_sender(&session, &particle).unwrap();
        show(&ParticleRandomization::of_static(Vector3f::new(1.0, 2.0, 3.0)));
        session.take_sent()
    }

    async fn event(particle_type: ParticleType, data: ParticleData) -> (Option<BedrockParticle>, i32) {
        let sent: Vec<LevelEventPacket> = show(particle_type, data).await;
        let version = crate::registry::DEFAULT_BEDROCK_PROTOCOL;
        (sent[0].particle_type_for_version(version), sent[0].data)
    }

    async fn effect(particle_type: ParticleType, data: ParticleData) -> (String, serde_json::Value) {
        let sent: Vec<SpawnParticleEffectPacket> = show(particle_type, data).await;
        let molang = sent[0].molang_variables_json.as_deref();
        let molang = molang.map_or(json!(null), |json| serde_json::from_str(json).unwrap());
        (sent[0].identifier.clone(), molang)
    }

    fn color(r: f64, g: f64, b: f64) -> serde_json::Value {
        members([(".r", r), (".g", g), (".b", b), (".a", 1.0)].to_vec())
    }

    fn members(members: Vec<(&str, f64)>) -> serde_json::Value {
        let members: Vec<_> =
            members.iter().map(|(name, value)| json!({"name": name, "value": float(*value)})).collect();
        json!({"type": "member_array", "value": members})
    }

    fn float(value: f64) -> serde_json::Value {
        json!({"type": "float", "value": value})
    }

    #[tokio::test]
    async fn items_have_their_id() {
        let mut item = vec![ParticleType::Item as u8, 5, 1, 0, 0].into();
        let item = Particle::read(&mut item).unwrap();
        let (particle, data) = event(ParticleType::Item, item.data).await;
        let mappings = crate::registry::ItemRegistries::get_default_mappings().unwrap();
        assert_eq!(particle, Some(BedrockParticle::IconCrack));
        assert_eq!(data >> 16, mappings.get_mapping(5).unwrap().bedrock_runtime_id);
    }

    #[tokio::test]
    async fn a_vibration_flies_to_its_target() {
        let vibration = |source| ParticleData::Vibration { source, arrival_ticks: 10 };
        let block = vibration(PositionSource::Block(BlockPos::new(4, 5, 6)));
        let sent: Vec<LevelEventGenericPacket> = show(ParticleType::Vibration, block).await;
        assert_eq!(sent[0].event_type, LevelEvent::ParticleVibrationSignal.id());
        assert_eq!(sent[0].tag["origin"], position_tag(Vector3f::new(1.0, 2.0, 3.0)));
        assert_eq!(sent[0].tag["target"], position_tag(Vector3f::new(4.5, 5.5, 6.5)));
        assert_eq!(sent[0].tag["timeToLive"], Value::Float(0.5));

        // It stays where it is if there is no such entity
        let unknown = vibration(PositionSource::Entity { entity_id: 12345, y_offset: 1.0 });
        let sent: Vec<LevelEventGenericPacket> = show(ParticleType::Vibration, unknown).await;
        assert_eq!(sent[0].tag["target"], sent[0].tag["origin"]);
    }

    #[tokio::test]
    async fn effects_have_their_variables() {
        let ash = effect(ParticleType::Ash, ParticleData::None).await;
        assert_eq!(ash, ("geyseropt:ash".to_string(), json!(null)));
        let firework = effect(ParticleType::Firework, ParticleData::None).await;
        let white = json!([{"name": "variable.color", "value": color(1.0, 1.0, 1.0)}]);
        assert_eq!(firework, ("minecraft:sparkler_emitter".to_string(), white));
        let (note, molang) = effect(ParticleType::Note, ParticleData::None).await;
        assert_eq!(note, "minecraft:note_particle");
        assert_eq!(molang[0]["name"], "variable.note_color");

        let blue = json!([{"name": "variable.color", "value": color(0.0, 0.0, 1.0)}]);
        let leaves = ParticleData::Color(0xFF00_00FF_u32 as i32);
        let leaves = effect(ParticleType::TintedLeaves, leaves).await;
        assert_eq!(leaves, ("minecraft:biome_tinted_leaves_particle".to_string(), blue.clone()));
        let spell = ParticleData::Spell { color: 0xFF, power: 1.0 };
        let spell = effect(ParticleType::InstantEffect, spell).await;
        assert_eq!(spell, ("minecraft:mobspell_emitter".to_string(), blue));

        let geyser = ParticleData::GeyserBase { water_blocks: 2, burst_impulse_base: 1.0 };
        let geyser = effect(ParticleType::GeyserPoof, geyser).await;
        let molang = json!([
            {"name": "variable.plume_height", "value": float(10.0)},
            {"name": "variable.active_time", "value": float(0.5)},
        ]);
        assert_eq!(geyser, ("minecraft:geyser_poof".to_string(), molang));
    }

    #[tokio::test]
    async fn dust_falls_in_the_color_of_its_block() {
        let dust = |state| effect(ParticleType::FallingDust, ParticleData::Block(state));
        let expected =
            |color| ("minecraft:falling_dust".to_string(), json!([{"name": "variable.color", "value": color}]));
        // Red sand is -5679071 in the mappings, which is a9 58 21
        let red_sand = crate::level::block::BlockState::by_identifier("minecraft:red_sand").unwrap().java_id();
        let part = |value: u8| f64::from(f32::from(value) / 255.0);
        let (_, molang) = dust(red_sand).await;
        let shown: Vec<f64> =
            (0..3).map(|at| molang[0]["value"]["value"][at]["value"]["value"].as_f64().unwrap()).collect();
        assert!(
            shown.iter().zip([0xa9, 0x58, 0x21]).all(|(shown, value)| (shown - part(value)).abs() < 1e-6),
            "{shown:?}"
        );
        // Blocks of mods, and what no server should send
        assert_eq!(dust(1_000_000).await, expected(color(1.0, 1.0, 1.0)));
        assert_eq!(dust(-1).await, expected(color(1.0, 1.0, 1.0)));
    }

    #[tokio::test]
    async fn dust_goes_from_its_first_color_to_the_second() {
        let colors = |molang: &serde_json::Value| -> [[f64; 3]; 2] {
            assert_eq!(molang[0]["name"], "variable.geyseropt_from_color");
            assert_eq!(molang[1]["name"], "variable.geyseropt_to_color");
            [0, 1]
                .map(|at| [0, 1, 2].map(|part| molang[at]["value"]["value"][part]["value"]["value"].as_f64().unwrap()))
        };
        let transition = ParticleData::DustColorTransition { color: 0xFF_00_00, new_color: 0x00_00_FF, scale: 2.5 };
        let (identifier, molang) = effect(ParticleType::DustColorTransition, transition).await;
        assert_eq!(identifier, "minecraft:sculk_sensor_redstone_particle");
        assert_eq!(molang[2], json!({"name": "variable.geyseropt_scale", "value": float(2.5)}));
        let [from, to] = colors(&molang);
        assert_eq!([from[1], from[2], to[0], to[1]], [0.0; 4]);
        // Between 0.6 * 0.8 and 1
        assert!([from[0], to[2]].iter().all(|part| (0.479..1.0).contains(part)), "{molang}");

        let (_, molang) = effect(ParticleType::Dust, ParticleData::Dust { color: 0xFF_00, scale: 1.0 }).await;
        assert!(colors(&molang).iter().all(|[red, green, blue]| *red == 0.0 && *green > 0.47 && *blue == 0.0));
        assert_eq!(molang[2]["value"], float(1.0));
    }

    /// In the order of Java: one number for the brightness of the particle, then one for each part of the
    /// first color and of the second
    #[test]
    fn dust_is_as_dark_as_in_java() {
        const PARTS: [[f32; 3]; 2] = [[255.0, 102.0, 51.0], [51.0, 153.0, 204.0]];
        for seed in 0..20 {
            let mut random = StdRng::seed_from_u64(seed);
            let brightness = random.gen::<f32>() * 0.4 + 0.6;
            let colors = PARTS.map(|color| {
                color.map(|part| super::float((random.gen::<f32>() * 0.2 + 0.8) * (part / 255.0) * brightness))
            });
            let color = |name: &str, [red, green, blue]: &[String; 3]| {
                let parts = [
                    variable(".r", red),
                    variable(".g", green),
                    variable(".b", blue),
                    variable(".a", &super::float(1.0)),
                ];
                variable(name, &format!(r#"{{"type":"member_array","value":[{}]}}"#, parts.join(",")))
            };
            let expected = format!(
                "[{},{},{}]",
                color("variable.geyseropt_from_color", &colors[0]),
                color("variable.geyseropt_to_color", &colors[1]),
                r#"{"name":"variable.geyseropt_scale","value":{"type":"float","value":1.5}}"#,
            );
            let dust = dust_molang([0xFF_66_33, 0x33_99_CC], 1.5, &mut StdRng::seed_from_u64(seed));
            assert_eq!(dust, expected, "{seed}");
        }
    }

    #[tokio::test]
    async fn enchanting_has_no_direction_of_its_own() {
        let direction = members(vec![(".x", 0.0), (".y", 0.0), (".z", 0.0)]);
        let expected = json!([{"name": "variable.direction", "value": direction}]);
        let enchant = effect(ParticleType::Enchant, ParticleData::None).await;
        assert_eq!(enchant, ("minecraft:enchanting_table_particle".to_string(), expected));
    }

    #[tokio::test]
    async fn a_trail_reaches_its_target() {
        // 5 blocks in one tick, which is the shortest time
        let (x, y, z) = (4.0, 6.0, 3.0);
        let trail = ParticleData::Trail { target_x: x, target_y: y, target_z: z, color: 0xFF, duration: 0 };
        let (identifier, molang) = effect(ParticleType::Trail, trail).await;
        assert_eq!(identifier, "minecraft:creaking_heart_trail");
        let direction = members(vec![(".x", 0.6), (".y", 0.8), (".z", 0.0)]);
        let expected = json!([
            {"name": "variable.direction", "value": direction},
            {"name": "variable.color", "value": color(0.0, 0.0, 1.0)},
            {"name": "variable.max_lifetime", "value": float(0.05)},
            {"name": "variable.particle_initial_speed", "value": float(100.0)},
        ]);
        assert_eq!(molang, expected);
    }

    #[test]
    fn colors_of_the_mappings() {
        let color = |json| ParticleColor::parse(&json);
        let expected = |variable: &str, values: &[i32]| {
            Some(ParticleColor { variable: variable.to_string(), values: values.to_vec() })
        };
        assert_eq!(color(json!(7)), expected(COLOR, &[7]));
        assert_eq!(color(json!({"type": "random", "values": [1, 2]})), expected(COLOR, &[1, 2]));
        let constant = json!({"type": "constant", "variable": "a", "value": 3});
        assert_eq!(color(constant), expected("a", &[3]));
        assert_eq!(color(json!({"type": "new"})), None);

        let any = color(json!({"type": "random"})).unwrap();
        let note = |speed| any.pick(&ParticleRandomization { position: Vector3f::default(), speed: [speed, 0.0, 0.0] });
        // The red part is 0.65 * sin + 0.35, green and blue are a third of the circle further
        assert_eq!(note(0.25), 0xFF_06_06);
        assert_eq!(note(0.0) >> 16, 89);
    }
}
