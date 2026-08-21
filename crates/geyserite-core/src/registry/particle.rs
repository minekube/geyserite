//! Particle registries - manages particle mappings between Java and Bedrock
//!
//! Ported from:
//! - org/geysermc/geyser/registry/Registries.java (particle-related)
//! - org/geysermc/geyser/registry/loader/ParticleTypesRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java to Bedrock particle mappings
//! - Level event type translations for particles

use std::collections::HashMap;
use once_cell::sync::Lazy;
use serde::Deserialize;

use super::MappedRegistry;
use super::types::{ParticleEventType, ParticleMapping};
use bedrock_protocol_rs::types::{LevelEvent, ParticleType as BedrockParticleType};

/// JSON structure for particle mapping entries
#[derive(Debug, Deserialize)]
struct ParticleMappingJson {
    /// Bedrock particle/level event type
    #[serde(rename = "eventType")]
    event_type: Option<String>,
    /// Bedrock particle identifier
    #[serde(rename = "bedrockId")]
    bedrock_id: Option<String>,
}

/// Particle registries holder
///
/// Based on PARTICLES registry in Java's Registries class
pub struct ParticleRegistries;

impl ParticleRegistries {
    /// Java particle type to particle mapping
    ///
    /// Maps Java particle types (e.g., "ANGRY_VILLAGER") to their Bedrock equivalents
    pub fn particles() -> &'static MappedRegistry<String, ParticleMapping> {
        static REGISTRY: Lazy<MappedRegistry<String, ParticleMapping>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all particle registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        let json = include_str!("../../../../resources/mappings/particles.json");

        match serde_json::from_str::<HashMap<String, ParticleMappingJson>>(json) {
            Ok(mappings) => {
                let registry = Self::particles();
                let mut count = 0;
                let mut skipped = 0;

                for (java_particle, mapping_json) in mappings {
                    // Skip particles that have no Bedrock equivalent
                    if mapping_json.event_type.is_none() && mapping_json.bedrock_id.is_none() {
                        tracing::debug!("Skipping particle {} - no Bedrock equivalent", java_particle);
                        skipped += 1;
                        continue;
                    }

                    let event_type = match mapping_json.event_type {
                        Some(event_type) => match bedrock_event_type(&event_type) {
                            Some(event_type) => Some(event_type),
                            None => {
                                tracing::error!(
                                    particle = java_particle,
                                    event_type,
                                    "particles.json names an unknown Bedrock event type"
                                );
                                continue;
                            }
                        },
                        None => None,
                    };
                    let particle_mapping = ParticleMapping::new(event_type, mapping_json.bedrock_id);

                    registry.register(java_particle, particle_mapping);
                    count += 1;
                }

                tracing::info!("Loaded {} particle mappings ({} skipped)", count, skipped);
            }
            Err(e) => {
                tracing::error!("Failed to load particle mappings: {}", e);
            }
        }
    }
}

