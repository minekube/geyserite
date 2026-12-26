//! What Bedrock shows for the particles of Java
//!
//! Ported from: org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java

use std::collections::HashMap;
use std::sync::LazyLock;

use bedrock_protocol_rs::types::{LevelEvent, ParticleType as BedrockParticleType};
use geyserite_protocol_java::data::ParticleType;
use serde_json::Value;

use super::types::ParticleEventType;
use crate::level::particle::{ParticleColor, ParticleMapping};
use crate::util::entity_utils::pascal_to_snake_case;

static PARTICLES: LazyLock<HashMap<ParticleType, ParticleMapping>> = LazyLock::new(|| {
    let mappings: HashMap<String, Value> =
        serde_json::from_str(&crate::resources::text("mappings/particles.json")).expect("particles.json is valid");
    // The types are named after their identifier: ElderGuardian is elder_guardian
    let types: HashMap<String, ParticleType> = ParticleType::VALUES
        .iter()
        .map(|it| (format!("minecraft:{}", pascal_to_snake_case(&format!("{it:?}"))), *it))
        .collect();
    mappings
        .iter()
        .map(|(name, json)| {
            let java = types.get(name).unwrap_or_else(|| panic!("unknown particle {name}"));
            let mapping = parse(json).unwrap_or_else(|| panic!("bad mapping of {name}: {json}"));
            (*java, mapping)
        })
        .collect()
});

/// Like Java, we don't start if we don't understand the mappings
pub fn load_particles() {
    tracing::debug!("Loaded {} particle mappings", PARTICLES.len());
}

/// `None` if Bedrock has nothing like this particle
pub fn particle_mapping(particle: ParticleType) -> Option<&'static ParticleMapping> {
    PARTICLES.get(&particle)
}

/// Ported from: `ParticleTypesRegistryLoader.parseParticleMapping`
fn parse(json: &Value) -> Option<ParticleMapping> {
    if let Some(identifier) = json.get("bedrock_id") {
        let color = match json.get("color") {
            Some(color) => Some(ParticleColor::parse(color)?),
            None => None,
        };
        return Some(ParticleMapping::Effect { identifier: identifier.as_str()?.to_string(), color });
    }
    if let Some(particle) = json.get("particle_type") {
        let particle = BedrockParticleType::value_of(particle.as_str()?)?;
        return Some(ParticleMapping::Event(ParticleEventType::Particle(particle)));
    }
    if let Some(event) = json.get("level_event") {
        let event = LevelEvent::value_of(event.as_str()?)?;
        return Some(ParticleMapping::Event(ParticleEventType::LevelEvent(event)));
    }
    json.get("built_in").map(|_| ParticleMapping::BuiltIn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_json_is_understood() {
        assert_eq!(PARTICLES.len(), 125);
        // Bedrock has nothing like it
        assert_eq!(particle_mapping(ParticleType::BlockMarker), None);
        let old = |particle| particle_mapping(particle).unwrap().particle_type();
        assert_eq!(old(ParticleType::Sneeze), Some(BedrockParticleType::Sneeze));
        assert_eq!(old(ParticleType::SonicBoom), Some(BedrockParticleType::SonicExplosion));
        assert_eq!(old(ParticleType::Snowflake), None);
        let effect = |identifier: &str| ParticleMapping::Effect {
            identifier: identifier.to_string(),
            color: None,
        };
        assert_eq!(particle_mapping(ParticleType::Ash), Some(&effect("geyseropt:ash")));
        assert_eq!(particle_mapping(ParticleType::Dust), Some(&ParticleMapping::BuiltIn));
        let slime = ParticleEventType::Particle(BedrockParticleType::Slime);
        assert_eq!(particle_mapping(ParticleType::ItemSlime), Some(&ParticleMapping::Event(slime)));
        let guardian = ParticleEventType::LevelEvent(LevelEvent::ParticleSoundGuardianGhost);
        let expected = ParticleMapping::Event(guardian);
        assert_eq!(particle_mapping(ParticleType::ElderGuardian), Some(&expected));
    }

    #[test]
    fn mappings_we_do_not_understand_are_an_error() {
        use serde_json::json;
        assert_eq!(parse(&json!({"particle_type": "NEW"})), None);
        assert_eq!(parse(&json!({"bedrock_id": "minecraft:a", "color": "red"})), None);
        assert_eq!(parse(&json!({})), None);
    }
}
