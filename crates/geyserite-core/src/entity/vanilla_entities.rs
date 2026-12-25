//! The table of all entities of Java, with their metadata in the order of Java
//!
//! Ported from: org/geysermc/geyser/entity/VanillaEntities.java

use std::sync::LazyLock;

use bedrock_protocol_rs::types::entity_data_id as data;

use super::class::living::*;
use super::class::projectile::*;
use super::class::vehicle::*;
use super::class::*;
use super::definitions::{boolean_property, enum_property, int_property, Definition, EntityDefinition, EntityDefinitions};
use super::metadata::*;
use super::{EntityFlag, JavaEntityType as Type};

const ARMOR_STAND: &str = "minecraft:armor_stand";
const ARROW: &str = "minecraft:arrow";
const BOAT: &str = "minecraft:boat";
const CHEST_BOAT: &str = "minecraft:chest_boat";
const EVOCATION_ILLAGER: &str = "minecraft:evocation_illager";
const LLAMA: &str = "minecraft:llama";
const MINECART: &str = "minecraft:minecart";
const SPLASH_POTION: &str = "minecraft:splash_potion";
const ZOMBIE: &str = "minecraft:zombie";

/// Metadata that only sets a flag of Bedrock
fn flag(flag: EntityFlag) -> impl Fn(Cx, bool) + Send + Sync {
    move |cx, value| cx.set_flag(flag, value)
}

/// Metadata that has the same number on Bedrock
fn int(id: u32) -> impl Fn(Cx, i32) + Send + Sync {
    move |cx, value| cx.put_int(id, value)
}

pub(super) fn definitions() -> EntityDefinitions {
    let mut entities = EntityDefinitions::default();
    let entity = Definition::base()
        .add_virtual(BYTE, |cx, flags| cx.class().set_flags(cx, flags))
        .add_virtual(INT, |cx, air| cx.class().set_air_supply(cx, air))
        .add_virtual(OPTIONAL_COMPONENT, |cx, name| cx.class().set_custom_name(cx, name))
        .add_virtual(BOOLEAN, |cx, visible| cx.class().set_custom_name_visible(cx, visible))
        .add_virtual(BOOLEAN, |cx, silent| cx.base().set_silent(silent))
        .add_virtual(BOOLEAN, |cx, no_gravity| cx.class().set_gravity(cx, no_gravity))
        .add_virtual(POSE, |cx, pose| cx.class().set_pose(cx, pose))
        .add_virtual(INT, |cx, ticks| {
            cx.class().set_freezing(cx, ticks);
        });
    add_objects(&mut entities, &entity);
    add_boats(&mut entities, &entity);

    let living = entity.inherit()
        .class::<LivingEntity>()
        .add_virtual(BYTE, |cx, flags| cx.class().set_living_entity_flags(cx, flags))
        .add_virtual(FLOAT, |cx, health| cx.class().set_health(cx, health))
        .add(PARTICLES, LivingEntity::set_particles)
        .add_virtual(BOOLEAN, |cx, ambient| cx.put_byte(data::EFFECT_AMBIENCE, ambient.into()))
        .skip() // Arrow count
        .skip() // Stinger count
        .add_virtual(OPTIONAL_BLOCK_POS, |cx, position| cx.class().set_bed_position(cx, position));
    entities.add(
        Type::ArmorStand,
        living.inherit()
            .class::<ArmorStandEntity>()
            .identifier(ARMOR_STAND)
            .size(0.5, 1.975)
            .add(BYTE, ArmorStandEntity::set_armor_stand_flags)
            .add(ROTATIONS, ArmorStandEntity::set_head_rotation)
            .add(ROTATIONS, ArmorStandEntity::set_body_rotation)
            .add(ROTATIONS, ArmorStandEntity::set_left_arm_rotation)
            .add(ROTATIONS, ArmorStandEntity::set_right_arm_rotation)
            .add(ROTATIONS, ArmorStandEntity::set_left_leg_rotation)
            .add(ROTATIONS, ArmorStandEntity::set_right_leg_rotation),
    );
    let avatar = living.inherit()
        .class::<AvatarEntity>()
        .size(0.6, 1.8)
        // What Bedrock adds to the position of players
        .offset(1.62001)
        .skip() // Main hand
        .add(BYTE, AvatarEntity::set_skin_visibility);
    entities.add(
        Type::Mannequin,
        avatar.inherit()
            .class::<MannequinEntity>()
            .add(RESOLVABLE_PROFILE, MannequinEntity::set_profile)
            .skip() // Immovable
            .skip(), // Description, which Bedrock can't show below the name
    );
    entities.add(
        Type::Player,
        avatar.inherit()
            .class::<PlayerClass>()
            .add(FLOAT, PlayerClass::set_absorption_hearts)
            .skip() // Score
            .add(OPTIONAL_UNSIGNED_INT, PlayerClass::set_left_parrot)
            .add(OPTIONAL_UNSIGNED_INT, PlayerClass::set_right_parrot),
    );

    let mob = living.inherit()
        .class::<MobEntity>()
        .add_virtual(BYTE, |cx, flags| cx.class().set_mob_flags(cx, flags));
    add_mobs(&mut entities, &mob);

    let ageable = mob.inherit()
        .class::<AgeableEntity>()
        .add_virtual(BOOLEAN, |cx, baby| cx.class().set_baby(cx, baby))
        .skip(); // Age locked
    add_ageables(&mut entities, &ageable);
    add_water_creatures(&mut entities, &ageable);
    add_horses(&mut entities, &ageable);
    add_tameables(&mut entities, &ageable);
    entities
}

