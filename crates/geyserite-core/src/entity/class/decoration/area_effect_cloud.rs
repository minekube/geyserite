//! The clouds of lingering potions and of the ender dragon
//!
//! Ported from: org/geysermc/geyser/entity/type/AreaEffectCloudEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::data::{Particle, ParticleData};

use super::super::{Cx, EntityClass, Root};
use crate::entity::EntityFlag;
use crate::registry::{ParticleEventType, ParticleRegistries};
use crate::util::entity_utils::pascal_to_snake_case;

/// The smallest number above zero, `Float.MIN_VALUE` in Java
const ALMOST_NOTHING: f32 = f32::from_bits(1);

#[derive(Default)]
pub struct AreaEffectCloudEntity {
    parent: Root,
}

impl EntityClass for AreaEffectCloudEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Without it the cloud doesn't appear
        cx.put_int(entity_data_id::AREA_EFFECT_CLOUD_DURATION, i32::MAX);
        cx.put_float(entity_data_id::AREA_EFFECT_CLOUD_RADIUS, 3.0);
        // The client must not make it smaller, the server does that
        cx.put_float(entity_data_id::AREA_EFFECT_CLOUD_CHANGE_ON_PICKUP, ALMOST_NOTHING);
        cx.put_float(entity_data_id::AREA_EFFECT_CLOUD_CHANGE_RATE, ALMOST_NOTHING);
        cx.set_flag(EntityFlag::FireImmune, true);
    }
}

impl AreaEffectCloudEntity {
    pub fn set_radius(&self, cx: Cx, radius: f32) {
        // The client removes smaller clouds
        let radius = radius.clamp(0.5, 32.0);
        cx.put_float(entity_data_id::AREA_EFFECT_CLOUD_RADIUS, radius);
        cx.put_float(entity_data_id::WIDTH, 2.0 * radius);
    }

    pub fn set_particle(&self, cx: Cx, particle: Particle) {
        let name = pascal_to_snake_case(&format!("{:?}", particle.particle_type)).to_uppercase();
        let mapping = ParticleRegistries::particles().get(&name);
        if let Some(ParticleEventType::Particle(bedrock)) = mapping.and_then(|mapping| mapping.event_type) {
            if let Some(id) = bedrock.id(cx.session.protocol_version()) {
                cx.put_int(entity_data_id::AREA_EFFECT_CLOUD_PARTICLE, id);
            }
        }
        if let ParticleData::Color(color) = particle.data {
            cx.put_int(entity_data_id::EFFECT_COLOR, color);
        }
    }
}
