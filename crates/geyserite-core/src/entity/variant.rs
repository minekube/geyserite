//! Data-driven entity variant resolution
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/VariantHolder.java
//! - org/geysermc/geyser/entity/type/living/animal/VariantIntHolder.java
//! - org/geysermc/geyser/entity/type/living/animal/TemperatureVariantAnimal.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/CatEntity.java (`BuiltInVariant`)
//! - org/geysermc/geyser/entity/type/living/animal/FrogEntity.java (`BuiltInVariant`)
//! - org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/VariantHolder.java
//!
//! Java sends "data-driven variants" (cat/frog/pig/cow/chicken/zombie-nautilus appearance) as
//! the network ID of an entry in a Java registry (`minecraft:cat_variant`,
//! `minecraft:pig_variant`, etc. - synced during configuration via
//! `ClientboundRegistryDataPacket`, see `crate::translator::protocol::java::registry_data`).
//! `VariantHolder.reader()` resolves that ID to the registry entry's identifier, then matches
//! it against a hardcoded list of vanilla Bedrock-known variants (falling back to a default
//! for any data-driven/modded variant Bedrock doesn't have a look for).
//!
//! Two different Bedrock-side mechanisms carry the resolved variant, and Java picks per mob
//! (verified against upstream source, not assumed):
//! - Cat and Frog implement `VariantIntHolder`: the resolved variant's ordinal is written
//!   directly into the entity's `EntityDataTypes.VARIANT` metadata field (id 2).
//! - Pig, Cow, and Chicken extend `TemperatureVariantAnimal`, and Zombie Nautilus has its own
//!   near-identical setup: the resolved variant is applied to a Bedrock **entity property**
//!   (`minecraft:climate_variant` for the three temperature animals, `minecraft:variant` for
//!   Zombie Nautilus) via `GeyserEntityPropertyManager`, then flushed to the client in its own
//!   `SetEntityDataPacket` carrying just the property update
//!   (`Entity.updateBedrockEntityProperties()`).
//! - Regular (non-zombie) Nautilus has no variant at all in Java - `EntityDefinitions.NAUTILUS`
//!   registers no property and no variant translator, unlike `ZOMBIE_NAUTILUS`.

use once_cell::sync::Lazy;
use std::collections::HashMap;

use crate::entity::properties::{EnumPropertyType, GeyserEntityProperties, PropertyEnum, PropertyType};
use crate::entity::{Entity, JavaEntityType};
use crate::session::GeyserSession;
use geyserite_api::Identifier;

// =============================================================================
// Registry resolution (shared by both mechanisms)
// =============================================================================

/// Resolves a Java "variant" registry network ID (as received in entity metadata) to the
/// matching Bedrock built-in variant's ordinal.
///
/// Mirrors `VariantHolder.reader()`: looks up the registry entry's identifier for `java_id`,
/// then returns the index of the first entry in `java_identifiers` whose value matches it. If
/// the registry hasn't loaded that entry (data-driven/modded variant, or registry data hasn't
/// arrived yet), returns `fallback_ordinal` - matching every `RegistryReader<BuiltInVariant>`
/// registered in `RegistryCache.java`, which all fall back to a specific default rather than
/// erroring.
pub fn resolve_variant_ordinal(
    session: &GeyserSession,
    registry_key: &str,
    java_id: i32,
    java_identifiers: &[&str],
    fallback_ordinal: i32,
) -> i32 {
    let cache = session.registry_cache().read();
    let Some(entry_id) = cache.variant_registry_entry(registry_key, java_id) else {
        return fallback_ordinal;
    };
    java_identifiers
        .iter()
        .position(|id| identifier_matches(entry_id, id))
        .map(|idx| idx as i32)
        .unwrap_or(fallback_ordinal)
}