/// Everything that is not alive
fn add_objects(entities: &mut EntityDefinitions, entity: &Definition) {
    entities.add(
        Type::AreaEffectCloud,
        entity.inherit()
            .class::<AreaEffectCloudEntity>()
            .size(1.0, 0.5)
            .add(FLOAT, AreaEffectCloudEntity::set_radius)
            .skip() // Waiting
            .add(PARTICLE, AreaEffectCloudEntity::set_particle),
    );
    entities.add(Type::DragonFireball, entity.inherit().class::<FireballEntity>().size(1.0, 1.0));
    entities.add(
        Type::EndCrystal,
        entity.inherit()
            .class::<EnderCrystalEntity>()
            .identifier("minecraft:ender_crystal")
            .size(2.0, 2.0)
            .add(OPTIONAL_BLOCK_POS, EnderCrystalEntity::set_block_target)
            .add_virtual(BOOLEAN, flag(EntityFlag::ShowBottom)),
    );
    entities.add(
        Type::ExperienceOrb,
        entity.inherit()
            .class::<ExpOrbEntity>()
            .identifier("minecraft:xp_orb")
            .skip(), // Texture
    );
    entities.add(
        Type::EvokerFangs,
        entity.inherit()
            .class::<EvokerFangsEntity>()
            .identifier("minecraft:evocation_fang")
            .size(0.5, 0.8),
    );
    entities.add(
        Type::EyeOfEnder,
        entity.inherit()
            .class::<EnderEyeEntity>()
            .identifier("minecraft:eye_of_ender_signal")
            .size(0.25, 0.25)
            .skip(), // Item
    );
    entities.add(
        Type::FallingBlock,
        entity.inherit()
            .class::<FallingBlockEntity>()
            .size(0.98, 0.98)
            .skip(), // Where it started
    );
    entities.add(
        Type::FireworkRocket,
        entity.inherit()
            .class::<FireworkEntity>()
            .identifier("minecraft:fireworks_rocket")
            .size(0.25, 0.25)
            .add(ITEM_STACK, FireworkEntity::set_firework_item)
            .add(OPTIONAL_UNSIGNED_INT, FireworkEntity::set_player_gliding)
            .add(BOOLEAN, FireworkEntity::set_shot_at_angle),
    );
    entities.add(
        Type::FishingBobber,
        entity.inherit()
            .class::<FishingHookEntity>()
            .identifier("minecraft:fishing_hook")
            .add(INT, FishingHookEntity::set_hooked_entity)
            .skip(), // Biting
    );
    entities.add(
        Type::Item,
        entity.inherit()
            .class::<ItemEntity>()
            .size(0.25, 0.25)
            .offset(0.125)
            .add(ITEM_STACK, ItemEntity::set_item),
    );
    entities.add(Type::LeashKnot, entity.inherit().class::<LeashKnotEntity>().size(0.375, 0.5));
    entities.add(Type::LightningBolt, entity.inherit().class::<LightningEntity>());
    entities.add(Type::LlamaSpit, entity.inherit().class::<ProjectileEntity>().size(0.25, 0.25));
    entities.add(
        Type::OminousItemSpawner,
        entity.inherit()
            .class::<OminousItemSpawnerEntity>()
            .size(0.25, 0.25)
            .add(ITEM_STACK, OminousItemSpawnerEntity::set_item),
    );
    entities.add(
        Type::Cushion,
        entity.inherit()
            .class::<CushionEntity>()
            .size(1.0, 0.25)
            .add(DYE_COLOR, CushionEntity::set_dye_color),
    );
    entities.add(Type::ShulkerBullet, entity.inherit().class::<ProjectileEntity>().size(0.3125, 0.3125));
    entities.add(
        Type::Tnt,
        entity.inherit()
            .class::<TntEntity>()
            .size(0.98, 0.98)
            .offset(0.49)
            .add(INT, TntEntity::set_fuse_length)
            .skip(), // Block state
    );

    let display = entity.inherit()
        .class::<DisplayBaseEntity>()
        .skip() // Interpolation delay
        .skip() // Interpolation duration of the transformation
        .skip() // Interpolation duration of the position and rotation
        .add(VECTOR3, DisplayBaseEntity::set_translation)
        .add(VECTOR3, DisplayBaseEntity::set_scale)
        .add(QUATERNION, DisplayBaseEntity::set_left_rotation)
        .add(QUATERNION, DisplayBaseEntity::set_right_rotation)
        .add(BYTE, DisplayBaseEntity::set_billboard)
        .skip() // Brightness
        .add(FLOAT, DisplayBaseEntity::set_view_distance)
        .skip() // Shadow radius
        .skip() // Shadow strength
        .skip() // Width
        .skip() // Height
        .skip(); // Glow color
    entities.add(
        Type::TextDisplay,
        display.inherit()
            .class::<TextDisplayEntity>()
            .identifier(ARMOR_STAND)
            .add(COMPONENT, TextDisplayEntity::set_text)
            .add(INT, TextDisplayEntity::set_line_width)
            .add(INT, TextDisplayEntity::set_background_color)
            .add(BYTE, TextDisplayEntity::set_text_opacity)
            .add(BYTE, TextDisplayEntity::set_style_flags),
    );
    entities.add(
        Type::Interaction,
        entity.inherit()
            .class::<InteractionEntity>()
            .identifier(ARMOR_STAND)
            // Until the server sends another size
            .size(1.0, 1.0)
            .add(FLOAT, InteractionEntity::set_width)
            .add(FLOAT, InteractionEntity::set_height)
            .add(BOOLEAN, InteractionEntity::set_response),
    );

    let fireball = entity.inherit()
        .class::<FireballEntity>()
        .skip(); // Item
    entities.add(Type::Fireball, fireball.inherit().size(1.0, 1.0));
    entities.add(Type::SmallFireball, fireball.inherit().size(0.3125, 0.3125));

    let throwable = entity.inherit()
        .class::<ThrowableItemEntity>()
        .size(0.25, 0.25)
        .add_virtual(ITEM_STACK, |cx, item| cx.class().set_thrown_item(cx, item));
    entities.add(
        Type::Egg,
        throwable.inherit()
            .class::<ThrowableEggEntity>()
            .property(enum_property(TEMPERATE_VARIANT, &variants::TEMPERATURE)),
    );
    entities.add(Type::EnderPearl, throwable.inherit());
    entities.add(Type::ExperienceBottle, throwable.inherit().identifier("minecraft:xp_bottle"));
    let potion = throwable.inherit().class::<ThrownPotionEntity>();
    entities.add(Type::SplashPotion, potion.inherit().identifier(SPLASH_POTION));
    entities.add(Type::LingeringPotion, potion.inherit().identifier(SPLASH_POTION));
    entities.add(Type::Snowball, throwable.inherit());
    entities.add(Type::IceBall, throwable.inherit());

    let wind_charge = entity.inherit().class::<AbstractWindChargeEntity>().size(0.3125, 0.3125);
    entities.add(
        Type::BreezeWindCharge,
        wind_charge.inherit().identifier("minecraft:breeze_wind_charge_projectile"),
    );
    entities.add(Type::WindCharge, wind_charge.inherit().identifier("minecraft:wind_charge_projectile"));

    let arrow = entity.inherit()
        .class::<AbstractArrowEntity>()
        .add(BYTE, AbstractArrowEntity::set_arrow_flags)
        .skip() // Piercing level
        .add(BOOLEAN, AbstractArrowEntity::set_in_ground);
    entities.add(
        Type::Arrow,
        arrow.inherit()
            .class::<ArrowEntity>()
            .identifier(ARROW)
            .size(0.25, 0.25)
            .add(INT, ArrowEntity::set_potion_effect_color),
    );
    entities.add(Type::SpectralArrow, arrow.inherit().identifier(ARROW).size(0.25, 0.25));
    entities.add(
        Type::Trident,
        arrow.inherit()
            .identifier("minecraft:thrown_trident")
            .skip() // Loyalty
            .add_virtual(BOOLEAN, flag(EntityFlag::Enchanted)),
    );

    let hanging = entity.inherit()
        .class::<HangingEntity>()
        .add_virtual(DIRECTION, |cx, direction| cx.class().set_direction(cx, direction));
    entities.add(
        Type::Painting,
        hanging.inherit()
            .class::<PaintingEntity>()
            .add(PAINTING_VARIANT, PaintingEntity::set_painting_type),
    );
    let item_frame = entities.add(
        Type::ItemFrame,
        hanging.inherit()
            .class::<ItemFrameEntity>()
            .add(ITEM_STACK, ItemFrameEntity::set_item_in_frame)
            .add(INT, ItemFrameEntity::set_item_rotation),
    );
    entities.add(Type::GlowItemFrame, item_frame.inherit());

    let minecart = entities.add(
        Type::Minecart,
        entity.inherit()
            .class::<MinecartEntity>()
            .identifier(MINECART)
            .size(0.98, 0.7)
            .offset(0.35)
            .add_virtual(INT, int(data::STRUCTURAL_INTEGRITY))
            .add_virtual(INT, int(data::HURT_DIRECTION))
            // The power of the hit on Java
            .add_virtual(FLOAT, |cx, power| cx.put_int(data::HURT_TICKS, (power as i32).min(15)))
            .add_virtual(OPTIONAL_BLOCK_STATE, |cx, state| cx.class().set_custom_block(cx, state))
            .add_virtual(INT, |cx, offset| cx.class().set_custom_block_offset(cx, offset)),
    );
    entities.add(Type::ChestMinecart, minecart.inherit());
    entities.add(
        Type::CommandBlockMinecart,
        minecart.inherit()
            .class::<CommandBlockMinecartEntity>()
            .add(STRING, CommandBlockMinecartEntity::set_command)
            .add(COMPONENT, CommandBlockMinecartEntity::set_last_output),
    );
    entities.add(
        Type::FurnaceMinecart,
        minecart.inherit()
            .class::<FurnaceMinecartEntity>()
            .identifier(MINECART)
            .add(BOOLEAN, FurnaceMinecartEntity::set_has_fuel),
    );
    entities.add(Type::HopperMinecart, minecart.inherit());
    entities.add(
        Type::SpawnerMinecart,
        minecart.inherit().class::<SpawnerMinecartEntity>().identifier(MINECART),
    );
    entities.add(Type::TntMinecart, minecart.inherit());
    entities.add(
        Type::WitherSkull,
        entity.inherit()
            .class::<WitherSkullEntity>()
            .size(0.3125, 0.3125)
            .add(BOOLEAN, WitherSkullEntity::set_dangerous),
    );
}

