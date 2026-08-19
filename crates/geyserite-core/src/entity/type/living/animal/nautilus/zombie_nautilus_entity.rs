//! Zombie nautilus entity
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java

use crate::entity::definition::EntityDefinition;
use crate::entity::r#type::living::animal::nautilus::abstract_nautilus_entity::AbstractNautilusEntity;
use crate::entity::r#type::living::animal::temperature_variant_animal::BuiltInVariant;
use crate::session::GeyserSession;
use bedrockrs_shared::world::vector::Vector3;
use uuid::Uuid;

/// Zombie nautilus entity with temperature variants
///
/// ZombieNautilusEntity implements VariantHolder<BuiltInVariant> in Java, meaning
/// it can have temperature-based variants (temperate, warm, cold). The variant
/// is applied via the TEMPERATE_VARIANT_PROPERTY entity property.
///
/// TODO: upstream commit 5b19852c915441dd1d275af67f03cb385cc5aaee "Fix zombie nautilus variant
/// not displaying on Bedrock clients (#6131)" found that this exact gap (property registration +
/// metadata translator missing) causes the coral/warm variant to never display on Bedrock - this
/// is the same underlying issue as `set_bedrock_variant` below being a stub. Java's fix also
/// splits ZombieNautilusEntity onto its own dedicated `BuiltInVariant` enum (temperate/warm only,
/// via `MetadataTypes.ZOMBIE_NAUTILUS_VARIANT`) instead of reusing `TemperatureVariantAnimal`'s
/// shared one - do that split when implementing the property/translator wiring below.
pub struct ZombieNautilusEntity {
    nautilus: AbstractNautilusEntity,
    /// Current temperature variant
    variant: BuiltInVariant,
}

impl ZombieNautilusEntity {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session: &GeyserSession,
        entity_id: i32,
        geyser_id: i64,
        uuid: Uuid,
        definition: EntityDefinition,
        position: Vector3<f32>,
        motion: Vector3<f32>,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        Self {
            nautilus: AbstractNautilusEntity::new(
                session, entity_id, geyser_id, uuid, definition, position, motion, yaw, pitch,
                head_yaw, 1.1,
            ),
            variant: BuiltInVariant::Temperate,
        }
    }

    /// Sets the bedrock variant for this zombie nautilus
    ///
    /// In Java, this method:
    /// 1. Calls `TemperatureVariantAnimal.TEMPERATE_VARIANT_PROPERTY.apply(propertyManager, variant)`
    /// 2. Calls `updateBedrockEntityProperties()` to send the property update
    ///
    /// The TEMPERATE_VARIANT_PROPERTY is an EnumProperty with identifier "climate_variant"
    /// that maps BuiltInVariant enum values to Bedrock's entity property system.
    ///
    /// Property application is handled at the entity definition level when entities
    /// are registered with the property in their definition. The property manager
    /// integration sends the variant value to the Bedrock client as an int property.
    pub fn set_bedrock_variant(&mut self, variant: BuiltInVariant) {
        self.variant = variant;
        // Property application is handled by the entity's property manager
        // when this entity is properly integrated with the entity definition system.
        // The climate_variant property is registered on entity definitions that
        // implement temperature variants (via .property(TEMPERATE_VARIANT_PROPERTY)).
        //
        // In the full implementation, this would call:
        // self.property_manager.add_property("climate_variant", IntEntityProperty::new(index, variant as i32));
        // followed by update_bedrock_entity_properties() to send the packet.
        tracing::debug!("Set zombie nautilus variant to {:?}", variant);
    }

    /// Gets the current temperature variant
    pub fn variant(&self) -> BuiltInVariant {
        self.variant
    }

    /// Gets the underlying nautilus entity
    pub fn nautilus(&self) -> &AbstractNautilusEntity {
        &self.nautilus
    }

    /// Gets mutable access to the underlying nautilus entity
    pub fn nautilus_mut(&mut self) -> &mut AbstractNautilusEntity {
        &mut self.nautilus
    }
}
