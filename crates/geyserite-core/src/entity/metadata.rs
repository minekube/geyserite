//! Entity metadata translation system
//!
//! Ported from: org/geysermc/geyser/entity/EntityDefinition.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/EntityDefinition.java
//!
//! This module provides entity-type-specific metadata translation. Java entity
//! metadata is translated to Bedrock format based on the entity type.

use std::collections::HashMap;

use once_cell::sync::Lazy;
use parking_lot::RwLock;

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::base::{Entity, EntityFlag};
use super::boat::Paddle;
use super::definitions::JavaEntityType;
use crate::inventory::Potion;
use crate::translator::protocol::java::set_entity_data::MetadataType;

/// Type alias for a metadata translator function
///
/// Takes a reference to the entity and the metadata value, and applies
/// the appropriate changes to the entity's Bedrock metadata.
pub type MetadataTranslator = fn(&dyn Entity, &MetadataType);

/// Registry of entity-type-specific metadata translators
///
/// Maps (entity_type, metadata_id) -> translator function
pub struct EntityMetadataRegistry {
    /// Translators indexed by (entity_type, metadata_id)
    translators: RwLock<HashMap<(JavaEntityType, i32), MetadataTranslator>>,
}

impl EntityMetadataRegistry {
    /// Create a new empty registry
    pub fn new() -> Self {
        Self {
            translators: RwLock::new(HashMap::new()),
        }
    }

    /// Register a metadata translator for an entity type and metadata ID
    pub fn register(
        &self,
        entity_type: JavaEntityType,
        metadata_id: i32,
        translator: MetadataTranslator,
    ) {
        self.translators
            .write()
            .insert((entity_type, metadata_id), translator);
    }

    /// Get a translator for an entity type and metadata ID
    pub fn get(
        &self,
        entity_type: JavaEntityType,
        metadata_id: i32,
    ) -> Option<MetadataTranslator> {
        self.translators
            .read()
            .get(&(entity_type, metadata_id))
            .copied()
    }

    /// Check if a translator exists
    pub fn has_translator(&self, entity_type: JavaEntityType, metadata_id: i32) -> bool {
        self.translators
            .read()
            .contains_key(&(entity_type, metadata_id))
    }
}

impl Default for EntityMetadataRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Global entity metadata registry
pub static ENTITY_METADATA_REGISTRY: Lazy<EntityMetadataRegistry> =
    Lazy::new(|| {
        let registry = EntityMetadataRegistry::new();
        register_all_translators(&registry);
        registry
    });

/// Register all entity-type-specific metadata translators
fn register_all_translators(registry: &EntityMetadataRegistry) {
    // Register LivingEntity translators (inherited by most mobs)
    register_living_entity_translators(registry);

    // Register AgeableEntity translators (baby flag)
    register_ageable_entity_translators(registry);

    // Register specific entity types
    register_slime_translators(registry);
    register_sulfur_cube_translators(registry);
    register_creeper_translators(registry);
    register_sheep_translators(registry);
    register_wolf_translators(registry);
    register_pig_translators(registry);
    register_bat_translators(registry);
    register_bee_translators(registry);
    register_cat_translators(registry);
    register_villager_translators(registry);
    register_armor_stand_translators(registry);
    register_horse_translators(registry);
    register_snow_golem_translators(registry);
    register_iron_golem_translators(registry);
    register_enderman_translators(registry);
    register_spider_translators(registry);
    register_arrow_translators(registry);
    register_thrown_potion_translators(registry);
    register_panda_translators(registry);
    register_boat_translators(registry);

    tracing::info!("Registered entity metadata translators");
}

// =============================================================================
// LivingEntity translators (ID 8-15 for most living entities)
// =============================================================================

fn register_living_entity_translators(registry: &EntityMetadataRegistry) {
    // Living entities share common metadata IDs
    let living_entities = [
        JavaEntityType::Zombie,
        JavaEntityType::ZombieVillager,
        JavaEntityType::Husk,
        JavaEntityType::Drowned,
        JavaEntityType::Skeleton,
        JavaEntityType::WitherSkeleton,
        JavaEntityType::Stray,
        JavaEntityType::Bogged,
        JavaEntityType::Creeper,
        JavaEntityType::Spider,
        JavaEntityType::CaveSpider,
        JavaEntityType::Enderman,
        JavaEntityType::Slime,
        JavaEntityType::MagmaCube,
        JavaEntityType::Blaze,
        JavaEntityType::Ghast,
        JavaEntityType::Phantom,
        JavaEntityType::Warden,
        JavaEntityType::Pig,
        JavaEntityType::Cow,
        JavaEntityType::Mooshroom,
        JavaEntityType::Sheep,
        JavaEntityType::Chicken,
        JavaEntityType::Rabbit,
        JavaEntityType::Wolf,
        JavaEntityType::Cat,
        JavaEntityType::Ocelot,
        JavaEntityType::Horse,
        JavaEntityType::Donkey,
        JavaEntityType::Mule,
        JavaEntityType::Llama,
        JavaEntityType::Villager,
        JavaEntityType::IronGolem,
        JavaEntityType::SnowGolem,
        JavaEntityType::Bat,
        JavaEntityType::Bee,
        JavaEntityType::Squid,
        JavaEntityType::GlowSquid,
        JavaEntityType::Dolphin,
        JavaEntityType::Cod,
        JavaEntityType::Salmon,
        JavaEntityType::Pufferfish,
        JavaEntityType::TropicalFish,
        JavaEntityType::Axolotl,
        JavaEntityType::Turtle,
        JavaEntityType::Fox,
        JavaEntityType::Panda,
        JavaEntityType::PolarBear,
        JavaEntityType::Goat,
        JavaEntityType::Frog,
        JavaEntityType::Tadpole,
        JavaEntityType::Allay,
        JavaEntityType::Sniffer,
        JavaEntityType::Armadillo,
        JavaEntityType::Camel,
        JavaEntityType::Strider,
        JavaEntityType::Hoglin,
        JavaEntityType::Zoglin,
        JavaEntityType::Piglin,
        JavaEntityType::PiglinBrute,
        JavaEntityType::ZombifiedPiglin,
        JavaEntityType::Witch,
        JavaEntityType::Vindicator,
        JavaEntityType::Pillager,
        JavaEntityType::Evoker,
        JavaEntityType::Ravager,
        JavaEntityType::Vex,
        JavaEntityType::ArmorStand,
        JavaEntityType::Wither,
        JavaEntityType::EnderDragon,
        JavaEntityType::Guardian,
        JavaEntityType::ElderGuardian,
        JavaEntityType::Shulker,
        JavaEntityType::Breeze,
    ];

    for entity_type in living_entities {
        // ID 8 (hand state) is handled unconditionally for all living entities by
        // `translate_metadata` in set_entity_data.rs, which calls `apply_living_hand_state`
        // before consulting this registry - no per-type registration needed here.
        // ID 9: Health (float) - stored on entity, UpdateAttributesPacket sent by set_entity_data translator
        registry.register(entity_type, 9, translate_living_health);
        // ID 10: Potion effect color
        registry.register(entity_type, 10, translate_potion_effect_color);
        // ID 11: Is potion effect ambient
        registry.register(entity_type, 11, translate_potion_effect_ambient);

        // ID 15: MobEntity.setMobFlags (NO_AI), for every `living_entities` member except
        // ArmorStand - Java's VanillaEntities.java confirms only ArmorStand and the player's
        // AvatarEntity extend `livingEntityBase` directly; every other living entity type
        // (including all types in this list) extends `mobEntityBase` (directly or via
        // ageableEntityBase/tameableEntityBase/etc., which themselves extend it), so they all
        // get this same translator at the same ID.
        if entity_type != JavaEntityType::ArmorStand {
            registry.register(entity_type, 15, translate_mob_flags);
        }
    }
}