fn add_boats(entities: &mut EntityDefinitions, entity: &Definition) {
    let boat = entity.inherit()
        .class::<BoatEntity>()
        .size(1.6, 0.6)
        .offset(0.375)
        .add_virtual(INT, int(data::HURT_TICKS))
        .add_virtual(INT, int(data::HURT_DIRECTION))
        // Java sends the damage, and Bedrock shakes the boat by the health that is left
        .add_virtual(FLOAT, |cx, damage| cx.put_int(data::STRUCTURAL_INTEGRITY, 40 - damage as i32))
        .add(BOOLEAN, BoatEntity::set_paddling_left)
        .add(BOOLEAN, BoatEntity::set_paddling_right)
        .add_virtual(INT, int(data::BOAT_BUBBLE_TIME));
    for boat_type in [
        Type::AcaciaBoat, Type::BambooRaft, Type::BirchBoat, Type::CherryBoat, Type::DarkOakBoat,
        Type::JungleBoat, Type::MangroveBoat, Type::OakBoat, Type::SpruceBoat, Type::PaleOakBoat, Type::PoplarBoat,
    ] {
        entities.add(boat_type, boat.inherit().identifier(BOAT));
    }
    for boat_type in [
        Type::AcaciaChestBoat, Type::BambooChestRaft, Type::BirchChestBoat, Type::CherryChestBoat,
        Type::DarkOakChestBoat, Type::JungleChestBoat, Type::MangroveChestBoat, Type::OakChestBoat,
        Type::SpruceChestBoat, Type::PaleOakChestBoat, Type::PoplarChestBoat,
    ] {
        entities.add(boat_type, boat.inherit().class::<ChestBoatEntity>().identifier(CHEST_BOAT));
    }
}

