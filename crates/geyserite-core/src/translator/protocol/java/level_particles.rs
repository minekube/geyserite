//! Java level particles translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelParticlesTranslator.java
//!
//! This translator handles spawning particles in the world.

use crate::inventory::GeyserItemStack;
use crate::registry::ParticleEventType;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;
use rand::Rng;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::ClientboundLevelParticlesPacket;
pub use geyserite_protocol_java::data::{Particle, ParticleData, ParticleType};

/// Maximum particles to spawn per packet (to prevent lag)
const MAX_PARTICLES: i32 = 100;

/// Bedrock particle type constants
mod bedrock_particles {
    pub const CRACK_BLOCK: i32 = 2014;
    pub const EXPLOSION: i32 = 0x01;
    pub const LARGE_EXPLOSION: i32 = 0x02;
    pub const SMOKE: i32 = 0x04;
    pub const FLAME: i32 = 0x07;
    pub const HEART: i32 = 0x11;
    pub const CRIT: i32 = 0x0a;
    pub const PORTAL: i32 = 0x0e;
    pub const SPLASH: i32 = 0x19;
    pub const BUBBLE: i32 = 0x16;
    pub const NOTE: i32 = 0x24;
    pub const FALLING_DUST: i32 = 2014; // Same as crack block
}

/// Translator for Java level particles packets
pub struct JavaLevelParticlesTranslator;

impl PacketTranslator<ClientboundLevelParticlesPacket> for JavaLevelParticlesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelParticlesPacket) {
        use bedrock_protocol_rs::packet::{LevelEventPacket, SpawnParticleEffectPacket};
        use bedrock_protocol_rs::types::Vector3f;

        if let ParticleType::Trail = packet.particle.particle_type {
            let ParticleData::Trail {
                target_x,
                target_y,
                target_z,
                color,
                duration,
            } = packet.particle.data
            else {
                tracing::warn!("Trail particle did not contain trail data");
                return;
            };

            let dimension_id = session.bedrock_dimension() as u8;
            let amount = packet.amount.min(MAX_PARTICLES);
            if amount == 0 {
                let position = Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
                session.send_packet(&trail_particle_packet(
                    dimension_id,
                    position,
                    target_x,
                    target_y,
                    target_z,
                    color,
                    duration,
                ));
            } else {
                let mut rng = rand::thread_rng();
                for _ in 0..amount {
                    let x = packet.x + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_x as f64;
                    let y = packet.y + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_y as f64;
                    let z = packet.z + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_z as f64;
                    session.send_packet(&trail_particle_packet(
                        dimension_id,
                        Vector3f::new(x as f32, y as f32, z as f32),
                        target_x,
                        target_y,
                        target_z,
                        color,
                        duration,
                    ));
                }
            }
            return;
        }

        // Ported from: JavaLevelParticlesTranslator's TINTED_LEAVES/GLOW/WAX_ON/WAX_OFF/SCRAPE
        // cases (upstream commit 655be6610, "Tint glow, wax and scrape particles with their Java
        // colors"). These all spawn a colored SpawnParticleEffectPacket rather than a plain
        // LevelEventPacket, so (like Trail above) they're handled before the generic match.
        let tinted_particle = match packet.particle.particle_type {
            ParticleType::TintedLeaves => {
                let color = match packet.particle.data {
                    ParticleData::EntityEffect(color) => color,
                    _ => 0,
                };
                let red = ((color >> 16) & 0xFF) as f32 / 255.0;
                let green = ((color >> 8) & 0xFF) as f32 / 255.0;
                let blue = (color & 0xFF) as f32 / 255.0;
                Some(("minecraft:biome_tinted_leaves_particle", color_molang_json(red, green, blue)))
            }
            ParticleType::Glow => {
                // The Java client randomly picks a light or dark cyan for each particle.
                let json = if rand::thread_rng().gen_bool(0.5) {
                    color_molang_json(0.6, 1.0, 0.8)
                } else {
                    color_molang_json(0.08, 0.4, 0.4)
                };
                Some(("minecraft:glow_particle", json))
            }
            ParticleType::WaxOn => Some(("minecraft:wax_particle", color_molang_json(0.91, 0.55, 0.08))),
            ParticleType::WaxOff => Some(("minecraft:wax_particle", color_molang_json(1.0, 0.9, 1.0))),
            ParticleType::Scrape => {
                // The Java client randomly picks a dark or light teal for each particle.
                let json = if rand::thread_rng().gen_bool(0.5) {
                    color_molang_json(0.29, 0.58, 0.51)
                } else {
                    color_molang_json(0.43, 0.77, 0.62)
                };
                Some(("minecraft:wax_particle", json))
            }
            _ => None,
        };

