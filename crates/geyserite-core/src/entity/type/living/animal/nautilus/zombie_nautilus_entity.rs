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
/// ## Status: dead code - the gap described below is now closed elsewhere
///
/// This struct (and the rest of the `ZombieNautilusEntity`/`AbstractNautilusEntity`/
/// `TemperatureVariantAnimal` hierarchy under `entity/type/living/animal/...`) is still never
/// constructed - the live spawn path
/// (`translator/protocol/java/add_entity.rs::JavaAddEntityTranslator`) spawns every Java
/// entity as a single generic `CachedEntityWithType`, not as species-specific structs like
/// this one, and dispatches per-species metadata through free functions instead
/// (`entity/metadata.rs`, `entity/variant.rs`).
///
/// A previous pass fixed Zombie Nautilus (and Nautilus) not spawning at all (missing
/// `JavaEntityType`/`ENTITY_DEFINITIONS` entries) and correctly identified, but left open, a
/// systemic gap: no generic Bedrock entity-property-manager was wired into the live spawn
/// path, and there was no Java metadata dispatch for any `BuiltInVariant`-style metadata
/// (Cat/Frog/Pig/Cow/Chicken/ZombieNautilus all always rendered their default appearance).
///
/// **That gap is now closed** by `crate::entity::variant` (the generic
/// property-manager-plus-metadata-dispatch mechanism, wired into `add_entity.rs` and
/// `translator/protocol/java/set_entity_data.rs`) together with
/// `EntityBase::{init_property_manager, set_enum_property, drain_dirty_properties}` in
/// `entity/base.rs`. Zombie Nautilus's variant (`apply_zombie_nautilus_variant`), and Cat/
/// Frog/Pig/Cow/Chicken's, are handled there directly against `&dyn Entity` /
/// `CachedEntityWithType`, not through this dead struct - so this file's `set_bedrock_variant`
/// below remains unreachable and is not where to look for the live implementation.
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
    /// **Dead code**: `ZombieNautilusEntity` (this struct) is never constructed by the live
    /// spawn path - see the module-level doc comment above. Nothing currently calls this
    /// method.
    ///
    /// In Java (as of upstream commit `5b19852c9`), this method:
    /// 1. Calls `ZombieNautilusEntity.VARIANT_ENUM_PROPERTY.apply(propertyManager, variant)`
    ///    - note: as of that commit this is `ZombieNautilusEntity`'s *own*
    ///    `EnumProperty<BuiltInVariant>` (Bedrock property identifier `"variant"`), not
    ///    `TemperatureVariantAnimal.TEMPERATE_VARIANT_PROPERTY` (`"climate_variant"`) as this
    ///    comment previously said.
    /// 2. Calls `updateBedrockEntityProperties()` to send the property update.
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
