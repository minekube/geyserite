//! Entity system - defines all entity types
//!
//! Ported from: org/geysermc/geyser/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity
//!
//! Uses composition instead of Java's inheritance hierarchy.
//! Each entity type contains an EntityBase and implements the Entity trait.
//!
//! ## Architecture
//!
//! ```text
//! Entity trait
//!   ├── base() -> &EntityBase  (common fields)
//!   ├── entity_id(), geyser_id(), position(), etc.
//!   └── bedrock_entity_type()
//!
//! EntityBase struct
//!   ├── entity_id, geyser_id, uuid
//!   ├── position, motion, rotation
//!   └── valid, on_ground, nametag, silent
//!
//! SessionPlayerEntity
//!   ├── base: EntityBase
//!   ├── attributes (health, hunger, etc.)
//!   └── player-specific state
//!
//! EntityDefinitions (static registry)
//!   └── Maps JavaEntityType → Bedrock identifier, dimensions
//! ```

pub mod allay;
pub mod ambient;
pub mod api;
pub mod animal;
pub mod aquatic_animals;
pub mod area_effect_cloud;
pub mod armor_stand;
pub mod arrow;
pub mod attribute;
pub mod base;
pub mod breeze;
pub mod definitions;
pub mod display;
pub mod ender_crystal;
pub mod ender_dragon;
pub mod enderman;
pub mod ender_eye;
pub mod evoker_fangs;
pub mod exp_orb;
pub mod factory;
pub mod geyser_dirty_metadata;
pub mod spawn;
pub mod fireball;
pub mod falling_block;
pub mod firework;
pub mod flying;
pub mod giant;
pub mod golem;
pub mod guardian;
pub mod item;
pub mod item_frame;
pub mod leash_knot;
pub mod lightning;
pub mod living;
pub mod metadata;
pub mod boat_entity;
pub mod hanging;
pub mod minecart_entities;
pub mod misc_animals;
pub mod misc_entities;
pub mod mob;
pub mod monster;
pub mod more_animals;
pub mod painting;
pub mod projectile_entities;
pub mod piglin;
pub mod player;
pub mod properties;
pub mod raid;
pub mod shulker;
pub mod skeleton;
pub mod skull;
pub mod slime;
pub mod tameable_animals;
pub mod throwable;
pub mod tnt;
pub mod r#type;
pub mod vex;
pub mod vehicle;
pub mod warden;
pub mod water;
pub mod zoglin;
pub mod wither;
pub mod wither_skull;
pub mod zombie;
pub mod tameable;
pub mod horse;
pub mod horse_entities;
pub mod farm;
pub mod special_animals;
pub mod special_entities;
pub mod remaining_animals;
pub mod villager;
pub mod variant;