fn add_mobs(entities: &mut EntityDefinitions, mob: &Definition) {
    entities.add(
        Type::Allay,
        mob.inherit()
            .class::<AllayEntity>()
            .size(0.35, 0.6)
            .add(BOOLEAN, AllayEntity::set_dancing)
            .add(BOOLEAN, AllayEntity::set_can_duplicate),
    );
    entities.add(
        Type::Bat,
        mob.inherit()
            .class::<BatEntity>()
            .size(0.5, 0.9)
            .add(BYTE, BatEntity::set_bat_flags),
    );
    entities.add(
        Type::Bogged,
        mob.inherit()
            .class::<BoggedEntity>()
            .size(0.6, 1.99)
            .add(BOOLEAN, BoggedEntity::set_sheared),
    );
    entities.add(
        Type::Blaze,
        mob.inherit()
            .class::<BlazeEntity>()
            .size(0.6, 1.8)
            .add(BYTE, BlazeEntity::set_blaze_flags),
    );
    entities.add(Type::Breeze, mob.inherit().class::<BreezeEntity>().size(0.6, 1.77));
    entities.add(
        Type::CopperGolem,
        mob.inherit()
            .class::<CopperGolemEntity>()
            .size(0.98, 0.49)
            .add(WEATHERING_COPPER_STATE, CopperGolemEntity::set_weathering_state)
            .add(COPPER_GOLEM_STATE, CopperGolemEntity::set_golem_state)
            .property(enum_property(copper_golem::CHEST_INTERACTION, &copper_golem::CHEST_INTERACTIONS))
            .property(boolean_property(copper_golem::HAS_FLOWER, false))
            .property(enum_property(copper_golem::OXIDATION_LEVEL, &copper_golem::OXIDATION_LEVELS)),
    );
    entities.add(
        Type::Creaking,
        mob.inherit()
            .class::<CreakingEntity>()
            .size(0.9, 2.7)
            .add(BOOLEAN, CreakingEntity::set_can_move)
            .add(BOOLEAN, CreakingEntity::set_active)
            .add(BOOLEAN, CreakingEntity::set_is_tearing_down)
            .add(OPTIONAL_BLOCK_POS, CreakingEntity::set_home_pos)
            .property(enum_property(creaking::STATE, &creaking::STATES))
            .property(int_property(creaking::SWAYING_TICKS, 0, 6, 0)),
    );
    entities.add(
        Type::Creeper,
        mob.inherit()
            .class::<CreeperEntity>()
            .size(0.6, 1.7)
            .add(INT, CreeperEntity::set_swelling)
            .add_virtual(BOOLEAN, flag(EntityFlag::Powered))
            .add(BOOLEAN, CreeperEntity::set_ignited),
    );
    entities.add(
        Type::Enderman,
        mob.inherit()
            .class::<EndermanEntity>()
            .size(0.6, 2.9)
            .add(OPTIONAL_BLOCK_STATE, EndermanEntity::set_carried_block)
            .add(BOOLEAN, EndermanEntity::set_screaming)
            .add(BOOLEAN, EndermanEntity::set_angry),
    );
    entities.add(Type::Endermite, mob.inherit().class::<MonsterEntity>().size(0.4, 0.3));
    entities.add(
        Type::EnderDragon,
        mob.inherit()
            .class::<EnderDragonEntity>()
            .add(INT, EnderDragonEntity::set_phase),
    );
    entities.add(
        Type::Ghast,
        mob.inherit()
            .class::<GhastEntity>()
            .size(4.0, 4.0)
            .add(BOOLEAN, GhastEntity::set_ghast_attacking),
    );
    entities.add(Type::Giant, mob.inherit().class::<GiantEntity>().identifier(ZOMBIE).size(1.6, 1.8));
    entities.add(
        Type::IronGolem,
        mob.inherit()
            .class::<IronGolemEntity>()
            .size(1.4, 2.7)
            .skip(), // Whether a player created it
    );
    entities.add(
        Type::Phantom,
        mob.inherit()
            .class::<PhantomEntity>()
            .size(0.9, 0.5)
            .add(INT, PhantomEntity::set_phantom_scale),
    );
    entities.add(Type::Silverfish, mob.inherit().class::<MonsterEntity>().size(0.4, 0.3));
    entities.add(
        Type::Shulker,
        mob.inherit()
            .class::<ShulkerEntity>()
            .size(1.0, 1.0)
            .add(DIRECTION, ShulkerEntity::set_attached_face)
            .add(BYTE, ShulkerEntity::set_shulker_height)
            .add(BYTE, ShulkerEntity::set_shulker_color),
    );
    entities.add(
        Type::Skeleton,
        mob.inherit()
            .class::<SkeletonEntity>()
            .size(0.6, 1.8)
            .add(BOOLEAN, SkeletonEntity::set_converting_to_stray),
    );
    entities.add(
        Type::SnowGolem,
        mob.inherit()
            .class::<SnowGolemEntity>()
            .size(0.7, 1.9)
            .add(BYTE, SnowGolemEntity::set_snow_golem_flags),
    );
    let spider = entities.add(
        Type::Spider,
        mob.inherit()
            .class::<SpiderEntity>()
            .size(1.4, 0.9)
            .add(BYTE, SpiderEntity::set_spider_flags),
    );
    entities.add(Type::CaveSpider, spider.inherit().size(0.7, 0.5));
    let skeleton = mob.inherit().class::<AbstractSkeletonEntity>().size(0.6, 1.8);
    entities.add(Type::Stray, skeleton.inherit());
    entities.add(Type::Parched, skeleton.inherit());
    entities.add(
        Type::Vex,
        mob.inherit()
            .class::<VexEntity>()
            .size(0.4, 0.8)
            .add(BYTE, VexEntity::set_vex_flags),
    );
    entities.add(
        Type::Warden,
        mob.inherit()
            .class::<WardenEntity>()
            .size(0.9, 2.9)
            .add(INT, WardenEntity::set_anger_level),
    );
    entities.add(
        Type::Wither,
        mob.inherit()
            .class::<WitherEntity>()
            .size(0.9, 3.5)
            .add(INT, |_: &WitherEntity, cx, target| wither::set_target(cx, data::WITHER_TARGET_A, target))
            .add(INT, |_: &WitherEntity, cx, target| wither::set_target(cx, data::WITHER_TARGET_B, target))
            .add(INT, |_: &WitherEntity, cx, target| wither::set_target(cx, data::WITHER_TARGET_C, target))
            .add(INT, WitherEntity::set_invulnerable_ticks),
    );
    entities.add(Type::WitherSkeleton, skeleton.inherit().size(0.7, 2.4));
    entities.add(
        Type::Zoglin,
        mob.inherit()
            .class::<ZoglinEntity>()
            .size(1.3965, 1.4)
            .add_virtual(BOOLEAN, |cx, baby| cx.class().set_baby(cx, baby)),
    );
    let zombie = entities.add(
        Type::Zombie,
        mob.inherit()
            .class::<ZombieEntity>()
            .identifier(ZOMBIE)
            .size(0.6, 1.8)
            .add(BOOLEAN, ZombieEntity::set_zombie_baby)
            .skip() // Special type
            .add(BOOLEAN, ZombieEntity::set_converting_to_drowned)
            .add(BOOLEAN, ZombieEntity::set_converting_to_frostbite),
    );
    entities.add(
        Type::ZombieVillager,
        zombie.inherit()
            .class::<ZombieVillagerEntity>()
            .identifier("minecraft:zombie_villager_v2")
            .add(BOOLEAN, ZombieVillagerEntity::set_transforming)
            .add(VILLAGER_DATA, ZombieVillagerEntity::set_zombie_villager_data)
            .skip(), // Villager data finalized
    );
    entities.add(
        Type::ZombifiedPiglin,
        zombie.inherit()
            .class::<ZombifiedPiglinEntity>()
            .identifier("minecraft:zombie_pigman")
            .size(0.6, 1.95),
    );
    entities.add(Type::Drowned, zombie.inherit().size(0.6, 1.95));
    entities.add(
        Type::Frostbite,
        zombie.inherit()
            .class::<FrostbiteEntity>()
            .size(0.6, 1.95)
            .property(boolean_property(frostbite::IS_RANGED_MODE, false)),
    );
    entities.add(Type::Husk, zombie.inherit());
    let guardian = entities.add(
        Type::Guardian,
        mob.inherit()
            .class::<GuardianEntity>()
            .size(0.85, 0.85)
            .skip() // Moving
            .add(INT, GuardianEntity::set_guardian_target),
    );
    entities.add(Type::ElderGuardian, guardian.inherit().class::<ElderGuardianEntity>().size(1.9975, 1.9975));

    let fish = mob.inherit()
        .class::<AbstractFishEntity>()
        .skip(); // From bucket
    entities.add(Type::Cod, fish.inherit().size(0.5, 0.25));
    entities.add(
        Type::Pufferfish,
        fish.inherit()
            .class::<PufferFishEntity>()
            .size(0.7, 0.7)
            .add(INT, PufferFishEntity::set_pufferfish_size),
    );
    entities.add(
        Type::Salmon,
        fish.inherit()
            .size(0.7, 0.5)
            .skip(), // Size
    );
    entities.add(
        Type::Tadpole,
        fish.inherit()
            .class::<TadpoleEntity>()
            .size(0.4, 0.3)
            .skip(), // Age locked
    );
    entities.add(
        Type::TropicalFish,
        fish.inherit()
            .class::<TropicalFishEntity>()
            .identifier("minecraft:tropicalfish")
            .size(0.6, 0.6)
            .add(INT, TropicalFishEntity::set_fish_variant),
    );

    let piglin = mob.inherit()
        .class::<BasePiglinEntity>()
        .size(0.6, 1.95)
        .add(BOOLEAN, BasePiglinEntity::set_immune_to_zombification);
    entities.add(
        Type::Piglin,
        piglin.inherit()
            .class::<PiglinEntity>()
            .add_virtual(BOOLEAN, |cx, baby| cx.class().set_baby(cx, baby))
            .add(BOOLEAN, PiglinEntity::set_charging_crossbow)
            .add(BOOLEAN, PiglinEntity::set_dancing),
    );
    entities.add(Type::PiglinBrute, piglin.inherit());

    let raider = mob.inherit()
        .class::<RaidParticipantEntity>()
        .skip(); // Celebrating
    let spellcaster = raider.inherit()
        .class::<SpellcasterIllagerEntity>()
        .size(0.6, 1.95)
        .add(BYTE, SpellcasterIllagerEntity::set_spell_type);
    entities.add(Type::Evoker, spellcaster.inherit().identifier(EVOCATION_ILLAGER));
    entities.add(Type::Illusioner, spellcaster.inherit().identifier(EVOCATION_ILLAGER));
    entities.add(
        Type::Pillager,
        raider.inherit()
            .class::<PillagerEntity>()
            .size(0.6, 1.8)
            .add(BOOLEAN, PillagerEntity::set_charging_crossbow),
    );
    entities.add(Type::Ravager, raider.inherit().class::<RavagerEntity>().size(1.2, 1.9));
    entities.add(Type::Vindicator, raider.inherit().class::<VindicatorEntity>().size(0.6, 1.8));
    entities.add(
        Type::Witch,
        raider.inherit()
            .size(0.6, 1.8)
            .skip(), // Using item
    );
}