        if let Some((identifier, molang_json)) = tinted_particle {
            let dimension_id = session.bedrock_dimension() as u8;
            let amount = packet.amount.min(MAX_PARTICLES);
            let build = |position: Vector3f| {
                let mut particle_packet = SpawnParticleEffectPacket::new(dimension_id, position, identifier);
                particle_packet.molang_variables_json = Some(molang_json.clone());
                particle_packet
            };

            if amount == 0 {
                let position = Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
                session.send_packet(&build(position));
            } else {
                let mut rng = rand::thread_rng();
                for _ in 0..amount {
                    let x = packet.x + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_x as f64;
                    let y = packet.y + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_y as f64;
                    let z = packet.z + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_z as f64;
                    session.send_packet(&build(Vector3f::new(x as f32, y as f32, z as f32)));
                }
            }
            return;
        }

        // Get block state from particle data if applicable
        let block_state = match &packet.particle.data {
            ParticleData::Block(state) => Some(*state),
            _ => None,
        };

        let (event_id, event_data) = match packet.particle.particle_type {
            ParticleType::Block | ParticleType::BlockMarker => {
                // Map Java block state to Bedrock block runtime ID
                let state = block_state.unwrap_or(0);
                let bedrock_id = session.bedrock_block_id(state) as i32;
                (bedrock_particles::CRACK_BLOCK, bedrock_id)
            }
            ParticleType::FallingDust | ParticleType::DustPillar | ParticleType::BlockCrumble => {
                // Map Java block state to Bedrock block runtime ID
                let state = block_state.unwrap_or(0);
                let bedrock_id = session.bedrock_block_id(state) as i32;
                (bedrock_particles::FALLING_DUST, bedrock_id)
            }
            ParticleType::Item => {
                let item = match &packet.particle.data {
                    ParticleData::Item(item) => GeyserItemStack::with_data_components(
                        item.item_id,
                        item.count,
                        item.data_components.clone(),
                    ),
                    _ => GeyserItemStack::EMPTY,
                };
                let item = ItemTranslator::translate_to_bedrock(session, &item);
                let event =
                    ParticleEventType::Particle(bedrock_protocol_rs::types::ParticleType::IconCrack);
                let Some(event) = event.id_for_protocol(session.protocol_version()) else { return };
                (event, item.runtime_id << 16 | i32::from(item.damage))
            }
            ParticleType::Dust => {
                // Get color from dust data
                let color = if let ParticleData::Dust { red, green, blue, scale: _ } = &packet.particle.data {
                    // Convert RGB floats to packed integer
                    let r = (red * 255.0) as i32;
                    let g = (green * 255.0) as i32;
                    let b = (blue * 255.0) as i32;
                    (r << 16) | (g << 8) | b
                } else {
                    0xFF0000 // Default red
                };
                (0x14, color)
            }
            ParticleType::DustColorTransition => {
                // Bedrock doesn't support color transitions, so we just use the starting color
                let color = if let ParticleData::DustColorTransition { red, green, blue, scale: _, .. } = &packet.particle.data {
                    let r = (red * 255.0) as i32;
                    let g = (green * 255.0) as i32;
                    let b = (blue * 255.0) as i32;
                    (r << 16) | (g << 8) | b
                } else {
                    0xFF0000
                };
                (0x14, color)
            }
            ParticleType::EntityEffect => {
                let color = if let ParticleData::EntityEffect(c) = packet.particle.data {
                    c
                } else {
                    0xFFFFFF
                };
                (0x14, color)
            }
            ParticleType::Explosion => (bedrock_particles::EXPLOSION, 0),
            ParticleType::ExplosionEmitter => (bedrock_particles::LARGE_EXPLOSION, 0),
            ParticleType::Smoke => (bedrock_particles::SMOKE, 0),
            ParticleType::LargeSmoke => (bedrock_particles::SMOKE, 0),
            ParticleType::Flame => (bedrock_particles::FLAME, 0),
            ParticleType::SoulFireFlame => (bedrock_particles::FLAME, 1),
            ParticleType::Heart => (bedrock_particles::HEART, 0),
            ParticleType::Crit => (bedrock_particles::CRIT, 0),
            ParticleType::EnchantedHit => (bedrock_particles::CRIT, 0),
            ParticleType::DamageIndicator => (bedrock_particles::CRIT, 0),
            ParticleType::Portal => (bedrock_particles::PORTAL, 0),
            ParticleType::Splash => (bedrock_particles::SPLASH, 0),
            ParticleType::Bubble => (bedrock_particles::BUBBLE, 0),
            ParticleType::Cloud => (0x0d, 0), // CLOUD
            ParticleType::Note => (bedrock_particles::NOTE, 0),
            ParticleType::Enchant => (0x21, 0),
            ParticleType::EndRod => (0x2f, 0),
            ParticleType::HappyVillager => (0x15, 0),
            ParticleType::AngryVillager => (0x14, 0),
            ParticleType::Witch => (0x12, 0),
            ParticleType::DrippingWater => (0x1b, 0),
            ParticleType::DrippingLava => (0x1c, 0),
            ParticleType::TotemOfUndying => (0x26, 0),
            ParticleType::Firework => {
                // Fireworks use SpawnParticleEffectPacket instead of LevelEvent
                let position = Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
                let particle_packet = SpawnParticleEffectPacket::attached_to_entity(
                    session.bedrock_dimension() as u8,
                    -1, // No associated entity
                    position,
                    "minecraft:fireworks_spark",
                );
                session.send_packet(&particle_packet);
                return;
            }
            ParticleType::Snowflake => (0x33, 0),
            // Additional particle types - map to reasonable Bedrock equivalents
            ParticleType::Gust | ParticleType::SmallGust => (bedrock_particles::SMOKE, 0),
            ParticleType::SonicBoom => (bedrock_particles::LARGE_EXPLOSION, 0),
            ParticleType::Flash => (0x02, 0),
            ParticleType::Soul => (bedrock_particles::FLAME, 1),
            // TintedLeaves is handled above (colored SpawnParticleEffectPacket) and never reaches
            // this match. CherryLeaves/PaleOakLeaves have no dedicated Java translator case
            // either (they fall through to the generic particle-registry mapping there too) -
            // this hardcoded fallback predates this fix and is out of its scope.
            ParticleType::CherryLeaves | ParticleType::PaleOakLeaves => (0x15, 0),
            ParticleType::SculkSoul | ParticleType::SculkCharge | ParticleType::SculkChargePop => (bedrock_particles::FLAME, 1),
            ParticleType::DragonBreath => (bedrock_particles::SMOKE, 0),
            // Default for unhandled particles
            _ => {
                let java_particle = java_particle_key(packet.particle.particle_type);
                let mapping = crate::registry::ParticleRegistries::particles().get(&java_particle);
                let Some(mapping) = mapping else {
                    tracing::debug!(particle = java_particle, "Unhandled particle type");
                    return;
                };

                if let Some(event_type) = mapping.event_type
                    .and_then(|event_type| event_type.id_for_protocol(session.protocol_version()))
                {
                    (event_type, 0)
                } else if let Some(identifier) = mapping.bedrock_identifier.as_deref() {
                    send_mapped_particle_effect(session, &packet, identifier);
                    return;
                } else {
                    tracing::debug!(particle = java_particle, "Particle mapping has no Bedrock target");
                    return;
                }
            }
        };