/// Registry entries are stored with their full key (e.g. `"minecraft:black"`); our hardcoded
/// built-in variant identifiers are bare paths (e.g. `"black"`), matching Java's default
/// `BuiltIn.javaIdentifier()` = `MinecraftKey.key(name().toLowerCase())`, which always uses the
/// `minecraft` namespace for these vanilla enums.
fn identifier_matches(entry_id: &str, java_identifier: &str) -> bool {
    entry_id == java_identifier
        || entry_id
            .strip_prefix("minecraft:")
            .is_some_and(|path| path == java_identifier)
}

// =============================================================================
// Cat / Frog: VariantIntHolder (direct EntityDataTypes.VARIANT metadata)
// =============================================================================

/// Cat variant identifiers, ordered by Bedrock ordinal (matches `CatEntity.BuiltInVariant`).
pub const CAT_VARIANTS: &[&str] = &[
    "white",
    "black",
    "red",
    "siamese",
    "british_shorthair",
    "calico",
    "persian",
    "ragdoll",
    "tabby",
    "all_black",
    "jellie",
];
/// `RegistryCache.java`: `register(JavaRegistries.CAT_VARIANT, VariantHolder.reader(..., CatEntity.BuiltInVariant.BLACK))`.
pub const CAT_VARIANT_FALLBACK: i32 = 1; // BLACK

/// Frog variant identifiers, ordered by Bedrock ordinal (matches `FrogEntity.BuiltInVariant`).
pub const FROG_VARIANTS: &[&str] = &["temperate", "cold", "warm"];
/// `RegistryCache.java`: `register(JavaRegistries.FROG_VARIANT, VariantHolder.reader(..., FrogEntity.BuiltInVariant.TEMPERATE))`.
pub const FROG_VARIANT_FALLBACK: i32 = 0; // TEMPERATE

/// Resolves and applies a cat's variant directly to Bedrock `EntityDataTypes.VARIANT` metadata.
///
/// Ported from: `CatEntity.setBedrockVariantId()` (via `VariantIntHolder.setBedrockVariant()`).
pub fn apply_cat_variant(session: &GeyserSession, entity: &dyn Entity, java_id: i32) {
    let ordinal = resolve_variant_ordinal(
        session,
        "minecraft:cat_variant",
        java_id,
        CAT_VARIANTS,
        CAT_VARIANT_FALLBACK,
    );
    set_variant_metadata(entity, ordinal);
}

/// Resolves and applies a frog's variant directly to Bedrock `EntityDataTypes.VARIANT` metadata.
///
/// Ported from: `FrogEntity.setBedrockVariantId()` (via `VariantIntHolder.setBedrockVariant()`).
pub fn apply_frog_variant(session: &GeyserSession, entity: &dyn Entity, java_id: i32) {
    let ordinal = resolve_variant_ordinal(
        session,
        "minecraft:frog_variant",
        java_id,
        FROG_VARIANTS,
        FROG_VARIANT_FALLBACK,
    );
    set_variant_metadata(entity, ordinal);
}

fn set_variant_metadata(entity: &dyn Entity, ordinal: i32) {
    use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
    entity
        .base()
        .set_entity_data(entity_data_id::VARIANT, EntityDataValue::Int(ordinal));
}

// =============================================================================
// Pig / Cow / Chicken: TemperatureVariantAnimal (entity property)
// =============================================================================

/// Shared pig/cow/chicken temperature variant identifiers - these double as both the Java
/// registry identifiers used to resolve the variant (matches
/// `TemperatureVariantAnimal.BuiltInVariant`'s default `javaIdentifier()`) and the Bedrock
/// property's enum value strings (matches `EnumProperty.allBedrockValues()`, which uses
/// `name().toLowerCase()` - identical text for this enum).
pub const TEMPERATURE_VARIANTS: &[&str] = &["temperate", "warm", "cold"];
/// `RegistryCache.java`: `register(..., TemperatureVariantAnimal.VARIANT_READER)`, whose
/// fallback is `TemperatureVariantAnimal.BuiltInVariant.TEMPERATE`.
pub const TEMPERATURE_VARIANT_FALLBACK: i32 = 0; // TEMPERATE

/// A pig/cow/chicken temperature variant, backing the `minecraft:climate_variant` Bedrock
/// entity property.
///
/// Ported from: `TemperatureVariantAnimal.BuiltInVariant`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemperatureVariant {
    Temperate,
    Warm,
    Cold,
}