fn add_ageables(entities: &mut EntityDefinitions, ageable: &Definition) {
    let temperate_variant = || enum_property(TEMPERATE_VARIANT, &variants::TEMPERATURE);
    entities.add(
        Type::Armadillo,
        ageable.inherit()
            .class::<ArmadilloEntity>()
            .size(0.7, 0.65)
            .property(enum_property(armadillo::STATE, &armadillo::STATES))
            .add(ARMADILLO_STATE, ArmadilloEntity::set_armadillo_state),
    );
    entities.add(
        Type::Axolotl,
        ageable.inherit()
            .class::<AxolotlEntity>()
            .size(0.7, 0.42)
            .add(INT, AxolotlEntity::set_variant)
            .add(BOOLEAN, AxolotlEntity::set_playing_dead)
            .skip(), // From bucket
    );
    entities.add(
        Type::Bee,
        ageable.inherit()
            .class::<BeeEntity>()
            .size(0.6, 0.6)
            .property(boolean_property(bee::HAS_NECTAR, false))
            .add(BYTE, BeeEntity::set_bee_flags)
            .add(LONG, BeeEntity::set_anger_time),
    );
    entities.add(
        Type::Chicken,
        ageable.inherit()
            .class::<ChickenEntity>()
            .size(0.4, 0.7)
            .property(temperate_variant())
            .add(VARIANT, TemperatureVariantAnimal::set_variant)
            .skip(), // Sound variant
    );
    entities.add(
        Type::Cow,
        ageable.inherit()
            .class::<CowEntity>()
            .size(0.9, 1.4)
            .property(temperate_variant())
            .add(VARIANT, TemperatureVariantAnimal::set_variant)
            .skip(), // Sound variant
    );
    entities.add(
        Type::Fox,
        ageable.inherit()
            .class::<FoxEntity>()
            .size(0.6, 0.7)
            .add(INT, FoxEntity::set_fox_variant)
            .add(BYTE, FoxEntity::set_fox_flags)
            .skip() // First trusted player
            .skip(), // Second trusted player
    );
    entities.add(
        Type::Frog,
        ageable.inherit()
            .class::<FrogEntity>()
            .size(0.5, 0.5)
            .add(VARIANT, FrogEntity::set_variant)
            .add(OPTIONAL_UNSIGNED_INT, FrogEntity::set_tongue_target),
    );
    entities.add(
        Type::HappyGhast,
        ageable.inherit()
            .class::<HappyGhastEntity>()
            .size(4.0, 4.0)
            .property(boolean_property(happy_ghast::CAN_MOVE, true))
            .skip() // Whether it holds a leash
            .add(BOOLEAN, HappyGhastEntity::set_stays_still),
    );
    entities.add(
        Type::Hoglin,
        ageable.inherit()
            .class::<HoglinEntity>()
            .size(1.3965, 1.4)
            .add(BOOLEAN, HoglinEntity::set_immune_to_zombification),
    );
    entities.add(
        Type::Goat,
        ageable.inherit()
            .class::<GoatEntity>()
            .size(0.9, 1.3)
            .add(BOOLEAN, GoatEntity::set_screamer)
            .add(BOOLEAN, GoatEntity::set_has_left_horn)
            .add(BOOLEAN, GoatEntity::set_has_right_horn),
    );
    entities.add(
        Type::Mooshroom,
        ageable.inherit()
            .class::<MooshroomEntity>()
            .size(0.9, 1.4)
            .add(INT, MooshroomEntity::set_mooshroom_variant),
    );
    entities.add(
        Type::Ocelot,
        ageable.inherit()
            .class::<OcelotEntity>()
            .size(0.6, 0.7)
            .add_virtual(BOOLEAN, flag(EntityFlag::Trusting)),
    );
    entities.add(
        Type::Panda,
        ageable.inherit()
            .class::<PandaEntity>()
            .size(1.125, 1.25)
            .skip() // Unhappy counter
            .skip() // Sneeze counter
            .add(INT, PandaEntity::set_eating_counter)
            .add(BYTE, PandaEntity::set_main_gene)
            .add(BYTE, PandaEntity::set_hidden_gene)
            .add(BYTE, PandaEntity::set_panda_flags),
    );
    entities.add(
        Type::Pig,
        ageable.inherit()
            .class::<PigEntity>()
            .size(0.9, 0.9)
            .property(temperate_variant())
            .add(INT, PigEntity::set_boost)
            .add(VARIANT, TemperatureVariantAnimal::set_variant)
            .skip(), // Sound variant
    );
    entities.add(
        Type::PolarBear,
        ageable.inherit()
            .class::<PolarBearEntity>()
            .size(1.3, 1.4)
            .add_virtual(BOOLEAN, flag(EntityFlag::Standing)),
    );
    entities.add(
        Type::Rabbit,
        ageable.inherit()
            .class::<RabbitEntity>()
            .size(0.4, 0.5)
            .add(INT, RabbitEntity::set_rabbit_variant),
    );
    entities.add(
        Type::Sheep,
        ageable.inherit()
            .class::<SheepEntity>()
            .size(0.9, 1.3)
            .add(BYTE, SheepEntity::set_sheep_flags),
    );
    entities.add(
        Type::Sniffer,
        ageable.inherit()
            .class::<SnifferEntity>()
            .size(1.9, 1.75)
            .add(SNIFFER_STATE, SnifferEntity::set_sniffer_state)
            .skip(), // Tick of the next seed
    );
    entities.add(
        Type::Strider,
        ageable.inherit()
            .class::<StriderEntity>()
            .size(0.9, 1.7)
            .add(INT, StriderEntity::set_boost)
            .add(BOOLEAN, StriderEntity::set_cold),
    );
    entities.add(
        Type::Turtle,
        ageable.inherit()
            .class::<TurtleEntity>()
            .size(1.2, 0.4)
            .add(BOOLEAN, TurtleEntity::set_pregnant)
            .add(BOOLEAN, TurtleEntity::set_laying_egg),
    );

    let cube = ageable.inherit()
        .size(0.51, 0.51)
        .add_virtual(INT, |cx, size| cx.class().set_cube_scale(cx, size));
    entities.add(Type::Slime, cube.inherit().class::<SlimeEntity>());
    entities.add(Type::MagmaCube, cube.inherit().class::<MagmaCubeEntity>());
    entities.add(
        Type::SulfurCube,
        cube.inherit()
            .class::<SulfurCubeEntity>()
            .property(enum_property(sulfur_cube::ARCHETYPE, &sulfur_cube::ARCHETYPES))
            .size(0.98, 0.98)
            .add(INT, SulfurCubeEntity::set_max_fuse)
            .skip(), // From bucket
    );

    let merchant = ageable.inherit()
        .class::<AbstractMerchantEntity>()
        .size(0.6, 1.8)
        .skip(); // Unhappy ticks
    entities.add(
        Type::Villager,
        merchant.inherit()
            .class::<VillagerEntity>()
            .identifier("minecraft:villager_v2")
            .add(VILLAGER_DATA, VillagerEntity::set_villager_data)
            .skip(), // Villager data finalized
    );
    entities.add(Type::WanderingTrader, merchant.inherit());
}

