//! Bedrock protocol enums
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data
//!
//! NOTE: These are stub definitions. Full enum values need to be ported from CloudburstMC/Protocol.

/// Level event type marker trait
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/LevelEventType.java
pub trait LevelEventType {}

/// Sound event for level event packets
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/SoundEvent.java
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/SoundEvent.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SoundEvent {
    // TODO: Port all sound event variants from SoundEvent.java
    // This is a stub to allow compilation - full list needs porting
    ItemUseOn,
    Hit,
    Step,
    Fly,
    Jump,
    Break,
    Place,
    HeavyStep,
    Gallop,
    Fall,
    Ambient,
    AmbientBaby,
    AmbientInWater,
    Breathe,
    Death,
    DeathInWater,
    DeathToZombie,
    Hurt,
    HurtInWater,
    Mad,
    Boost,
    Bow,
    SquishBig,
    SquishSmall,
    FallBig,
    FallSmall,
    Splash,
    Fizz,
    Flap,
    Swim,
    Drink,
    Eat,
    Takeoff,
    Shake,
    Plop,
    Land,
    Saddle,
    Armor,
    MobArmorStandPlace,
    AddChest,
    Throw,
    Attack,
    AttackNoDamage,
    AttackStrong,
    Warn,
    Shear,
    Milk,
    Thunder,
    Explode,
    Fire,
    Ignite,
    Fuse,
    Stare,
    Spawn,
    Shoot,
    BreakBlock,
    Launch,
    Blast,
    LargeBlast,
    Twinkle,
    Remedy,
    Unfect,
    LevelUp,
    BowHit,
    BulletHit,
    ExtinguishFire,
    ItemFizz,
    ChestOpen,
    ChestClosed,
    ShulkerBoxOpen,
    ShulkerBoxClosed,
    EnderChestOpen,
    EnderChestClosed,
    PowerOn,
    PowerOff,
    Attach,
    Detach,
    Deny,
    Tripod,
    Pop,
    DropSlot,
    Note,
    Thorns,
    PistonIn,
    PistonOut,
    Portal,
    Water,
    LavaPop,
    Lava,
    Burp,
    BucketFillWater,
    BucketFillLava,
    BucketEmptyWater,
    BucketEmptyLava,
    EquipChain,
    EquipDiamond,
    EquipGeneric,
    EquipGold,
    EquipIron,
    EquipLeather,
    EquipNetherite,
    PickBerries,
    CartMoving,
    CartBump,
    ItemEnchanted,
    Record13,
    RecordCat,
    RecordBlocks,
    RecordChirp,
    RecordFar,
    RecordMall,
    RecordMellohi,
    RecordStal,
    RecordStrad,
    RecordWard,
    Record11,
    RecordWait,
    RecordOtherside,
    RecordRelic,
    Record5,
    RecordPigstep,
    RecordCreator,
    RecordCreatorMusicBox,
    RecordPrecipice,
    // ... many more variants need to be ported from Java
    #[doc(hidden)]
    __Nonexhaustive,
}

/// Level event enum implementing LevelEventType trait
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/LevelEvent.java
/// Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/LevelEvent.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LevelEvent {
    // TODO: Port all level event variants from LevelEvent.java
    // This is a stub to allow compilation - full list needs porting
    Undefined,

    // Sounds
    SoundClick,
    SoundClickFail,
    SoundLaunch,
    SoundDoorOpen,
    SoundFizz,
    SoundFuse,
    SoundPlayRecording,
    SoundGhastWarning,
    SoundGhastFireball,
    SoundBlazeFireball,
    SoundZombieDoorBump,
    SoundZombieDoorCrash,
    SoundZombieInfected,
    SoundZombieConverted,
    SoundEndermanTeleport,
    SoundAnvilBroken,
    SoundAnvilUsed,
    SoundAnvilLand,

    // Particles
    ParticleShoot,
    ParticleDestroyBlock,
    ParticlePotionSplash,
    ParticleEyeOfEnderDeath,
    ParticleMobBlockSpawn,
    ParticleCropGrowth,
    ParticleSoundGuardianGhost,
    ParticleDeathSmoke,
    ParticleDenyBlock,
    ParticleGenericSpawn,

    // ... many more variants need to be ported from Java
    #[doc(hidden)]
    __Nonexhaustive,
}

impl LevelEventType for LevelEvent {}