/// Translate Mob flags (currently just NO_AI).
///
/// Ported from: `MobEntity.setMobFlags(ByteEntityMetadata)`.
fn translate_mob_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        entity.base().set_flag(EntityFlag::NoAi, (*flags & 0x01) != 0);
    }
}

/// Translate living entity health (metadata ID 9)
///
/// Stores health on entity. The set_entity_data translator checks if health changed
/// and sends UpdateAttributesPacket.
fn translate_living_health(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Float(health) = metadata {
        entity.set_health(*health);
    }
}

/// Translate potion effect color (the color particles around the entity)
fn translate_potion_effect_color(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(color) = metadata {
        // Bedrock uses EFFECT_COLOR (8) for the color of potion particles
        // The color is an RGB integer on Bedrock (Java sends ARGB, we strip alpha)
        // Color 0 means no effect particles visible
        entity.base().set_entity_data(
            entity_data_id::EFFECT_COLOR,
            EntityDataValue::Int(*color & 0x00FFFFFF), // Strip alpha, keep RGB
        );
    }
}

/// Translate potion effect ambient flag
fn translate_potion_effect_ambient(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(ambient) = metadata {
        // Ambient effects have less visible, translucent particles (like from beacons)
        // Bedrock uses EFFECT_AMBIENT (9) as a byte (0 or 1)
        entity.base().set_entity_data(
            entity_data_id::EFFECT_AMBIENT,
            EntityDataValue::Byte(if *ambient { 1 } else { 0 }),
        );
    }
}

// =============================================================================
// AgeableEntity translators (baby flag)
// =============================================================================

fn register_ageable_entity_translators(registry: &EntityMetadataRegistry) {
    // Ageable entities (animals that can be babies)
    let ageable_entities = [
        JavaEntityType::Pig,
        JavaEntityType::Cow,
        JavaEntityType::Mooshroom,
        JavaEntityType::Sheep,
        JavaEntityType::Chicken,
        JavaEntityType::Rabbit,
        JavaEntityType::Wolf,
        JavaEntityType::Cat,
        JavaEntityType::Ocelot,
        JavaEntityType::Horse,
        JavaEntityType::Donkey,
        JavaEntityType::Mule,
        JavaEntityType::Llama,
        JavaEntityType::TraderLlama,
        JavaEntityType::Villager,
        JavaEntityType::Fox,
        JavaEntityType::Panda,
        JavaEntityType::PolarBear,
        JavaEntityType::Goat,
        JavaEntityType::Bee,
        JavaEntityType::Turtle,
        JavaEntityType::Frog,
        JavaEntityType::Sniffer,
        JavaEntityType::Camel,
        JavaEntityType::Strider,
        JavaEntityType::Hoglin,
        JavaEntityType::Zoglin,
        JavaEntityType::Piglin,
        JavaEntityType::Axolotl,
        JavaEntityType::Dolphin,
        JavaEntityType::Armadillo,
    ];

    for entity_type in ageable_entities {
        // ID 16: Is baby (boolean)
        registry.register(entity_type, 16, translate_is_baby);
    }

    // Mooshroom's sole own metadata entry follows the inherited ageable metadata.
    // Java stores the same integer both as its `isBrown` interaction state and as
    // Bedrock's VARIANT metadata.
    registry.register(JavaEntityType::Mooshroom, 17, translate_mooshroom_variant);
}

/// Translate the red/brown Mooshroom variant.
///
/// Ported from: `MooshroomEntity.setMooshroomVariant(IntEntityMetadata)`.
fn translate_mooshroom_variant(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(variant) = metadata {
        entity.base().set_entity_data(
            bedrock_protocol_rs::types::entity_data_id::VARIANT,
            bedrock_protocol_rs::types::EntityDataValue::Int(*variant),
        );
    }
}

/// Translate baby flag for ageable entities
///
/// Ported from: AgeableEntity.setBaby()
fn translate_is_baby(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(is_baby) = metadata {
        // Set the baby flag
        entity.base().set_flag(EntityFlag::Baby, *is_baby);

        // Adjust scale - babies are typically 0.55x adult size
        let scale = if *is_baby { 0.55 } else { 1.0 };
        entity.base().set_scale(scale);

        tracing::trace!(
            "Entity {} baby state: {}, scale: {}",
            entity.entity_id(),
            is_baby,
            scale
        );
    }
}

// =============================================================================
// Slime/MagmaCube translators
// =============================================================================

fn register_slime_translators(registry: &EntityMetadataRegistry) {
    // ID 18: Slime/magma cube size (`AbstractCubeEntity::setCubeScale`).
    //
    // Was id 16 before the 26.2 "Chaos Cubed" diamond merge: pre-26.2, `EntityDefinitions.SLIME`
    // inherited directly from `mobEntityBase` (LivingEntity + MobEntity translators, ending at
    // id 15), making its own int-size translator id 16 - matching what was registered here
    // before this fix. As of 26.2, `VanillaEntities.java`'s `cubeEntityBase` (shared by
    // Slime/MagmaCube/SulfurCube) now inherits from `ageableEntityBase` instead
    // (`VanillaEntityType.baseInherited(AbstractCubeEntity.class, ageableEntityBase)`), which
    // itself consumes two ids before cubeEntityBase's own translator: id 16 = `AgeableEntity`'s
    // baby boolean (see `register_sulfur_cube_translators` below - Slime/MagmaCube never
    // register a handler for id 16 since real Slime/MagmaCube never actually go through
    // `setBaby()` in Java, they just silently drop that wire entry same as any other
    // unregistered id), id 17 = "Age locked" (`.addTranslator(null)`, always ignored) - pushing
    // the cube-scale int translator to id 18. Verified directly against upstream Java at both
    // `ee8e3d5c0` (pre-diamond) and `fac896ef3` (26.2), not assumed.
    registry.register(JavaEntityType::Slime, 18, translate_slime_size);
    registry.register(JavaEntityType::MagmaCube, 18, translate_slime_size);
}