/// Resolves the same `eventType` domain as Java's
/// `ParticleTypesRegistryLoader`: Bedrock `ParticleType` first, then
/// `LevelEvent`. The resource file is part of the protocol contract, so an
/// unknown value is rejected at registry load rather than carried as an
/// unvalidated string.
fn bedrock_event_type(name: &str) -> Option<ParticleEventType> {
    use BedrockParticleType as Particle;
    use LevelEvent as Event;

    let particle = match name {
        "BLUE_FLAME" => Particle::BlueFlame,
        "BUBBLE" => Particle::Bubble,
        "BUBBLE_COLUMN_DOWN" => Particle::BubbleColumnDown,
        "BUBBLE_COLUMN_UP" => Particle::BubbleColumnUp,
        "CAMPFIRE_SMOKE" => Particle::CampfireSmoke,
        "CHERRY_LEAVES" => Particle::CherryLeaves,
        "CREAKING_CRUMBLE" => Particle::CreakingCrumble,
        "CRIT" => Particle::Crit,
        "DRAGON_BREATH" => Particle::DragonBreath,
        "DRIP_HONEY" => Particle::DripHoney,
        "DRIP_LAVA" => Particle::DripLava,
        "DRIP_WATER" => Particle::DripWater,
        "DUST_PLUME" => Particle::DustPlume,
        "ELECTRIC_SPARK" => Particle::ElectricSpark,
        "ENCHANTING_TABLE" => Particle::EnchantingTable,
        "END_ROD" => Particle::EndRod,
        "EVAPORATION" => Particle::Evaporation,
        "EXPLODE" => Particle::Explode,
        "FALLING_DUST" => Particle::FallingDust,
        "FLAME" => Particle::Flame,
        "GREEN_FLAME" => Particle::GreenFlame,
        "HEART" => Particle::Heart,
        "HUGE_EXPLOSION" => Particle::HugeExplosion,
        "ICON_CRACK" => Particle::IconCrack,
        "INK" => Particle::Ink,
        "LARGE_SMOKE" => Particle::LargeSmoke,
        "LAVA" => Particle::Lava,
        "MOB_SPELL" => Particle::MobSpell,
        "MOB_SPELL_INSTANTANEOUS" => Particle::MobSpellInstantaneous,
        "NOTE" => Particle::Note,
        "OBSIDIAN_TEAR" => Particle::ObsidianTear,
        "PALE_OAK_LEAVES" => Particle::PaleOakLeaves,
        "PAUSE_MOB_GROWTH" => Particle::PauseMobGrowth,
        "PORTAL" => Particle::Portal,
        "RAIN_SPLASH" => Particle::RainSplash,
        "RED_DUST" => Particle::RedDust,
        "RESET_MOB_GROWTH" => Particle::ResetMobGrowth,
        "SCULK_SOUL" => Particle::SculkSoul,
        "SHRIEK" => Particle::Shriek,
        "SLIME" => Particle::Slime,
        "SMOKE" => Particle::Smoke,
        "SNEEZE" => Particle::Sneeze,
        "SNOWBALL_POOF" => Particle::SnowballPoof,
        "SNOWFLAKE" => Particle::Snowflake,
        "SOUL" => Particle::Soul,
        "SPIT" => Particle::Spit,
        "SPORE_BLOSSOM_SHOWER" => Particle::SporeBlossomShower,
        "STALACTITE_DRIP_LAVA" => Particle::StalactiteDripLava,
        "STALACTITE_DRIP_WATER" => Particle::StalactiteDripWater,
        "SULFUR_CUBE" => Particle::SulfurCube,
        "TERRAIN" => Particle::Terrain,
        "TOTEM" => Particle::Totem,
        "VAULT_CONNECTION" => Particle::VaultConnection,
        "VIBRATION_SIGNAL" => Particle::VibrationSignal,
        "VILLAGER_ANGRY" => Particle::VillagerAngry,
        "VILLAGER_HAPPY" => Particle::VillagerHappy,
        "WATER_SPLASH" => Particle::WaterSplash,
        "WATER_WAKE" => Particle::WaterWake,
        "WAX" => Particle::Wax,
        "WHITE_SMOKE" => Particle::WhiteSmoke,
        "WITCH_SPELL" => Particle::WitchSpell,
        _ => return match name {
            "ANIMATION_SPAWN_COBWEB" => Some(ParticleEventType::LevelEvent(Event::AnimationSpawnCobweb)),
            "PARTICLE_BREEZE_WIND_EXPLOSION" => Some(ParticleEventType::LevelEvent(Event::ParticleBreezeWindExplosion)),
            "PARTICLE_SCRAPE" => Some(ParticleEventType::LevelEvent(Event::ParticleScrape)),
            "PARTICLE_SMASH_ATTACK_GROUND_DUST" => Some(ParticleEventType::LevelEvent(Event::ParticleSmashAttackGroundDust)),
            "PARTICLE_SOUND_GUARDIAN_GHOST" => Some(ParticleEventType::LevelEvent(Event::ParticleSoundGuardianGhost)),
            "SCULK_CHARGE" => Some(ParticleEventType::LevelEvent(Event::SculkCharge)),
            "SCULK_CHARGE_POP" => Some(ParticleEventType::LevelEvent(Event::SculkChargePop)),
            _ => None,
        },
    };
    Some(ParticleEventType::Particle(particle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();

    /// Loads the real particles.json into the real `ParticleRegistries::particles()` registry
    /// exactly once per test binary (the registry is a process-wide `Lazy` static).
    fn ensure_loaded() {
        INIT.call_once(ParticleRegistries::load);
    }

    #[test]
    fn test_load_particles() {
        ensure_loaded();
        let particles = ParticleRegistries::particles();
        // 125 JSON entries, four intentionally empty mappings. Every mapping
        // with a Bedrock target must survive typed event resolution.
        assert_eq!(particles.len(), 121);

        // Check a specific particle mapping with both an event type and a bedrock id
        let angry_villager = particles
            .get(&"ANGRY_VILLAGER".to_string())
            .expect("ANGRY_VILLAGER should exist");
        assert_eq!(
            angry_villager.event_type,
            Some(ParticleEventType::Particle(BedrockParticleType::VillagerAngry))
        );
        assert_eq!(
            angry_villager.bedrock_identifier,
            Some("minecraft:villager_angry".to_string())
        );

        // Check a particle with only a bedrock id
        let ash = particles.get(&"ASH".to_string()).expect("ASH should exist");
        assert_eq!(ash.event_type, None);
        assert_eq!(ash.bedrock_identifier, Some("geyseropt:ash".to_string()));

        // Check a particle with only an event type
        let dust = particles.get(&"DUST".to_string()).expect("DUST should exist");
        assert_eq!(
            dust.event_type,
            Some(ParticleEventType::Particle(BedrockParticleType::RedDust))
        );
        assert_eq!(dust.bedrock_identifier, None);

        // Particles with no Bedrock equivalent should be skipped entirely
        assert!(particles.get(&"BLOCK_MARKER".to_string()).is_none());

        // A non-particle `eventType` takes Java's LevelEvent fallback.
        let elder_guardian = particles
            .get(&"ELDER_GUARDIAN".to_string())
            .expect("ELDER_GUARDIAN should exist");
        assert_eq!(
            elder_guardian.event_type,
            Some(ParticleEventType::LevelEvent(LevelEvent::ParticleSoundGuardianGhost))
        );
        assert_eq!(
            elder_guardian
                .event_type
                .and_then(|event_type| event_type.id_for_protocol(975)),
            Some(2006)
        );
    }
}