impl TemperatureVariant {
    fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            1 => Self::Warm,
            2 => Self::Cold,
            _ => Self::Temperate,
        }
    }
}

impl PropertyEnum for TemperatureVariant {
    fn all_values() -> &'static [Self] {
        &[Self::Temperate, Self::Warm, Self::Cold]
    }

    fn to_bedrock_string(&self) -> String {
        TEMPERATURE_VARIANTS[self.ordinal() as usize].to_string()
    }

    fn ordinal(&self) -> i32 {
        match self {
            Self::Temperate => 0,
            Self::Warm => 1,
            Self::Cold => 2,
        }
    }
}

/// The `minecraft:climate_variant` Bedrock entity property shared by pigs, cows, and chickens.
///
/// Ported from: `TemperatureVariantAnimal.TEMPERATE_VARIANT_PROPERTY`.
pub static TEMPERATE_VARIANT_PROPERTY: Lazy<EnumPropertyType<TemperatureVariant>> = Lazy::new(|| {
    EnumPropertyType::new(
        Identifier::minecraft("climate_variant").expect("valid identifier"),
        TemperatureVariant::Temperate,
    )
});

/// Resolves and applies a pig/cow/chicken's temperature variant to its `climate_variant`
/// Bedrock entity property, then immediately flushes the update to the client.
///
/// Ported from: `TemperatureVariantAnimal.setBedrockVariant()` (applies the property, then
/// calls `updateBedrockEntityProperties()` to send it right away - it doesn't wait for the end
/// of `JavaSetEntityDataTranslator`'s metadata loop, matching `Entity.updateBedrockMetadata()`
/// batching only regular dirty metadata, not properties that were already flushed).
pub fn apply_temperature_variant(
    session: &GeyserSession,
    entity: &dyn Entity,
    registry_key: &str,
    java_id: i32,
) {
    let ordinal = resolve_variant_ordinal(
        session,
        registry_key,
        java_id,
        TEMPERATURE_VARIANTS,
        TEMPERATURE_VARIANT_FALLBACK,
    );
    entity
        .base()
        .set_enum_property(&TEMPERATE_VARIANT_PROPERTY, TemperatureVariant::from_ordinal(ordinal));
    flush_properties(session, entity);
}

// =============================================================================
// Zombie Nautilus: its own EnumProperty (not TemperatureVariantAnimal's)
// =============================================================================

/// Zombie nautilus variant Java registry identifiers, ordered by ordinal (matches
/// `ZombieNautilusEntity.BuiltInVariant`'s overridden `javaIdentifier()` -
/// `DEFAULT("temperate")`/`CORAL("warm")` - which is *not* the same string as the Bedrock
/// property value below).
const ZOMBIE_NAUTILUS_JAVA_IDS: &[&str] = &["temperate", "warm"];
/// `RegistryCache.java`: `register(JavaRegistries.ZOMBIE_NAUTILUS_VARIANT, ZombieNautilusEntity.VARIANT_READER)`,
/// whose fallback is `ZombieNautilusEntity.BuiltInVariant.DEFAULT`.
const ZOMBIE_NAUTILUS_VARIANT_FALLBACK: i32 = 0; // DEFAULT

/// A zombie nautilus variant, backing the `minecraft:variant` Bedrock entity property.
///
/// Ported from: `ZombieNautilusEntity.BuiltInVariant`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZombieNautilusVariant {
    Default,
    Coral,
}

impl ZombieNautilusVariant {
    fn from_ordinal(ordinal: i32) -> Self {
        if ordinal == 1 {
            Self::Coral
        } else {
            Self::Default
        }
    }
}