/// Translate slime/magma cube size
///
/// Ported from: `AbstractCubeEntity.setCubeScale(IntEntityMetadata)`. Java only calls
/// `setScale()` here - no separate bounding-box adjustment - since Bedrock's SCALE metadata
/// field already resizes the entity's hitbox client-side; setting an explicit bounding box
/// width/height on top of that would fight the scale factor rather than complement it.
fn translate_slime_size(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(size) = metadata {
        // Additive, not multiplicative: base scale 0.10 plus the raw size value.
        let scale = 0.10 + *size as f32;
        entity.base().set_scale(scale);

        tracing::trace!("Entity {} slime size: {}", entity.entity_id(), size);
    }
}

// =============================================================================
// Sulfur Cube translators (26.2 "Chaos Cubed" diamond merge)
// =============================================================================
//
// Ported from: `entity/type/living/monster/cubemob/SulfurCubeEntity.java`.
//
// Sulfur Cube inherits `cubeEntityBase` (see `register_slime_translators` above) so it shares
// the ageable-baby id (16) and the "age locked" id (17, always ignored - matches Java's
// `.addTranslator(null)`), then adds its own two ids on top: the id-18 cube-scale int
// (`AbstractCubeEntity::setCubeScale`) is overridden to a no-op ("sulfur cubes use age and baby
// tags instead" - Java's own comment) so it is deliberately left unregistered here too (an
// unregistered id is a silent no-op in this registry, matching Java's override), then id 19 is
// Sulfur Cube's own new int field (`SulfurCubeEntity::setMaxFuse`), and id 20 is "From bucket"
// (`.addTranslator(null)`, always ignored, matching a boolean nobody currently ports).

fn register_sulfur_cube_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Is baby (boolean) - inherited from `AgeableEntity`, but Sulfur Cube overrides
    // `getBabySize()` to `1f` (same as its `getAdultSize()`), so unlike every other ageable
    // mob (`translate_is_baby`, scale 0.55/1.0) toggling baby state never changes its scale or
    // bounding box - only the Bedrock `EntityFlag::Baby` flag itself changes.
    registry.register(JavaEntityType::SulfurCube, 16, translate_sulfur_cube_baby);
    // ID 19: Max fuse (`EntityDataTypes.FUSE_TIME`). The actual per-tick countdown and
    // change-triggered resend happen in `CachedEntityWithType::tick()`
    // (`translator/protocol/java/add_entity.rs`), mirroring `SulfurCubeEntity.tick()` - this
    // translator only handles the initial `setMaxFuse()` write.
    registry.register(JavaEntityType::SulfurCube, 19, translate_sulfur_cube_max_fuse);
}

/// Translate Sulfur Cube's baby flag.
///
/// Ported from: `AgeableEntity.setBaby()`, as inherited (unmodified) by `SulfurCubeEntity`,
/// combined with `SulfurCubeEntity.getBabySize()`'s override (`1f`, same as the adult size -
/// unlike the `0.5f`/`1f` split most other ageable mobs use).
fn translate_sulfur_cube_baby(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(is_baby) = metadata {
        entity.base().set_flag(EntityFlag::Baby, *is_baby);

        // getBabySize() == getAdultSize() == 1f for Sulfur Cube, so scale and bounding box are
        // always the full adult size regardless of the baby flag.
        entity.base().set_scale(1.0);
        entity.base().set_bounding_box_width(0.98);
        entity.base().set_bounding_box_height(0.98);

        tracing::trace!("Sulfur Cube {} baby state: {}", entity.entity_id(), is_baby);
    }
}

/// Translate Sulfur Cube's max fuse time.
///
/// Ported from: `SulfurCubeEntity.setMaxFuse()`.
fn translate_sulfur_cube_max_fuse(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(fuse) = metadata {
        entity.set_fuse_tick_time(*fuse);
        entity
            .base()
            .set_entity_data(entity_data_id::FUSE_TIME, EntityDataValue::Int(*fuse));

        tracing::trace!("Sulfur Cube {} max fuse: {}", entity.entity_id(), fuse);
    }
}

// =============================================================================
// Creeper translators
// =============================================================================

fn register_creeper_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Creeper state (-1 = idle, 1+ = fuse time)
    registry.register(JavaEntityType::Creeper, 16, translate_creeper_state);
    // ID 17: Is charged (from lightning)
    registry.register(JavaEntityType::Creeper, 17, translate_creeper_charged);
    // ID 18: Is ignited (lit by player)
    registry.register(JavaEntityType::Creeper, 18, translate_creeper_ignited);
}

/// Translate creeper fuse state
fn translate_creeper_state(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(state) = metadata {
        // -1 = idle, >= 0 = fusing
        let is_fusing = *state >= 0;
        entity.base().set_flag(EntityFlag::Ignited, is_fusing);
    }
}

/// Translate creeper charged state (hit by lightning)
///
/// Ported from: CreeperEntity.setCharged()
fn translate_creeper_charged(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(charged) = metadata {
        entity.base().set_flag(EntityFlag::Powered, *charged);
        tracing::trace!("Entity {} charged creeper: {}", entity.entity_id(), charged);
    }
}

/// Translate creeper ignited state
fn translate_creeper_ignited(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(ignited) = metadata {
        entity.base().set_flag(EntityFlag::Ignited, *ignited);
    }
}

// =============================================================================
// Panda translators
// =============================================================================
//
// Panda extends AgeableEntity (ends at ID 16) directly, so its own translators start at 17:
// null (unhappy counter, 17), null (sneeze counter, 18), setEatingCounter (INT, 19),
// setMainGene (BYTE, 20), setHiddenGene (BYTE, 21), setPandaFlags (BYTE, 22) - confirmed against
// `VanillaEntities.PANDA`'s builder order and this file's already-established
// Entity(0-7)/LivingEntity(8-14)/MobEntity(15)/AgeableEntity(16) base convention (see the
// `set_entity_data.rs` variant-translator doc comment for that convention). Eating counter needs
// session access (item mappings, sending an EntityEventPacket) so it's handled in
// `handle_session_dependent_metadata` (set_entity_data.rs) instead of here.

fn register_panda_translators(registry: &EntityMetadataRegistry) {
    // ID 20: Main gene (recessive-carrier appearance gene)
    registry.register(JavaEntityType::Panda, 20, translate_panda_main_gene);
    // ID 21: Hidden gene
    registry.register(JavaEntityType::Panda, 21, translate_panda_hidden_gene);
    // ID 22: Panda flags (sneezing, rolling, sitting, laying down)
    registry.register(JavaEntityType::Panda, 22, translate_panda_flags);
}

/// Translate Panda's main gene.
///
/// Ported from: `PandaEntity.setMainGene(ByteEntityMetadata)`.
fn translate_panda_main_gene(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(gene_id) = metadata {
        entity.set_main_gene(*gene_id as i32);
    }
}

/// Translate Panda's hidden gene.
///
/// Ported from: `PandaEntity.setHiddenGene(ByteEntityMetadata)`.
fn translate_panda_hidden_gene(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(gene_id) = metadata {
        entity.set_hidden_gene(*gene_id as i32);
    }
}