        let amount = packet.amount.min(MAX_PARTICLES);

        if amount == 0 {
            // Single particle at exact position
            let position = Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32);
            let level_event = LevelEventPacket::new(event_id, position, event_data);
            session.send_packet(&level_event);
        } else {
            // Multiple particles with random offset (using Gaussian distribution like Geyser)
            let mut rng = rand::thread_rng();
            for _ in 0..amount {
                // Use gaussian distribution for more natural particle spread
                let offset_x: f64 = rng.gen::<f64>() * 2.0 - 1.0;
                let offset_y: f64 = rng.gen::<f64>() * 2.0 - 1.0;
                let offset_z: f64 = rng.gen::<f64>() * 2.0 - 1.0;

                let x = packet.x + offset_x * packet.offset_x as f64;
                let y = packet.y + offset_y * packet.offset_y as f64;
                let z = packet.z + offset_z * packet.offset_z as f64;

                let position = Vector3f::new(x as f32, y as f32, z as f32);
                let level_event = LevelEventPacket::new(event_id, position, event_data);
                session.send_packet(&level_event);
            }
        }
    }
}

/// Converts the protocol enum debug name into the upper-snake Java registry
/// key used by `particles.json` (for example `ElderGuardian` ->
/// `ELDER_GUARDIAN`).
fn java_particle_key(particle_type: ParticleType) -> String {
    let name = format!("{particle_type:?}");
    let mut key = String::with_capacity(name.len() + 4);
    for (index, character) in name.char_indices() {
        if character.is_ascii_uppercase() && index != 0 {
            key.push('_');
        }
        key.push(character.to_ascii_uppercase());
    }
    key
}