impl PropertyEnum for ZombieNautilusVariant {
    fn all_values() -> &'static [Self] {
        &[Self::Default, Self::Coral]
    }

    // Bedrock property value strings come from `enum.name().toLowerCase()` in Java
    // (`EnumProperty.allBedrockValues()`), i.e. the enum constant's own name - NOT the
    // `javaId` constructor argument used for registry matching (`ZOMBIE_NAUTILUS_JAVA_IDS`).
    fn to_bedrock_string(&self) -> String {
        match self {
            Self::Default => "default".to_string(),
            Self::Coral => "coral".to_string(),
        }
    }

    fn ordinal(&self) -> i32 {
        match self {
            Self::Default => 0,
            Self::Coral => 1,
        }
    }
}

/// The `minecraft:variant` Bedrock entity property for zombie nautiluses.
///
/// Ported from: `ZombieNautilusEntity.VARIANT_ENUM_PROPERTY`.
pub static ZOMBIE_NAUTILUS_VARIANT_PROPERTY: Lazy<EnumPropertyType<ZombieNautilusVariant>> =
    Lazy::new(|| {
        EnumPropertyType::new(
            Identifier::minecraft("variant").expect("valid identifier"),
            ZombieNautilusVariant::Default,
        )
    });

/// Resolves and applies a zombie nautilus's variant to its `variant` Bedrock entity property,
/// then immediately flushes the update to the client.
///
/// Ported from: `ZombieNautilusEntity.setBedrockVariant()`.
pub fn apply_zombie_nautilus_variant(session: &GeyserSession, entity: &dyn Entity, java_id: i32) {
    let ordinal = resolve_variant_ordinal(
        session,
        "minecraft:zombie_nautilus_variant",
        java_id,
        ZOMBIE_NAUTILUS_JAVA_IDS,
        ZOMBIE_NAUTILUS_VARIANT_FALLBACK,
    );
    entity.base().set_enum_property(
        &ZOMBIE_NAUTILUS_VARIANT_PROPERTY,
        ZombieNautilusVariant::from_ordinal(ordinal),
    );
    flush_properties(session, entity);
}

/// Sends a `SetEntityDataPacket` carrying only whatever int/float properties are currently
/// pending on `entity`, if any. No-op if there's nothing pending.
///
/// Ported from: `Entity.updateBedrockEntityProperties()`.
fn flush_properties(session: &GeyserSession, entity: &dyn Entity) {
    use bedrock_protocol_rs::packet::{
        EntityFloatProperty as BedrockFloatProperty, EntityIntProperty as BedrockIntProperty,
        EntityProperties, SetEntityDataPacket,
    };
    use bedrock_protocol_rs::types::EntityDataMap;

    let (int_props, float_props) = entity.base().drain_dirty_properties();
    if int_props.is_empty() && float_props.is_empty() {
        return;
    }

    let packet = SetEntityDataPacket {
        runtime_entity_id: entity.geyser_id(),
        metadata: EntityDataMap::default(),
        tick: 0,
        properties: EntityProperties {
            int_properties: int_props
                .into_iter()
                .map(|p| BedrockIntProperty { index: p.index as u32, value: p.value })
                .collect(),
            float_properties: float_props
                .into_iter()
                .map(|p| BedrockFloatProperty { index: p.index as u32, value: p.value })
                .collect(),
        },
    };
    session.send_packet(&packet);
}

// =============================================================================
// Sulfur Cube: `sulfur_cube_archetype` StringEnumProperty (26.2 "Chaos Cubed" diamond merge)
// =============================================================================
//
// Unlike the registry-driven variants above, Sulfur Cube's archetype isn't resolved from Java
// metadata at all - it's derived from the item a player feeds it (`SulfurCubeEntity.setBody()`,
// called from `JavaSetEquipmentTranslator` for the `BODY` equipment slot - see
// `translator/protocol/java/set_equipment.rs`), matched against `ItemTag.SULFUR_CUBE_ARCHETYPE_*`
// tags (`session/cache/tags/item_tag.rs`).