fn add_water_creatures(entities: &mut EntityDefinitions, ageable: &Definition) {
    entities.add(
        Type::Dolphin,
        ageable.inherit()
            .class::<DolphinEntity>()
            .size(0.9, 0.6)
            .skip() // Got fish
            .skip(), // Moistness level
    );
    let squid = entities.add(Type::Squid, ageable.inherit().class::<SquidEntity>().size(0.8, 0.8));
    entities.add(
        Type::GlowSquid,
        squid.inherit()
            .class::<GlowSquidEntity>()
            .skip(), // For how long it is dark
    );
}

fn add_horses(entities: &mut EntityDefinitions, ageable: &Definition) {
    let horse = ageable.inherit()
        .class::<AbstractHorseEntity>()
        .size(1.3965, 1.6)
        .add_virtual(BYTE, |cx, flags| cx.class().set_horse_flags(cx, flags));
    let camel = entities.add(
        Type::Camel,
        horse.inherit()
            .class::<CamelEntity>()
            .size(1.7, 2.375)
            .add(BOOLEAN, CamelEntity::set_dashing)
            .add(LONG, CamelEntity::set_last_pose_tick),
    );
    entities.add(Type::CamelHusk, camel.inherit().class::<CamelHuskEntity>());
    entities.add(
        Type::Horse,
        horse.inherit()
            .class::<HorseEntity>()
            .add(INT, HorseEntity::set_horse_variant),
    );
    entities.add(Type::SkeletonHorse, horse.inherit().class::<SkeletonHorseEntity>());
    entities.add(Type::ZombieHorse, horse.inherit().class::<ZombieHorseEntity>());
    let chested = horse.inherit()
        .class::<ChestedHorseEntity>()
        .add_virtual(BOOLEAN, flag(EntityFlag::Chested));
    entities.add(Type::Donkey, chested.inherit());
    entities.add(Type::Mule, chested.inherit());
    let llama = entities.add(
        Type::Llama,
        chested.inherit()
            .class::<LlamaEntity>()
            .identifier(LLAMA)
            .size(0.9, 1.87)
            .add(INT, LlamaEntity::set_strength)
            .add_virtual(INT, int(data::VARIANT)),
    );
    entities.add(Type::TraderLlama, llama.inherit().class::<TraderLlamaEntity>().identifier(LLAMA));
}