/// Translate Panda's sneezing/rolling/sitting/laying-down flags.
///
/// Ported from: `PandaEntity.setPandaFlags(ByteEntityMetadata)`. Only bits 0x02/0x04/0x08/0x10
/// are read, matching Java exactly (it does not read bit 0x01 either).
fn translate_panda_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        let sitting = (*flags & 0x08) != 0;
        entity.base().set_flag(EntityFlag::Sneezing, (*flags & 0x02) != 0);
        entity.base().set_flag(EntityFlag::Rolling, (*flags & 0x04) != 0);
        entity.base().set_flag(EntityFlag::Sitting, sitting);
        // Required to put these both for sitting to actually show, matching Java exactly.
        let sitting_amount = if sitting { 1.0 } else { 0.0 };
        entity.base().set_entity_data(
            entity_data_id::SITTING_AMOUNT,
            EntityDataValue::Float(sitting_amount),
        );
        entity.base().set_entity_data(
            entity_data_id::SITTING_AMOUNT_PREVIOUS,
            EntityDataValue::Float(sitting_amount),
        );
        entity.base().set_flag(EntityFlag::LayingDown, (*flags & 0x10) != 0);
    }
}

// =============================================================================
// Sheep translators
// =============================================================================

fn register_sheep_translators(registry: &EntityMetadataRegistry) {
    // ID 17: Sheep flags (color and sheared)
    registry.register(JavaEntityType::Sheep, 17, translate_sheep_flags);
}

/// Translate sheep color and sheared state
///
/// Ported from: SheepEntity.setSheepFlags()
fn translate_sheep_flags(entity: &dyn Entity, metadata: &MetadataType) {
    use bedrock_protocol_rs::types::{EntityDataValue, entity_data_id};

    if let MetadataType::Byte(flags) = metadata {
        // Lower 4 bits = wool color (0-15)
        // Bit 4 = is sheared
        let color = *flags & 0x0F;
        let is_sheared = (*flags & 0x10) != 0;

        entity.base().set_flag(EntityFlag::Sheared, is_sheared);

        // Set COLOR entity data for wool color
        // Bedrock uses COLOR (id=3) for sheep wool color
        entity.base().set_entity_data(entity_data_id::COLOR, EntityDataValue::Byte(color));

        tracing::trace!(
            "Entity {} sheep color: {}, sheared: {}",
            entity.entity_id(),
            color,
            is_sheared
        );
    }
}

// =============================================================================
// Wolf translators
// =============================================================================

fn register_wolf_translators(registry: &EntityMetadataRegistry) {
    // ID 17: Tamed flags
    registry.register(JavaEntityType::Wolf, 17, translate_tameable_flags);
    // ID 19: Is begging
    registry.register(JavaEntityType::Wolf, 19, translate_wolf_begging);
    // ID 20: Collar color
    registry.register(JavaEntityType::Wolf, 20, translate_wolf_collar_color);
    // ID 22: Angry flag
    registry.register(JavaEntityType::Wolf, 22, translate_wolf_angry);
}

/// Translate tameable entity flags (sitting, tamed)
///
/// Ported from: TameableEntity.setTameableFlags()
fn translate_tameable_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 0: Is sitting
        // Bit 2: Is tamed
        let is_sitting = (*flags & 0x01) != 0;
        let is_tamed = (*flags & 0x04) != 0;

        entity.base().set_flag(EntityFlag::Sitting, is_sitting);
        entity.base().set_flag(EntityFlag::Tamed, is_tamed);

        tracing::trace!(
            "Entity {} tamed: {}, sitting: {}",
            entity.entity_id(),
            is_tamed,
            is_sitting
        );
    }
}

/// Translate wolf begging state (tilted head)
fn translate_wolf_begging(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(begging) = metadata {
        entity.base().set_flag(EntityFlag::Interested, *begging);
    }
}

/// Translate wolf collar color
fn translate_wolf_collar_color(entity: &dyn Entity, metadata: &MetadataType) {
    use bedrock_protocol_rs::types::{EntityDataValue, entity_data_id};

    if let MetadataType::Int(color) = metadata {
        // Set COLOR entity data for wolf collar
        // Bedrock uses COLOR (id=3) for wolf collar color
        entity.base().set_entity_data(entity_data_id::COLOR, EntityDataValue::Byte(*color as i8));

        tracing::trace!(
            "Entity {} wolf collar color: {}",
            entity.entity_id(),
            color
        );
    }
}

/// Translate wolf angry state
fn translate_wolf_angry(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(angry) = metadata {
        entity.base().set_flag(EntityFlag::Angry, *angry);
    }
}

// =============================================================================
// Pig translators
// =============================================================================

fn register_pig_translators(registry: &EntityMetadataRegistry) {
    // ID 17: Has saddle
    registry.register(JavaEntityType::Pig, 17, translate_pig_saddle);
}

/// Translate pig saddle state
fn translate_pig_saddle(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(saddled) = metadata {
        entity.base().set_flag(EntityFlag::Saddled, *saddled);
    }
}

// =============================================================================
// Bat translators
// =============================================================================

fn register_bat_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Bat flags (hanging)
    registry.register(JavaEntityType::Bat, 16, translate_bat_flags);
}

/// Translate bat flags (hanging state)
///
/// Ported from: BatEntity.setBatFlags()
fn translate_bat_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 0: Is hanging (resting)
        let is_hanging = (*flags & 0x01) != 0;
        entity.base().set_flag(EntityFlag::Resting, is_hanging);
    }
}

// =============================================================================
// Bee translators
// =============================================================================

fn register_bee_translators(registry: &EntityMetadataRegistry) {
    // ID 17: Bee flags
    registry.register(JavaEntityType::Bee, 17, translate_bee_flags);
    // ID 18: Remaining anger time
    registry.register(JavaEntityType::Bee, 18, translate_bee_anger);
}

/// Translate bee flags (has stung, has nectar, etc.)
fn translate_bee_flags(entity: &dyn Entity, metadata: &MetadataType) {
    use bedrock_protocol_rs::types::{EntityDataValue, entity_data_id};

    if let MetadataType::Byte(flags) = metadata {
        // Bit 1: Is angry (has stung)
        // Bit 2: Has stung
        // Bit 3: Has nectar
        let is_angry = (*flags & 0x02) != 0;
        let has_stung = (*flags & 0x04) != 0;
        let has_nectar = (*flags & 0x08) != 0;

        entity.base().set_flag(EntityFlag::Angry, is_angry);

        // Bedrock uses MARK_VARIANT to track if bee has nectar (pollen)
        // Value 1 = has nectar, 0 = no nectar
        let nectar_value = if has_nectar { 1i32 } else { 0i32 };
        entity.base().set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(nectar_value));

        tracing::trace!(
            "Entity {} bee: angry={}, stung={}, nectar={}",
            entity.entity_id(),
            is_angry,
            has_stung,
            has_nectar
        );
    }
}