/// Emits a custom Bedrock particle identifier for a mapping without an event
/// type. This is the `SpawnParticleEffectPacket` branch in Java's default
/// particle mapping path.
fn send_mapped_particle_effect(
    session: &GeyserSession,
    packet: &ClientboundLevelParticlesPacket,
    identifier: &str,
) {
    use bedrock_protocol_rs::packet::SpawnParticleEffectPacket;
    use bedrock_protocol_rs::types::Vector3f;

    let amount = packet.amount.min(MAX_PARTICLES);
    if amount == 0 {
        session.send_packet(&SpawnParticleEffectPacket::attached_to_entity(
            session.bedrock_dimension() as u8,
            -1,
            Vector3f::new(packet.x as f32, packet.y as f32, packet.z as f32),
            identifier,
        ));
        return;
    }

    let mut rng = rand::thread_rng();
    for _ in 0..amount {
        let x = packet.x + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_x as f64;
        let y = packet.y + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_y as f64;
        let z = packet.z + (rng.gen::<f64>() * 2.0 - 1.0) * packet.offset_z as f64;
        session.send_packet(&SpawnParticleEffectPacket::attached_to_entity(
            session.bedrock_dimension() as u8,
            -1,
            Vector3f::new(x as f32, y as f32, z as f32),
            identifier,
        ));
    }
}

impl JavaLevelParticlesTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaLevelParticlesTranslator {
    fn default() -> Self {
        Self::new()
    }
}

/// Builds the `variable.color` MoLang variables JSON shared by the tinted-leaves/glow/wax/scrape
/// particles.
///
/// Ported from: `JavaLevelParticlesTranslator.colorMolang(float, float, float)` (upstream commit
/// 655be6610). Uses [`java_float_literal`] to match Java's `Float.toString()` concatenation
/// (e.g. `0.6`, not Rust's default `0.6` vs `0.60000002384185791`-style formatting divergence).
fn color_molang_json(red: f32, green: f32, blue: f32) -> String {
    format!(
        "[{{ \"name\": \"variable.color\", \"value\": {{ \"type\": \"member_array\", \"value\": \
         [{{\"name\": \".r\", \"value\": {{ \"type\": \"float\", \"value\": {}}}}},\
         {{\"name\": \".g\", \"value\": {{\"type\": \"float\", \"value\": {}}}}},\
         {{\"name\": \".b\", \"value\": {{\"type\": \"float\", \"value\": {}}}}}]}}}}]",
        java_float_literal(red),
        java_float_literal(green),
        java_float_literal(blue)
    )
}