/// The Bedrock `sulfur_cube_archetype` string-enum property's possible values, in the order
/// `SulfurCubeEntity`'s static initializer builds them (`BEDROCK_ARCHETYPES.add("none")` then
/// `addAll(ARCHETYPE_MAPPING.values())`).
///
/// Java's `ARCHETYPE_MAPPING` is a `HashMap<Tag<Item>, String>`, so its real `.values()`
/// iteration order is JVM `HashMap` bucket order (a function of each `Tag<Item>` record's
/// hashCode and the map's internal capacity), not the static initializer's textual `.put(...)`
/// order - and not practically reproducible here without running the actual JVM. This uses the
/// `.put(...)` declaration order as a deterministic stand-in instead: the property's value
/// array and the index resolved for any given archetype are both generated by this same
/// self-consistent order within this port, so lookups round-trip correctly regardless - only a
/// byte-level comparison against a real Java Geyser packet capture would observe the
/// difference, and no such capture exists yet for Sulfur Cube (not in the golden file).
const SULFUR_CUBE_ARCHETYPE_VALUES: &[&str] = &[
    "none",
    "bouncy",
    "regular",
    "slow_bouncy",
    "slow_flat",
    "fast_flat",
    "light",
    "fast_sliding",
    "slow_sliding",
    "sticky",
    "high_resistance",
    "explosive",
    "hot",
];

/// A Sulfur Cube archetype, backing the `minecraft:sulfur_cube_archetype` Bedrock entity
/// property.
///
/// Ported from: `SulfurCubeEntity.ARCHETYPE_MAPPING`'s values (there is no Java enum for this -
/// it's a flat set of strings, so this enum exists purely on the Rust side for
/// `PropertyEnum`/`EnumPropertyType` reuse).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SulfurCubeArchetype {
    None,
    Bouncy,
    Regular,
    SlowBouncy,
    SlowFlat,
    FastFlat,
    Light,
    FastSliding,
    SlowSliding,
    Sticky,
    HighResistance,
    Explosive,
    Hot,
}

impl PropertyEnum for SulfurCubeArchetype {
    fn all_values() -> &'static [Self] {
        &[
            Self::None,
            Self::Bouncy,
            Self::Regular,
            Self::SlowBouncy,
            Self::SlowFlat,
            Self::FastFlat,
            Self::Light,
            Self::FastSliding,
            Self::SlowSliding,
            Self::Sticky,
            Self::HighResistance,
            Self::Explosive,
            Self::Hot,
        ]
    }

    fn to_bedrock_string(&self) -> String {
        SULFUR_CUBE_ARCHETYPE_VALUES[self.ordinal() as usize].to_string()
    }

    fn ordinal(&self) -> i32 {
        match self {
            Self::None => 0,
            Self::Bouncy => 1,
            Self::Regular => 2,
            Self::SlowBouncy => 3,
            Self::SlowFlat => 4,
            Self::FastFlat => 5,
            Self::Light => 6,
            Self::FastSliding => 7,
            Self::SlowSliding => 8,
            Self::Sticky => 9,
            Self::HighResistance => 10,
            Self::Explosive => 11,
            Self::Hot => 12,
        }
    }
}

/// The `minecraft:sulfur_cube_archetype` Bedrock entity property.
///
/// Ported from: `SulfurCubeEntity.SULFUR_CUBE_ARCHETYPE_PROPERTY`.
pub static SULFUR_CUBE_ARCHETYPE_PROPERTY: Lazy<EnumPropertyType<SulfurCubeArchetype>> = Lazy::new(|| {
    EnumPropertyType::new(
        Identifier::minecraft("sulfur_cube_archetype").expect("valid identifier"),
        SulfurCubeArchetype::None,
    )
});