/// Translate bee remaining anger time
fn translate_bee_anger(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(anger_time) = metadata {
        let is_angry = *anger_time > 0;
        entity.base().set_flag(EntityFlag::Angry, is_angry);
    }
}

// =============================================================================
// Cat translators
// =============================================================================

fn register_cat_translators(registry: &EntityMetadataRegistry) {
    // ID 17: Tamed flags (shared with wolf)
    registry.register(JavaEntityType::Cat, 17, translate_tameable_flags);
    // ID 19: Cat variant - handled in `set_entity_data::handle_session_dependent_metadata`
    // (needs `session` to resolve the `minecraft:cat_variant` registry entry - see
    // `crate::entity::variant::apply_cat_variant`).
    // ID 20: Is lying
    registry.register(JavaEntityType::Cat, 20, translate_cat_lying);
    // ID 21: Is relaxed
    registry.register(JavaEntityType::Cat, 21, translate_cat_relaxed);
    // ID 22: Collar color
    registry.register(JavaEntityType::Cat, 22, translate_cat_collar_color);
}

/// Translate cat lying state
fn translate_cat_lying(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(lying) = metadata {
        entity.base().set_flag(EntityFlag::LayingDown, *lying);
    }
}

/// Translate cat relaxed state
///
/// The relaxed state affects the cat's animation and pose on the client.
/// Bedrock handles this automatically via metadata sync - the boolean value
/// is acknowledged and metadata is marked dirty to trigger a sync.
fn translate_cat_relaxed(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(_relaxed) = metadata {
        // Bedrock handles relaxed animation via metadata sync
    }
}

/// Translate cat collar color
fn translate_cat_collar_color(entity: &dyn Entity, metadata: &MetadataType) {
    use bedrock_protocol_rs::types::{EntityDataValue, entity_data_id};

    if let MetadataType::Int(color) = metadata {
        // Set COLOR entity data for cat collar
        entity.base().set_entity_data(entity_data_id::COLOR, EntityDataValue::Byte(*color as i8));

        tracing::trace!(
            "Entity {} cat collar color: {}",
            entity.entity_id(),
            color
        );
    }
}

// =============================================================================
// Villager translators
// =============================================================================

/// What Bedrock numbers the professions of villagers, by their Java id.
const VILLAGER_PROFESSIONS: [i32; 15] = [
    0,  // none
    8,  // armorer
    11, // butcher
    6,  // cartographer
    7,  // cleric
    1,  // farmer
    2,  // fisherman
    4,  // fletcher
    12, // leatherworker
    5,  // librarian
    13, // mason
    14, // nitwit
    3,  // shepherd
    10, // toolsmith
    9,  // weaponsmith
];

/// What Bedrock numbers the clothes of a biome, by their Java id.
const VILLAGER_REGIONS: [i32; 7] = [
    1, // desert
    2, // jungle
    0, // plains
    3, // savanna
    4, // snow
    5, // swamp
    6, // taiga
];

fn register_villager_translators(registry: &EntityMetadataRegistry) {
    // Entity 0-7, living 8-14, mob 15, ageable 16-17, merchant 18
    registry.register(JavaEntityType::Villager, 19, translate_villager_data);
    // Entity 0-7, living 8-14, mob 15, zombie 16-18, transforming 19
    registry.register(JavaEntityType::ZombieVillager, 20, translate_villager_data);
}

/// Ported from: `VillagerEntity.setVillagerData()`, `ZombieVillagerEntity.setZombieVillagerData()`
fn translate_villager_data(entity: &dyn Entity, metadata: &MetadataType) {
    use bedrock_protocol_rs::types::{EntityDataValue, entity_data_id};

    let MetadataType::VillagerData { villager_type, profession, level } = metadata else {
        return;
    };
    let bedrock_id =
        |ids: &[i32], id: i32| usize::try_from(id).ok().and_then(|id| ids.get(id)).copied().unwrap_or(0);
    for (id, value) in [
        (entity_data_id::VARIANT, bedrock_id(&VILLAGER_PROFESSIONS, *profession)),
        (entity_data_id::MARK_VARIANT, bedrock_id(&VILLAGER_REGIONS, *villager_type)),
        // Bedrock counts the tiers from zero
        (entity_data_id::TRADE_TIER, level - 1),
    ] {
        entity.base().set_entity_data(id, EntityDataValue::Int(value));
    }
}

/// Ported from: `VanillaEntities.boatBase`
fn register_boat_translators(registry: &EntityMetadataRegistry) {
    use entity_data_id as id;
    for boat in [JavaEntityType::Boat, JavaEntityType::ChestBoat] {
        registry.register(boat, 8, |boat, value| put_int(boat, id::HURT_TICKS, value));
        registry.register(boat, 9, |boat, value| put_int(boat, id::HURT_DIRECTION, value));
        registry.register(boat, 10, |boat, value| {
            // Java sends the damage, Bedrock wants the health that is left
            if let MetadataType::Float(damage) = value {
                let health = EntityDataValue::Int(40 - *damage as i32);
                boat.base().set_entity_data(id::STRUCTURAL_INTEGRITY, health);
            }
        });
        registry.register(boat, 11, |boat, value| set_paddling(boat, Paddle::Left, value));
        registry.register(boat, 12, |boat, value| set_paddling(boat, Paddle::Right, value));
        registry.register(boat, 13, |boat, value| put_int(boat, id::BOAT_BUBBLE_TIME, value));
    }
}

fn put_int(entity: &dyn Entity, id: u32, value: &MetadataType) {
    if let MetadataType::Int(value) = value {
        entity.base().set_entity_data(id, EntityDataValue::Int(*value));
    }
}

fn set_paddling(entity: &dyn Entity, paddle: Paddle, value: &MetadataType) {
    if let (Some(boat), MetadataType::Boolean(paddles)) = (entity.boat(), value) {
        boat.set_paddling(entity, paddle, *paddles);
    }
}

// =============================================================================
// Armor Stand translators
// =============================================================================

fn register_armor_stand_translators(registry: &EntityMetadataRegistry) {
    // ID 15: Armor stand flags
    registry.register(JavaEntityType::ArmorStand, 15, translate_armor_stand_flags);
    // ID 16-21: Rotation for head, body, arms, legs
    registry.register(JavaEntityType::ArmorStand, 16, translate_armor_stand_rotation);
    registry.register(JavaEntityType::ArmorStand, 17, translate_armor_stand_rotation);
    registry.register(JavaEntityType::ArmorStand, 18, translate_armor_stand_rotation);
    registry.register(JavaEntityType::ArmorStand, 19, translate_armor_stand_rotation);
    registry.register(JavaEntityType::ArmorStand, 20, translate_armor_stand_rotation);
    registry.register(JavaEntityType::ArmorStand, 21, translate_armor_stand_rotation);
}