/// Creates the Bedrock creaking-heart trail effect used for Java's `TRAIL` particle.
///
/// Matches `JavaLevelParticlesTranslator` in Geyser commit `49f773ef`: the target is
/// encoded as a normalized direction, and the duration (in Java ticks) determines both
/// the maximum lifetime and the initial speed.
fn trail_particle_packet(
    dimension_id: u8,
    position: bedrock_protocol_rs::types::Vector3f,
    target_x: f64,
    target_y: f64,
    target_z: f64,
    color: i32,
    duration: i32,
) -> bedrock_protocol_rs::packet::SpawnParticleEffectPacket {
    use bedrock_protocol_rs::packet::SpawnParticleEffectPacket;
    use bedrock_protocol_rs::types::Vector3f;

    let target = Vector3f::new(target_x as f32, target_y as f32, target_z as f32);
    let direction = Vector3f::new(
        target.x - position.x,
        target.y - position.y,
        target.z - position.z,
    );
    let distance = (direction.x * direction.x
        + direction.y * direction.y
        + direction.z * direction.z)
        .sqrt();
    let normalized = if distance > 0.0 {
        Vector3f::new(
            direction.x / distance,
            direction.y / distance,
            direction.z / distance,
        )
    } else {
        Vector3f::new(0.0, 0.0, 0.0)
    };
    let red = ((color >> 16) & 0xff) as f32 / 255.0;
    let green = ((color >> 8) & 0xff) as f32 / 255.0;
    let blue = (color & 0xff) as f32 / 255.0;
    let lifetime = duration.max(1) as f32 / 20.0;
    let direction_x = java_float_literal(normalized.x);
    let direction_y = java_float_literal(normalized.y);
    let direction_z = java_float_literal(normalized.z);
    let color_red = java_float_literal(red);
    let color_green = java_float_literal(green);
    let color_blue = java_float_literal(blue);
    let max_lifetime = java_float_literal(lifetime);
    let initial_speed = java_float_literal(distance / lifetime);

    SpawnParticleEffectPacket {
        dimension_id,
        unique_entity_id: -1,
        position,
        identifier: "minecraft:creaking_heart_trail".to_string(),
        molang_variables_json: Some(format!(
            r#"[{{ "name": "variable.direction", "value": {{ "type": "member_array", "value": [{{"name": ".x", "value": {{ "type": "float", "value": {}}}}},{{"name": ".y", "value": {{ "type": "float", "value": {}}}}},{{"name": ".z", "value": {{ "type": "float", "value": {}}}}}]}}}},{{ "name": "variable.color", "value": {{ "type": "member_array", "value": [{{"name": ".r", "value": {{ "type": "float", "value": {}}}}},{{"name": ".g", "value": {{"type": "float", "value": {}}}}},{{"name": ".b", "value": {{"type": "float", "value": {}}}}}]}}}},{{ "name": "variable.max_lifetime", "value": {{ "type": "float", "value": {}}}}},{{ "name": "variable.particle_initial_speed", "value": {{ "type": "float", "value": {}}}}}]"#,
            direction_x,
            direction_y,
            direction_z,
            color_red,
            color_green,
            color_blue,
            max_lifetime,
            initial_speed,
        )),
    }
}

