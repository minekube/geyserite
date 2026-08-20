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
/// ## Status (re-checked, current `main`): still blocked, but the blocker has changed
///
/// Upstream commit `5b19852c915441dd1d275af67f03cb385cc5aaee` ("Fix zombie nautilus variant
/// not displaying on Bedrock clients (#6131)") added, in Java:
/// - `ZombieNautilusEntity.VARIANT_ENUM_PROPERTY` - its own `EnumProperty<BuiltInVariant>`
///   (identifier `"variant"`, values `DEFAULT`="temperate"/`CORAL`="warm" - note this is its
///   *own* nested `BuiltInVariant` enum, not `TemperatureVariantAnimal.BuiltInVariant`) and
///   `VARIANT_READER`, replacing the old code that reused `TemperatureVariantAnimal`'s shared
///   property/enum for this entity.
/// - `EntityDefinitions.ZOMBIE_NAUTILUS`: `.property(VARIANT_ENUM_PROPERTY)` and
///   `.addTranslator(MetadataTypes.ZOMBIE_NAUTILUS_VARIANT, ZombieNautilusEntity::setVariant)`.
/// - `RegistryCache`/`JavaRegistries`: `ZOMBIE_NAUTILUS_VARIANT` now typed/read via
///   `ZombieNautilusEntity.VARIANT_READER` instead of `TemperatureVariantAnimal.VARIANT_READER`.
///
/// This session re-investigated whether `set_bedrock_variant` (below) being a stub is still
/// the actual blocker, since a lot of entity infrastructure landed since this note was
/// originally written (nametag/team system, entity movement dispatch, the `entity/type/` vs
/// `entity/r#type/` sweep). Findings, with evidence:
///
/// 1. **`EnumProperty` now exists** (`crate::entity::properties::enum_property`) - the
///    low-level Bedrock-property primitive Java's `EnumProperty<T>` maps to is no longer
///    missing. This part of the old blocker is resolved.
/// 2. **But this whole `ZombieNautilusEntity`/`AbstractNautilusEntity`/
///    `TemperatureVariantAnimal` struct hierarchy under `entity/type/living/animal/...` is
///    dead code** - never constructed anywhere. The live spawn path
///    (`translator/protocol/java/add_entity.rs::JavaAddEntityTranslator`) spawns every
///    Java entity as a single generic `CachedEntityWithType`, not as species-specific structs.
///    So even a perfect `set_bedrock_variant` port here would never run.
/// 3. **The base mob wasn't even spawnable at all** until this fix: `JavaEntityType`
///    (`entity/definitions.rs`) had no `Nautilus`/`ZombieNautilus` variants, and
///    `from_id()` mapped protocol ids 88/152 to `None` with a stale "not in Bedrock yet"
///    comment - contradicted by current upstream Java (`EntityDefinitions.java`:
///    `NAUTILUS`/`ZOMBIE_NAUTILUS` both have real identifiers `minecraft:nautilus`/
///    `minecraft:zombie_nautilus`). **Fixed in this pass**: both variants and their
///    `ENTITY_DEFINITIONS` entries (width 0.95, height 0.875, matching Java's
///    `abstractNautilusBase`) were added, so Zombie Nautilus (and Nautilus) now spawn on
///    Bedrock clients at all - previously they were silently dropped
///    (`ENTITY_DEFINITIONS.get_by_id` returned `None`, `JavaAddEntityTranslator` returned
///    early without sending any `AddEntityPacket`).
/// 4. **Still missing, and out of this fix's scope** (requires touching
///    `translator/protocol/java/`, not `entity/`): there is no generic Bedrock
///    entity-property-manager wired into the live spawn path at all -
///    `JavaAddEntityTranslator` hardcodes `properties: EntityProperties::default()` on every
///    `AddEntityPacket` (`add_entity.rs`) - and there is no Java metadata dispatch anywhere
///    in the codebase for *any* `BuiltInVariant`-style metadata (checked: no references to
///    `CAT_VARIANT`/`FROG_VARIANT`/`PIG_VARIANT`/`COW_VARIANT`/`CHICKEN_VARIANT` outside this
///    same class of dead code in `entity/farm.rs` and `entity/special_animals.rs`). This is
///    a systemic gap affecting every temperature/built-in-variant animal, not specific to
///    Zombie Nautilus - it needs a real `EntityDefinition.properties` field plus dispatch
///    wiring in `translator/protocol/java/set_entity_data.rs`, which is out of scope for a
///    fix confined to `entity/`.
///
/// Net effect of this pass: Zombie Nautilus now renders on Bedrock (as its default/temperate
/// look) instead of not rendering at all. It still always shows the temperate look rather
/// than switching to coral/warm - that part of the original bug remains, blocked on the
/// property-manager + metadata-dispatch infrastructure described in point 4 above.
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