/// Resolves a Sulfur Cube's archetype for a body item, matching the `ARCHETYPE_MAPPING` lookup
/// in `SulfurCubeEntity.setBody()`: empty stack -> `none`, otherwise the first
/// `ItemTag.SULFUR_CUBE_ARCHETYPE_*` tag the item matches (iterated in the same declaration
/// order as `SULFUR_CUBE_ARCHETYPE_VALUES` above - see its docs for the HashMap-order caveat),
/// falling back to `regular` if the item matches none of them ("Needs a value, this is the
/// best default" - Java's own comment for this exact fallback).
fn resolve_sulfur_cube_archetype(
    session: &GeyserSession,
    stack: &crate::inventory::GeyserItemStack,
) -> SulfurCubeArchetype {
    use crate::session::cache::tags::item_tag::ItemTag;
    use geyserite_protocol_java::data::ResourceKey;

    if stack.is_empty() {
        return SulfurCubeArchetype::None;
    }

    const ARCHETYPE_TAGS: &[(fn() -> ItemTag, SulfurCubeArchetype)] = &[
        (ItemTag::sulfur_cube_archetype_bouncy, SulfurCubeArchetype::Bouncy),
        (ItemTag::sulfur_cube_archetype_regular, SulfurCubeArchetype::Regular),
        (ItemTag::sulfur_cube_archetype_slow_bouncy, SulfurCubeArchetype::SlowBouncy),
        (ItemTag::sulfur_cube_archetype_slow_flat, SulfurCubeArchetype::SlowFlat),
        (ItemTag::sulfur_cube_archetype_fast_flat, SulfurCubeArchetype::FastFlat),
        (ItemTag::sulfur_cube_archetype_light, SulfurCubeArchetype::Light),
        (ItemTag::sulfur_cube_archetype_fast_sliding, SulfurCubeArchetype::FastSliding),
        (ItemTag::sulfur_cube_archetype_slow_sliding, SulfurCubeArchetype::SlowSliding),
        (ItemTag::sulfur_cube_archetype_sticky, SulfurCubeArchetype::Sticky),
        (ItemTag::sulfur_cube_archetype_high_resistance, SulfurCubeArchetype::HighResistance),
        (ItemTag::sulfur_cube_archetype_explosive, SulfurCubeArchetype::Explosive),
        (ItemTag::sulfur_cube_archetype_hot, SulfurCubeArchetype::Hot),
    ];

    let item_id = stack.java_id();
    for (tag_fn, archetype) in ARCHETYPE_TAGS {
        let tag = tag_fn();
        let resource_key = ResourceKey::minecraft(tag.name);
        if session.tag_cache().is_item_in_tag(&resource_key, item_id) {
            return *archetype;
        }
    }

    SulfurCubeArchetype::Regular
}

/// Applies a Sulfur Cube's "body" item: the item it's holding/eating, resolved to an archetype.
///
/// Unlike every other `BODY`-equipment-slot mob (llama carpets, wolf armor - see
/// `LivingEntity.setBody()`/`entity/living.rs`'s `update_armor()`), Sulfur Cube does NOT store
/// the item in the generic per-slot equipment map or send an `ArmorEquipmentPacket` for it -
/// this fully replaces that path with a `MobEquipmentPacket` (hotbar/inventory slot 0,
/// `ContainerId::Inventory`) plus a sound event plus the archetype property update.
///
/// Ported from: `SulfurCubeEntity.setBody(GeyserItemStack)`.
pub fn apply_sulfur_cube_body(
    session: &GeyserSession,
    entity: &dyn Entity,
    stack: &crate::inventory::GeyserItemStack,
) {
    use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket, MobEquipmentPacket};
    use bedrock_protocol_rs::types::Vector3f;

    let mob_equipment_packet = MobEquipmentPacket {
        runtime_entity_id: entity.geyser_id(),
        item: crate::entity::living::item_to_item_data_with_session(session, stack),
        inventory_slot: 0,
        hotbar_slot: 0,
        container_id: 0, // ContainerId::Inventory
    };
    session.send_packet(&mob_equipment_packet);

    // Sulfur Cube's own `EntityDefinition.offset` is 0.0 (see `entity/definitions.rs`), so its
    // Java-space and Bedrock-space positions are identical - no offset adjustment needed here
    // (unlike e.g. dropped items/TNT, which do need one; see `bedrockPosition()` in Java).
    let pos = entity.base().position();
    let sound_packet = LevelSoundEventPacket {
        sound: if stack.is_empty() { sound_events::EJECT_BLOCK } else { sound_events::ABSORB_BLOCK },
        position: Vector3f::new(pos.x, pos.y, pos.z),
        extra_data: -1,
        identifier: "minecraft:sulfur_cube".to_string(),
        baby_sound: false,
        relative_volume_disabled: false,
        entity_unique_id: entity.geyser_id() as i64,
        fire_at_position: None,
    };
    session.send_packet(&sound_packet);

    let archetype = resolve_sulfur_cube_archetype(session, stack);
    entity.base().set_enum_property(&SULFUR_CUBE_ARCHETYPE_PROPERTY, archetype);
    flush_properties(session, entity);
}