/// Formats the dynamic values in the same shape as Java's float string conversion.
///
/// `Debug` retains the `.0` Java includes for whole floating-point values, unlike Rust's
/// display formatting. Non-finite values have Java's names because they are inserted directly
/// into Geyser's MoLang JSON string as well.
fn java_float_literal(value: f32) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value == f32::INFINITY {
        "Infinity".to_string()
    } else if value == f32::NEG_INFINITY {
        "-Infinity".to_string()
    } else {
        format!("{value:?}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_particle_types() {
        // Test that ParticleType enum values are accessible
        assert_eq!(ParticleType::Block as i32, 1);
        assert_eq!(ParticleType::Flame as i32, 32);
        assert_eq!(ParticleType::Explosion as i32, 23);
    }

    #[test]
    fn test_particle_with_data() {
        let particle = Particle::with_data(
            ParticleType::Block,
            ParticleData::Block(42),
        );
        assert_eq!(particle.particle_type, ParticleType::Block);
        if let ParticleData::Block(state) = particle.data {
            assert_eq!(state, 42);
        } else {
            panic!("Expected Block data");
        }
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundLevelParticlesPacket {
            long_distance: false,
            always_show: false,
            x: 100.0,
            y: 64.0,
            z: 200.0,
            offset_x: 0.5,
            offset_y: 0.5,
            offset_z: 0.5,
            velocity_offset: 0.0,
            amount: 10,
            particle: Particle::new(ParticleType::Flame),
        };

        assert_eq!(packet.amount, 10);
        assert_eq!(packet.particle.particle_type, ParticleType::Flame);
    }

    #[test]
    fn java_particle_key_matches_particles_json_keys() {
        assert_eq!(java_particle_key(ParticleType::ElderGuardian), "ELDER_GUARDIAN");
        assert_eq!(java_particle_key(ParticleType::CampfireSignalSmoke), "CAMPFIRE_SIGNAL_SMOKE");
    }

    #[test]
    fn test_trail_particle_encodes_direction_color_and_lifetime() {
        use bedrock_protocol_rs::types::Vector3f;

        let packet = trail_particle_packet(
            2,
            Vector3f::new(1.0, 2.0, 3.0),
            4.0,
            6.0,
            3.0,
            0x8040ff,
            0,
        );

        assert_eq!(packet.dimension_id, 2);
        assert_eq!(packet.identifier, "minecraft:creaking_heart_trail");
        let variables: serde_json::Value =
            serde_json::from_str(packet.molang_variables_json.as_deref().unwrap()).unwrap();
        let variables = variables.as_array().unwrap();

        assert_eq!(variables[0]["name"], "variable.direction");
        assert_eq!(variables[0]["value"]["value"][0]["value"]["value"], 0.6);
        assert_eq!(variables[0]["value"]["value"][1]["value"]["value"], 0.8);
        assert_eq!(variables[0]["value"]["value"][2]["value"]["value"], 0.0);
        for (component, expected) in [
            (variables[1]["value"]["value"][0]["value"]["value"].as_f64().unwrap(), 128.0 / 255.0),
            (variables[1]["value"]["value"][1]["value"]["value"].as_f64().unwrap(), 64.0 / 255.0),
            (variables[1]["value"]["value"][2]["value"]["value"].as_f64().unwrap(), 1.0),
        ] {
            assert!((component - expected).abs() < 0.000_001);
        }
        // Java clamps a zero duration to one tick, which is 0.05 seconds.
        assert_eq!(variables[2]["value"]["value"], 0.05);
        assert_eq!(variables[3]["value"]["value"], 100.0);
    }

    #[test]
    fn test_trail_particle_zero_distance_has_zero_direction() {
        use bedrock_protocol_rs::types::Vector3f;

        let packet = trail_particle_packet(
            0,
            Vector3f::new(4.0, 5.0, 6.0),
            4.0,
            5.0,
            6.0,
            0,
            20,
        );
        let variables: serde_json::Value =
            serde_json::from_str(packet.molang_variables_json.as_deref().unwrap()).unwrap();
        let direction = &variables[0]["value"]["value"];
        assert_eq!(direction[0]["value"]["value"], 0.0);
        assert_eq!(direction[1]["value"]["value"], 0.0);
        assert_eq!(direction[2]["value"]["value"], 0.0);
        assert_eq!(variables[3]["value"]["value"], 0.0);
    }

    /// Regression test for upstream commit 655be6610 ("Tint glow, wax and scrape particles with
    /// their Java colors"): `color_molang_json` must produce the exact `variable.color`
    /// member-array shape `JavaLevelParticlesTranslator.colorMolang` builds.
    #[test]
    fn test_color_molang_json_shape_and_values() {
        let json = color_molang_json(0.91, 0.55, 0.08);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        let entries = parsed.as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["name"], "variable.color");
        let members = &entries[0]["value"]["value"];
        assert_eq!(entries[0]["value"]["type"], "member_array");
        assert_eq!(members[0]["name"], ".r");
        assert_eq!(members[0]["value"]["type"], "float");
        assert_eq!(members[0]["value"]["value"], 0.91);
        assert_eq!(members[1]["name"], ".g");
        assert_eq!(members[1]["value"]["value"], 0.55);
        assert_eq!(members[2]["name"], ".b");
        assert_eq!(members[2]["value"]["value"], 0.08);
    }

    /// Regression test for the wire-level half of the same fix: `TintedLeaves` (and `Flash`)
    /// share `ENTITY_EFFECT`'s packed-RGB `ColorParticleData` wire shape in MCProtocolLib, so the
    /// decoder must read the 4-byte color int for them too instead of silently dropping it.
    #[test]
    fn test_tinted_leaves_and_flash_decode_as_entity_effect_color() {
        use bytes::{Buf, BufMut, BytesMut};
        use geyserite_protocol_java::data::Particle;

        for particle_type in [ParticleType::TintedLeaves, ParticleType::Flash, ParticleType::EntityEffect] {
            let mut buf = BytesMut::new();
            geyserite_protocol_java::packet::write_varint(&mut buf, particle_type.id());
            buf.put_i32(0x00_80_40_20); // packed RGB: r=0x80 g=0x40 b=0x20
            let mut read_buf = buf.freeze();
            let particle = Particle::read(&mut read_buf).unwrap();
            assert!(
                matches!(particle.data, ParticleData::EntityEffect(0x00_80_40_20)),
                "{particle_type:?} should decode packed color, got {:?}",
                particle.data
            );
            assert!(!read_buf.has_remaining(), "{particle_type:?} should consume exactly the color int");
        }
    }
}