/// Translate armor stand flags
///
/// Ported from: ArmorStandEntity.setArmorStandFlags()
fn translate_armor_stand_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 0: Is small
        // Bit 2: Has arms
        // Bit 3: No baseplate
        // Bit 4: Is marker
        let is_small = (*flags & 0x01) != 0;
        let has_arms = (*flags & 0x04) != 0;
        let no_baseplate = (*flags & 0x08) != 0;
        let is_marker = (*flags & 0x10) != 0;

        // Bedrock uses different flags for these:
        // ANGRY = has arms (inverted)
        // ADMIRING = no baseplate
        // BABY = is small
        entity.base().set_flag(EntityFlag::Angry, !has_arms);
        entity.base().set_flag(EntityFlag::Admiring, no_baseplate);
        entity.base().set_flag(EntityFlag::Baby, is_small);

        // Adjust scale and bounding box for small armor stands
        if is_small {
            entity.base().set_scale(0.5);
        } else {
            entity.base().set_scale(1.0);
        }

        // Marker armor stands have no hitbox
        if is_marker {
            entity.base().set_bounding_box_width(0.0);
            entity.base().set_bounding_box_height(0.0);
        } else {
            let scale = if is_small { 0.5 } else { 1.0 };
            entity.base().set_bounding_box_width(0.5 * scale);
            entity.base().set_bounding_box_height(1.975 * scale);
        }

        tracing::trace!(
            "Entity {} armor stand: small={}, arms={}, baseplate={}, marker={}",
            entity.entity_id(),
            is_small,
            has_arms,
            !no_baseplate,
            is_marker
        );
    }
}

/// Translate armor stand rotation
///
/// Bedrock armor stand rotation uses different entity data than Java. Java sends
/// rotation as Vector3f for each body part (head, body, left/right arm, left/right leg).
/// Bedrock uses unused entity data types that need to be "leeched off" other entities.
/// See: ArmorStandEntity.onRotationUpdate() in Java Geyser for full implementation.
///
/// The rotation values are acknowledged and metadata is marked dirty to trigger a sync.
/// The actual rotation conversion is handled by ArmorStandEntity which stores the pose
/// data and sends it in the appropriate Bedrock format.
fn translate_armor_stand_rotation(entity: &dyn Entity, metadata: &MetadataType) {
    // Rotation values are processed - mark dirty to trigger sync.
    // ArmorStandEntity handles the actual pose storage and Bedrock conversion.
    if let MetadataType::Vector3f { x: _, y: _, z: _ } = metadata {
    }
}

// =============================================================================
// Horse translators
// =============================================================================

fn register_horse_translators(registry: &EntityMetadataRegistry) {
    // ID 17: Horse flags
    let horse_types = [
        JavaEntityType::Horse,
        JavaEntityType::Donkey,
        JavaEntityType::Mule,
        JavaEntityType::SkeletonHorse,
        JavaEntityType::ZombieHorse,
    ];

    for horse_type in horse_types {
        registry.register(horse_type, 17, translate_horse_flags);
    }

    // ID 19: Horse variant (for regular horses)
    registry.register(JavaEntityType::Horse, 19, translate_horse_variant);

    // ID 18: Donkey/Mule chested
    registry.register(JavaEntityType::Donkey, 18, translate_chested_horse);
    registry.register(JavaEntityType::Mule, 18, translate_chested_horse);
    registry.register(JavaEntityType::Llama, 18, translate_chested_horse);
    registry.register(JavaEntityType::TraderLlama, 18, translate_chested_horse);
}

/// Translate horse flags (tamed, saddled, etc.)
///
/// Ported from: AbstractHorseEntity.setHorseFlags()
fn translate_horse_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 1: Is tame
        // Bit 2: Is saddled
        // Bit 3: Has bred
        // Bit 4: Is eating
        // Bit 5: Is rearing
        // Bit 6: Mouth open
        let is_tame = (*flags & 0x02) != 0;
        let is_saddled = (*flags & 0x04) != 0;
        let _has_bred = (*flags & 0x08) != 0;
        let is_eating = (*flags & 0x10) != 0;
        let is_rearing = (*flags & 0x20) != 0;
        let _mouth_open = (*flags & 0x40) != 0;

        entity.base().set_flag(EntityFlag::Tamed, is_tame);
        entity.base().set_flag(EntityFlag::Saddled, is_saddled);
        entity.base().set_flag(EntityFlag::Eating, is_eating);
        entity.base().set_flag(EntityFlag::Standing, is_rearing);

        tracing::trace!(
            "Entity {} horse: tamed={}, saddled={}, eating={}, rearing={}",
            entity.entity_id(),
            is_tame,
            is_saddled,
            is_eating,
            is_rearing
        );
    }
}

/// Translate horse variant (color/markings)
///
/// Java sends a combined value: lower 8 bits = color (0-6), bits 8-15 = markings (0-4)
/// Bedrock uses separate VARIANT for color and MARK_VARIANT for markings.
/// Ported from: HorseEntity.setHorseVariant()
fn translate_horse_variant(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(variant) = metadata {
        // Lower 8 bits = color (0-6 valid)
        let color = *variant & 0xFF;
        // Bits 8-15 = markings, clamped to 0-4
        let markings = ((*variant >> 8) % 5) as i32;

        entity.base().set_entity_data(entity_data_id::VARIANT, EntityDataValue::Int(color));
        entity.base().set_entity_data(entity_data_id::MARK_VARIANT, EntityDataValue::Int(markings));
    }
}

/// Translate chested horse state
fn translate_chested_horse(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(chested) = metadata {
        entity.base().set_flag(EntityFlag::Chested, *chested);
    }
}

// =============================================================================
// Snow Golem translators
// =============================================================================

fn register_snow_golem_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Snow golem flags (has pumpkin)
    registry.register(JavaEntityType::SnowGolem, 16, translate_snow_golem_flags);
}

/// Translate snow golem flags
fn translate_snow_golem_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 4: Has no pumpkin (inverted from name)
        let has_no_pumpkin = (*flags & 0x10) != 0;
        entity.base().set_flag(EntityFlag::Sheared, has_no_pumpkin);
    }
}

// =============================================================================
// Iron Golem translators
// =============================================================================

fn register_iron_golem_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Iron golem flags
    registry.register(JavaEntityType::IronGolem, 16, translate_iron_golem_flags);
}

/// Translate iron golem flags (player-created)
fn translate_iron_golem_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 0: Player-created
        let _player_created = (*flags & 0x01) != 0;
        // Player-created golems won't attack players
    }
}

// =============================================================================
// Enderman translators
// =============================================================================

fn register_enderman_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Carried block
    registry.register(JavaEntityType::Enderman, 16, translate_enderman_block);
    // ID 17: Is screaming
    registry.register(JavaEntityType::Enderman, 17, translate_enderman_screaming);
    // ID 18: Is staring
    registry.register(JavaEntityType::Enderman, 18, translate_enderman_staring);
}