pub use ambient::{AmbientEntity, BatEntity};
pub use area_effect_cloud::AreaEffectCloudEntity;
pub use armor_stand::{ArmorStandEntity, SecondEntityAction};
pub use arrow::{AbstractArrowEntity, ArrowEntity, SpectralArrowEntity, TridentEntity};
pub use ender_crystal::EnderCrystalEntity;
pub use ender_dragon::{DragonSegment, EnderDragonEntity};
pub use ender_eye::EnderEyeEntity;
pub use evoker_fangs::EvokerFangsEntity;
pub use falling_block::FallingBlockEntity;
pub use fireball::FireballEntity;
pub use firework::FireworkEntity;
pub use flying::{FlyingEntity, GhastEntity, PhantomEntity};
pub use golem::{ChestInteractionState, CopperGolemEntity, GolemEntity, IronGolemEntity, OxidationLevel, SnowGolemEntity};
pub use guardian::{ElderGuardianEntity, GuardianEntity, RegularGuardianEntity};
pub use leash_knot::LeashKnotEntity;
pub use lightning::LightningEntity;
pub use tnt::TNTEntity;
pub use base::{
    apply_initial_team_nametag, degrees_to_bedrock_rotation, refresh_nametag_after_passengers_change,
    send_dirty_entity_data, Entity, EntityBase, EntityFlag, NametagContext, OwnedNametagContext, Vec3f,
};
pub use definitions::{EntityDefinition, EntityDefinitions, JavaEntityType, ENTITY_DEFINITIONS};
pub use spawn::EntitySpawnContext;
pub use geyser_dirty_metadata::GeyserDirtyMetadata;
pub use metadata::{EntityMetadataRegistry, ENTITY_METADATA_REGISTRY};
pub use exp_orb::ExpOrbEntity;
pub use item::ItemEntity;
pub use living::{
    BedrockAttribute, EquipmentSlot, GeyserAttributeType, LivingEntity,
};
pub use player::{AttributeData, AttributeType, PlayerEntity, SessionPlayerEntity, PLAYER_OFFSET};
pub use skull::{SkullPlacement, SkullPlayerEntity, WallDirection};
pub use throwable::{FishingHookEntity, ThrowableEntity, Tickable};
pub use boat_entity::{BoatEntity, BoatVariant};
pub use minecart_entities::{MinecartEntity, MinecartType};
pub use mob::{InteractionResult, Leashable, MobEntity};
pub use monster::{BlazeEntity, CreatureEntity, CreeperEntity, MonsterEntity, SpiderEntity};
pub use animal::{Ageable, AnimalEntity, AnimalFoodType};
pub use painting::{HangingDirection, PaintingEntity, PaintingType, painting_types};
pub use item_frame::{BlockPos as ItemFrameBlockPos, HeldItem, ItemFrameEntity, is_item_frame};
pub use display::{DisplayBaseEntity, InteractionEntity, TextDisplayEntity};
pub use enderman::EndermanEntity;
pub use more_animals::{
    BeeEntity, FoxEntity, GoatEntity, PandaEntity, PandaGene, RabbitEntity, SheepEntity,
};
pub use skeleton::{AbstractSkeletonEntity, BoggedEntity, SkeletonEntity, StrayEntity, WitherSkeletonEntity};
pub use slime::{MagmaCubeEntity, SlimeEntity};
pub use water::{AbstractFishEntity, DolphinEntity, GlowSquidEntity, PufferFishEntity, SquidEntity, TadpoleEntity, TropicalFishEntity, WaterEntity};
pub use wither::WitherEntity;
pub use wither_skull::WitherSkullEntity;
pub use breeze::{BreezeEntity, Pose as BreezePose};
pub use giant::GiantEntity;
pub use piglin::{BasePiglinEntity, PiglinBruteEntity, PiglinEntity};
pub use raid::{
    AbstractIllagerEntity, EvokerEntity, IllusionerEntity, PillagerEntity,
    RaidParticipantEntity, RavagerEntity, SpellcasterIllagerEntity,
    VindicatorEntity, WitchEntity,
};
pub use shulker::{Direction as ShulkerDirection, ShulkerEntity};
pub use vex::VexEntity;
pub use warden::{WardenEntity, WardenPose};
pub use zoglin::ZoglinEntity;
pub use zombie::{DrownedEntity, HuskEntity, RegularZombieEntity, ZombieEntity, ZombieVillagerEntity, ZombifiedPiglinEntity};
pub use tameable::{CatEntity, CatVariant, ParrotEntity, TameableEntity, WolfEntity, WolfVariant};
pub use horse::{
    AbstractHorseEntity, CamelEntity, DonkeyEntity, HorseEntity, LlamaEntity, MuleEntity,
    SkeletonHorseEntity, TraderLlamaEntity, ZombieHorseEntity, CAMEL_SITTING_HEIGHT_DIFFERENCE,
};
pub use farm::{ChickenEntity, CowEntity, MooshroomEntity, MooshroomVariant, PigEntity, TemperatureVariant};
pub use special_animals::{
    AxolotlEntity, AxolotlVariant, FrogEntity, FrogPose, FrogVariant,
    SnifferEntity, SnifferState, StriderEntity, TurtleEntity,
};
pub use remaining_animals::{
    ArmadilloEntity, ArmadilloState, HoglinEntity, OcelotEntity, PolarBearEntity,
};
pub use villager::{
    AbstractMerchantEntity, AllayEntity, VillagerEntity, VillagerProfession,
    VillagerRegion, WanderingTraderEntity,
};

// Additional entity types from misc modules
pub use hanging::HangingDirection as HangingEntityDirection;
pub use boat_entity::{BoatVariant as BoatEntityVariant, BUOYANCY_DATA, ROWING_SPEED};
pub use misc_entities::{
    DisplayBaseEntity as DisplayEntity, ItemEntity as ItemDropEntity, 
    LeashKnotEntity as LeashEntity, PaintingEntity as PaintingDropEntity,
    TntEntity, ExpOrbEntity as ExpEntity, FireworkEntity as FireworkRocketEntity,
    PAINTING_OFFSET,
};