// =============================================================================
// Per-entity-type property registration (used at spawn time)
// =============================================================================

/// Bedrock entity-property definitions per Java entity type, for entity types that register at
/// least one property. Built once; cloned into a fresh `GeyserEntityPropertyManager` per spawned
/// entity of that type.
///
/// Ported from: the `.property(...)` calls in `EntityDefinitions.java` (`CHICKEN`, `COW`,
/// `PIG`, `ZOMBIE_NAUTILUS`) feeding `EntityDefinition.registeredProperties()`.
static ENTITY_VARIANT_PROPERTIES: Lazy<HashMap<JavaEntityType, GeyserEntityProperties>> = Lazy::new(|| {
    let mut map = HashMap::new();

    for (entity_type, identifier) in [
        (JavaEntityType::Pig, "minecraft:pig"),
        (JavaEntityType::Cow, "minecraft:cow"),
        (JavaEntityType::Chicken, "minecraft:chicken"),
    ] {
        let mut props = GeyserEntityProperties::new();
        props.add(
            identifier,
            TEMPERATE_VARIANT_PROPERTY.identifier().to_string(),
            TEMPERATE_VARIANT_PROPERTY.nbt_map(),
        );
        map.insert(entity_type, props);
    }

    let mut zombie_nautilus_props = GeyserEntityProperties::new();
    zombie_nautilus_props.add(
        "minecraft:zombie_nautilus",
        ZOMBIE_NAUTILUS_VARIANT_PROPERTY.identifier().to_string(),
        ZOMBIE_NAUTILUS_VARIANT_PROPERTY.nbt_map(),
    );
    map.insert(JavaEntityType::ZombieNautilus, zombie_nautilus_props);

    let mut sulfur_cube_props = GeyserEntityProperties::new();
    sulfur_cube_props.add(
        "minecraft:sulfur_cube",
        SULFUR_CUBE_ARCHETYPE_PROPERTY.identifier().to_string(),
        SULFUR_CUBE_ARCHETYPE_PROPERTY.nbt_map(),
    );
    map.insert(JavaEntityType::SulfurCube, sulfur_cube_props);

    map
});

/// Initializes `entity`'s property manager for its Java entity type, if that type registers any
/// Bedrock entity properties. No-op for every other entity type (matches Java's
/// `definition.registeredProperties().isEmpty()` short-circuit).
///
/// Must be called once, right after the entity is constructed and before its `AddEntityPacket`
/// is built - `spawnEntity()` needs the property manager already seeded with default values so
/// the entity has a valid property state even before any Java metadata arrives.
///
/// Ported from: the `this.propertyManager = ...` line in `Entity`'s constructor.
pub fn init_entity_properties(entity: &dyn Entity, entity_type: JavaEntityType) {
    let Some(properties) = ENTITY_VARIANT_PROPERTIES.get(&entity_type) else {
        return;
    };
    match entity_type {
        JavaEntityType::Pig | JavaEntityType::Cow | JavaEntityType::Chicken => {
            entity.base().init_property_manager(
                properties.clone(),
                &TEMPERATE_VARIANT_PROPERTY,
                TemperatureVariant::Temperate,
            );
        }
        JavaEntityType::ZombieNautilus => {
            entity.base().init_property_manager(
                properties.clone(),
                &ZOMBIE_NAUTILUS_VARIANT_PROPERTY,
                ZombieNautilusVariant::Default,
            );
        }
        _ => {}
    }
}