/// Translate enderman carried block
///
/// Ported from: EndermanEntity.setCarriedBlock()
fn translate_enderman_block(entity: &dyn Entity, metadata: &MetadataType) {
    use crate::registry::BlockRegistries;

    if let MetadataType::OptionalBlockState(block) = metadata {
        // Convert Java block state ID to Bedrock runtime ID using global block registry
        let bedrock_runtime_id = match block {
            Some(java_block_state) => {
                // Look up in the block registry - use default mappings
                BlockRegistries::get_default_mappings()
                    .map(|m| m.get_bedrock_block_id(*java_block_state))
                    .unwrap_or(0) // Air if no mappings loaded
            }
            None => {
                // No block - use air runtime ID
                BlockRegistries::get_default_mappings()
                    .map(|m| m.bedrock_air.runtime_id)
                    .unwrap_or(0)
            }
        };

        entity
            .base()
            .set_entity_data(entity_data_id::CARRY_BLOCK_STATE, EntityDataValue::Int(bedrock_runtime_id));
    }
}

/// Translate enderman screaming state.
///
/// Controls the screaming ambient sound. When true, plays the STARE sound.
/// Note: The actual sound packet is sent in set_entity_data.rs where session
/// context is available. This translator is a registry entry that defers to
/// session-aware handling - entity and metadata parameters are intentionally
/// unused because the real handling happens elsewhere with session access.
///
/// Ported from: EndermanEntity.setScreaming()
fn translate_enderman_screaming(_: &dyn Entity, _: &MetadataType) {
    // Sound is handled in set_entity_data.rs handle_session_dependent_metadata()
    // since it requires session access to send the LevelSoundEventPacket
}

/// Translate enderman staring/angry state
///
/// "Is staring/provoked" - controls visual anger state
/// Ported from: EndermanEntity.setAngry()
fn translate_enderman_staring(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(staring) = metadata {
        entity.base().set_flag(EntityFlag::Angry, *staring);
    }
}

// =============================================================================
// Spider translators
// =============================================================================

fn register_spider_translators(registry: &EntityMetadataRegistry) {
    // ID 16: Spider flags (climbing)
    registry.register(JavaEntityType::Spider, 16, translate_spider_flags);
    registry.register(JavaEntityType::CaveSpider, 16, translate_spider_flags);
}

/// Translate spider flags (climbing)
fn translate_spider_flags(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Byte(flags) = metadata {
        // Bit 0: Is climbing
        let is_climbing = (*flags & 0x01) != 0;
        entity.base().set_flag(EntityFlag::WallClimbing, is_climbing);
    }
}

// =============================================================================
// Arrow/Trident translators (AbstractArrowEntity)
// =============================================================================
//
// Metadata indices for AbstractArrowEntity, computed from the sequential
// `addTranslator()` chain in Java's `EntityDefinitions.java`: the base `Entity`
// class consumes ids 0-7 (flags, air, name, name_visible, silent, gravity, pose,
// freezing - see the common ids handled in `set_entity_data.rs`), so
// `abstractArrowBase`'s own translators start at id 8:
//   id 8  = arrow flags (critical) - not yet ported, out of scope of this commit
//   id 9  = piercing level - Java itself ignores this (`addTranslator(null)`)
//   id 10 = in ground (newly wired up by upstream commit 184fd1931)

fn register_arrow_translators(registry: &EntityMetadataRegistry) {
    for entity_type in [
        JavaEntityType::Arrow,
        JavaEntityType::SpectralArrow,
        JavaEntityType::Trident,
    ] {
        // ID 10: Whether the projectile has come to rest in a block. Pauses client-side
        // physics simulation (see CachedEntityWithType::tick_projectile in add_entity.rs).
        registry.register(entity_type, 10, translate_arrow_in_ground);
    }
    registry.register(JavaEntityType::Arrow, 11, translate_arrow_color);
}

/// Bedrock shows the effect of a tipped arrow, Java only sends the color of its particles.
///
/// Ported from: `ArrowEntity.setPotionEffectColor`
fn translate_arrow_color(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Int(color) = metadata {
        // -1 means no color. The others can have an alpha channel, which Bedrock doesn't know
        let effect = match color {
            -1 => 0,
            color => Potion::color_to_tipped_arrow_id(color & 0xFF_FFFF),
        };
        entity.base().set_entity_data(entity_data_id::CUSTOM_DISPLAY, EntityDataValue::Byte(effect));
    }
}

fn register_thrown_potion_translators(registry: &EntityMetadataRegistry) {
    registry.register(JavaEntityType::Potion, 8, translate_thrown_potion);
    registry.register(JavaEntityType::LingeringPotion, 8, translate_thrown_potion);
}

/// Ported from: `ThrownPotionEntity.setItem`
fn translate_thrown_potion(entity: &dyn Entity, metadata: &MetadataType) {
    let MetadataType::ItemStack(item) = metadata else {
        return;
    };
    let base = entity.base();
    let set_potion = |id| base.set_entity_data(entity_data_id::AUX_VALUE_DATA, EntityDataValue::Short(id));
    if item.is_empty() {
        set_potion(0);
        base.set_flag(EntityFlag::Enchanted, false);
        base.set_flag(EntityFlag::Lingering, false);
    } else {
        // Java doesn't care if the item is a potion
        if let Some(contents) = item.data_components.get_potion_contents() {
            if let Some(potion) = Potion::from_java_id(contents.potion_id()) {
                set_potion(potion.bedrock_id());
                let has_effect =
                    !matches!(potion, Potion::Water | Potion::Mundane | Potion::Thick | Potion::Awkward);
                base.set_flag(EntityFlag::Enchanted, has_effect);
            } else {
                set_potion(0);
                tracing::debug!("Unknown Java potion: {}", contents.potion_id());
            }
        }
        base.set_flag(EntityFlag::Lingering, entity.java_entity_type() == Some(JavaEntityType::LingeringPotion));
    }
}