fn add_tameables(entities: &mut EntityDefinitions, ageable: &Definition) {
    let tameable = ageable.inherit()
        .class::<TameableEntity>()
        .add_virtual(BYTE, |cx, flags| cx.class().set_tameable_flags(cx, flags))
        .add(OPTIONAL_LIVING_ENTITY_REFERENCE, TameableEntity::set_owner);
    let nautilus = tameable.inherit()
        .class::<AbstractNautilusEntity>()
        .size(0.95, 0.875)
        .add(BOOLEAN, AbstractNautilusEntity::set_dashing);
    entities.add(Type::Nautilus, nautilus.inherit().class::<NautilusEntity>());
    entities.add(
        Type::ZombieNautilus,
        nautilus.inherit()
            .class::<ZombieNautilusEntity>()
            .property(enum_property(nautilus::VARIANT, &nautilus::VARIANTS))
            .add(VARIANT, ZombieNautilusEntity::set_variant),
    );
    entities.add(
        Type::Cat,
        tameable.inherit()
            .class::<CatEntity>()
            .size(0.3, 0.35)
            .add(VARIANT, CatEntity::set_variant)
            .add(BOOLEAN, CatEntity::set_resting)
            .skip() // Second resting state
            .add(INT, CatEntity::set_collar_color)
            .skip(), // Sound variant
    );
    entities.add(
        Type::Parrot,
        tameable.inherit()
            .class::<ParrotEntity>()
            .size(0.5, 0.9)
            .add_virtual(INT, int(data::VARIANT)),
    );
    entities.add(
        Type::Wolf,
        tameable.inherit()
            .class::<WolfEntity>()
            .size(0.6, 0.85)
            .property(enum_property(wolf::SOUND_VARIANT, &wolf::SOUND_VARIANTS))
            // The tilt of the head
            .add_virtual(BOOLEAN, flag(EntityFlag::Interested))
            .add(INT, WolfEntity::set_collar_color)
            .add(LONG, WolfEntity::set_wolf_anger_time)
            .add(VARIANT, WolfEntity::set_variant)
            .skip(), // Sound variant, which only the server uses
    );
}

/// The invisible walls at the world border. Anything would work, so this is an armor stand
/// without what is special about these.
pub static BORDER_COLLISION: LazyLock<EntityDefinition> =
    LazyLock::new(|| Definition::base().identifier(ARMOR_STAND).size(0.5, 1.975).build(Type::ArmorStand));

/// Java doesn't have a type for the parts of the ender dragon.
pub(super) static ENDER_DRAGON_PART: LazyLock<EntityDefinition> = LazyLock::new(|| {
    Definition::base().class::<EnderDragonPartEntity>().identifier(ARMOR_STAND).build(Type::EnderDragon)
});