/// Drains this entity's initial (default) property values, for inclusion in its
/// `AddEntityPacket`. Empty if the entity type has no registered properties.
///
/// Ported from: `Entity.spawnEntity()`'s `propertyManager.applyIntProperties(...)` /
/// `applyFloatProperties(...)` calls.
pub fn take_initial_properties(
    entity: &dyn Entity,
) -> (
    Vec<crate::entity::properties::IntEntityProperty>,
    Vec<crate::entity::properties::FloatEntityProperty>,
) {
    entity.base().drain_dirty_properties()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cat_variants_ordered_by_bedrock_ordinal() {
        assert_eq!(CAT_VARIANTS[0], "white");
        assert_eq!(CAT_VARIANTS[1], "black");
        assert_eq!(CAT_VARIANTS.len(), 11);
        assert_eq!(CAT_VARIANT_FALLBACK, 1); // black
    }

    #[test]
    fn frog_variants_ordered_by_bedrock_ordinal() {
        assert_eq!(FROG_VARIANTS, &["temperate", "cold", "warm"]);
        assert_eq!(FROG_VARIANT_FALLBACK, 0);
    }

    #[test]
    fn temperature_variant_round_trips_ordinal() {
        for variant in [TemperatureVariant::Temperate, TemperatureVariant::Warm, TemperatureVariant::Cold] {
            assert_eq!(TemperatureVariant::from_ordinal(variant.ordinal()), variant);
        }
    }

    #[test]
    fn temperature_variant_bedrock_strings_match_identifiers() {
        for (idx, variant) in TemperatureVariant::all_values().iter().enumerate() {
            assert_eq!(variant.to_bedrock_string(), TEMPERATURE_VARIANTS[idx]);
        }
    }

    #[test]
    fn zombie_nautilus_variant_bedrock_strings() {
        assert_eq!(ZombieNautilusVariant::Default.to_bedrock_string(), "default");
        assert_eq!(ZombieNautilusVariant::Coral.to_bedrock_string(), "coral");
    }

    #[test]
    fn zombie_nautilus_variant_java_ids_differ_from_bedrock_strings() {
        // Regression guard: these must NOT be conflated (see module docs) - the Java
        // registry-matching identifiers ("temperate"/"warm") are distinct strings from the
        // Bedrock property enum values ("default"/"coral").
        assert_eq!(ZOMBIE_NAUTILUS_JAVA_IDS, &["temperate", "warm"]);
        assert_ne!(ZOMBIE_NAUTILUS_JAVA_IDS[0], ZombieNautilusVariant::Default.to_bedrock_string());
    }

    #[test]
    fn temperate_variant_property_identifier() {
        assert_eq!(TEMPERATE_VARIANT_PROPERTY.identifier().to_string(), "minecraft:climate_variant");
    }

    #[test]
    fn zombie_nautilus_variant_property_identifier() {
        assert_eq!(
            ZOMBIE_NAUTILUS_VARIANT_PROPERTY.identifier().to_string(),
            "minecraft:variant"
        );
    }

    #[test]
    fn entity_variant_properties_registered_for_expected_types() {
        assert!(ENTITY_VARIANT_PROPERTIES.contains_key(&JavaEntityType::Pig));
        assert!(ENTITY_VARIANT_PROPERTIES.contains_key(&JavaEntityType::Cow));
        assert!(ENTITY_VARIANT_PROPERTIES.contains_key(&JavaEntityType::Chicken));
        assert!(ENTITY_VARIANT_PROPERTIES.contains_key(&JavaEntityType::ZombieNautilus));
        // Regular Nautilus has no variant in Java (EntityDefinitions.NAUTILUS registers no
        // property, unlike ZOMBIE_NAUTILUS) - must not be present here.
        assert!(!ENTITY_VARIANT_PROPERTIES.contains_key(&JavaEntityType::Nautilus));
    }

    #[test]
    fn identifier_matches_handles_prefixed_and_bare_forms() {
        assert!(identifier_matches("minecraft:black", "black"));
        assert!(identifier_matches("black", "black"));
        assert!(!identifier_matches("minecraft:black", "white"));
    }
}