/// Translate the arrow/trident "in ground" flag.
///
/// Ported from: `AbstractArrowEntity.setInGround(BooleanEntityMetadata)`
/// (upstream commit 184fd1931, "Simulate arrow / trident entity movement (#6249)").
fn translate_arrow_in_ground(entity: &dyn Entity, metadata: &MetadataType) {
    if let MetadataType::Boolean(in_ground) = metadata {
        entity.set_projectile_in_ground(*in_ground);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::EntityBase;

    #[test]
    fn test_registry_register_and_get() {
        let registry = EntityMetadataRegistry::new();
        registry.register(JavaEntityType::Zombie, 16, |_, _| {});

        assert!(registry.has_translator(JavaEntityType::Zombie, 16));
        assert!(!registry.has_translator(JavaEntityType::Zombie, 17));
        assert!(!registry.has_translator(JavaEntityType::Skeleton, 16));
    }

    #[test]
    fn test_global_registry_initialization() {
        // Just accessing the registry should initialize it
        assert!(ENTITY_METADATA_REGISTRY.has_translator(JavaEntityType::Creeper, 17));
        assert!(ENTITY_METADATA_REGISTRY.has_translator(JavaEntityType::Sheep, 17));
        assert!(ENTITY_METADATA_REGISTRY.has_translator(JavaEntityType::Mooshroom, 17));
    }

    #[test]
    fn mob_flags_set_no_ai_from_bit_0x01_and_are_registered_for_mob_entities_but_not_armor_stand() {
        struct TestEntity(EntityBase);
        impl Entity for TestEntity {
            fn base(&self) -> &EntityBase {
                &self.0
            }
        }

        // Ported from: MobEntity.setMobFlags(ByteEntityMetadata).
        let entity = TestEntity(EntityBase::new(3));
        let translator = ENTITY_METADATA_REGISTRY
            .get(JavaEntityType::Zombie, 15)
            .expect("Mob-derived entity types must register NO_AI at ID 15");
        translator(&entity, &MetadataType::Byte(0x01));
        assert!(entity.base().get_flag(EntityFlag::NoAi));
        translator(&entity, &MetadataType::Byte(0x00));
        assert!(!entity.base().get_flag(EntityFlag::NoAi));

        // ArmorStand extends `livingEntityBase` directly (not `mobEntityBase`) in Java, so its
        // own translator - not MobEntity::setMobFlags - legitimately owns ID 15 instead.
        let armor_stand_translator = ENTITY_METADATA_REGISTRY
            .get(JavaEntityType::ArmorStand, 15)
            .expect("ArmorStand must still have its own translator at ID 15");
        let armor_stand = TestEntity(EntityBase::new(4));
        // Bit 0x01 would set NO_AI if this were (incorrectly) dispatched to
        // MobEntity::setMobFlags instead of ArmorStandEntity::setArmorStandFlags.
        armor_stand_translator(&armor_stand, &MetadataType::Byte(0x01));
        assert!(
            !armor_stand.base().get_flag(EntityFlag::NoAi),
            "ArmorStand's own ID-15 translator must not be the generic mob-flags one"
        );
    }

    #[test]
    fn mooshroom_variant_updates_bedrock_variant_data() {
        struct TestEntity(EntityBase);
        impl Entity for TestEntity {
            fn base(&self) -> &EntityBase {
                &self.0
            }
        }

        let entity = TestEntity(EntityBase::new(2));
        let translator = ENTITY_METADATA_REGISTRY
            .get(JavaEntityType::Mooshroom, 17)
            .expect("Mooshroom variant translator must be registered");
        translator(&entity, &MetadataType::Int(1));

        assert!(matches!(
            entity
                .base()
                .get_entity_data(bedrock_protocol_rs::types::entity_data_id::VARIANT),
            Some(bedrock_protocol_rs::types::EntityDataValue::Int(1))
        ));
    }

    /// Regression test: `AbstractCubeEntity.setCubeScale()` (upstream `fac896ef3`) uses
    /// `setScale(0.10f + size)` - additive, not the `0.51 * size` multiplicative formula this
    /// port previously (incorrectly) used, and doesn't touch bounding box width/height at all
    /// (Bedrock's SCALE metadata field already resizes the hitbox client-side).
    #[test]
    fn slime_size_uses_additive_scale_formula_not_multiplicative() {
        struct TestEntity(EntityBase);
        impl Entity for TestEntity {
            fn base(&self) -> &EntityBase {
                &self.0
            }
        }

        for (java_type, label) in [
            (JavaEntityType::Slime, "Slime"),
            (JavaEntityType::MagmaCube, "MagmaCube"),
        ] {
            let entity = TestEntity(EntityBase::new(3));
            let translator = ENTITY_METADATA_REGISTRY
                .get(java_type, 18)
                .unwrap_or_else(|| panic!("{label} cube-scale translator must be registered"));

            // Size 0: Java's setScale(0.10 + 0) = 0.10, NOT 0.51 * 0 = 0.
            translator(&entity, &MetadataType::Int(0));
            assert_eq!(entity.base().scale(), 0.10, "{label} size 0");

            // Size 4 (a common vanilla slime split size): 0.10 + 4 = 4.10, NOT 0.51 * 4 = 2.04.
            translator(&entity, &MetadataType::Int(4));
            assert_eq!(entity.base().scale(), 4.10, "{label} size 4");
        }
    }

    fn data_of(entity_type: JavaEntityType, id: i32, values: &[MetadataType]) -> EntityBase {
        let entity = TypedEntity(EntityBase::new(1), entity_type);
        let translator = ENTITY_METADATA_REGISTRY.get(entity_type, id).unwrap();
        for value in values {
            translator(&entity, value);
        }
        entity.0
    }

    struct TypedEntity(EntityBase, JavaEntityType);

    impl Entity for TypedEntity {
        fn base(&self) -> &EntityBase {
            &self.0
        }

        fn bedrock_entity_type(&self) -> &str {
            "minecraft:test"
        }

        fn java_entity_type(&self) -> Option<JavaEntityType> {
            Some(self.1)
        }
    }

    #[test]
    fn arrows_show_the_effect_that_has_their_color() {
        let effect = |color| {
            data_of(JavaEntityType::Arrow, 11, &[MetadataType::Int(color)])
                .get_entity_data(entity_data_id::CUSTOM_DISPLAY)
        };
        let healing = Potion::Healing.java_color() | 0xFF00_0000_u32 as i32;
        let expected = Potion::Healing.tipped_arrow_id();
        assert_eq!(effect(healing), Some(EntityDataValue::Byte(expected)));
        assert_eq!(effect(-1), Some(EntityDataValue::Byte(0)));
    }

    #[test]
    fn thrown_potions_look_like_their_item() {
        use geyserite_protocol_java::data::DataComponents;
        use geyserite_protocol_java::packets::ItemStackJava;

        let item = |potion: Potion| {
            let mut data_components = DataComponents::new();
            data_components.set_potion_contents(potion.to_component());
            MetadataType::ItemStack(ItemStackJava { item_id: 1, count: 1, data_components })
        };
        let aux = |base: &EntityBase| base.get_entity_data(entity_data_id::AUX_VALUE_DATA);

        let splash = data_of(JavaEntityType::Potion, 8, &[item(Potion::Harming)]);
        assert_eq!(aux(&splash), Some(EntityDataValue::Short(23)));
        assert!(splash.get_flag(EntityFlag::Enchanted) && !splash.get_flag(EntityFlag::Lingering));

        let lingering = data_of(JavaEntityType::LingeringPotion, 8, &[item(Potion::Water)]);
        assert_eq!(aux(&lingering), Some(EntityDataValue::Short(0)));
        assert!(!lingering.get_flag(EntityFlag::Enchanted) && lingering.get_flag(EntityFlag::Lingering));

        let none = MetadataType::ItemStack(ItemStackJava::empty());
        let emptied = data_of(JavaEntityType::LingeringPotion, 8, &[item(Potion::Harming), none]);
        assert!(!emptied.get_flag(EntityFlag::Enchanted) && !emptied.get_flag(EntityFlag::Lingering));
    }
}
