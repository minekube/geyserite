//! Level event translation
//!
//! Ported from: org/geysermc/geyser/translator/level/event/LevelEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/event/LevelEventTranslator.java
//!
//! Trait for translating Java level events to Bedrock.

/// Level event data from Java
#[derive(Debug, Clone)]
pub struct LevelEventData {
    /// Event type ID
    pub event_id: i32,
    /// Event position X
    pub x: i32,
    /// Event position Y
    pub y: i32,
    /// Event position Z
    pub z: i32,
    /// Event data value
    pub data: i32,
    /// Whether to disable relative volume
    pub disable_relative_volume: bool,
}

impl LevelEventData {
    /// Create new level event data
    pub fn new(event_id: i32, x: i32, y: i32, z: i32, data: i32, disable_relative_volume: bool) -> Self {
        Self {
            event_id,
            x,
            y,
            z,
            data,
            disable_relative_volume,
        }
    }

    /// Get position as tuple
    pub fn position(&self) -> (i32, i32, i32) {
        (self.x, self.y, self.z)
    }

    /// Get position as float tuple
    pub fn position_f(&self) -> (f32, f32, f32) {
        (self.x as f32, self.y as f32, self.z as f32)
    }
}

/// Trait for level event translators
///
/// Implemented by specific event translators to convert Java level events
/// to their Bedrock equivalents.
pub trait LevelEventTranslator: Send + Sync {
    /// Translate the level event and return Bedrock packets to send
    fn translate(&self, event: &LevelEventData) -> Vec<BedrockLevelEvent>;
}

/// Bedrock level event to send upstream
#[derive(Debug, Clone)]
pub struct BedrockLevelEvent {
    /// Bedrock event type
    pub event_type: BedrockLevelEventType,
    /// Position X
    pub x: f32,
    /// Position Y
    pub y: f32,
    /// Position Z
    pub z: f32,
    /// Event data
    pub data: i32,
}

impl BedrockLevelEvent {
    /// Create a new Bedrock level event
    pub fn new(event_type: BedrockLevelEventType, x: f32, y: f32, z: f32, data: i32) -> Self {
        Self {
            event_type,
            x,
            y,
            z,
            data,
        }
    }

    /// Create from position tuple
    pub fn at(event_type: BedrockLevelEventType, pos: (f32, f32, f32), data: i32) -> Self {
        Self::new(event_type, pos.0, pos.1, pos.2, data)
    }
}

/// Bedrock level event types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum BedrockLevelEventType {
    /// Sound click
    SoundClick = 1000,
    /// Sound click fail
    SoundClickFail = 1001,
    /// Sound launch projectile
    SoundLaunch = 1002,
    /// Sound door open
    SoundDoorOpen = 1003,
    /// Sound fizz
    SoundFizz = 1004,
    /// Sound fuse
    SoundFuse = 1005,
    /// Sound play recording
    SoundPlayRecording = 1010,
    /// Sound ghast warning
    SoundGhastWarning = 1015,
    /// Sound ghast fireball
    SoundGhastFireball = 1016,
    /// Sound blaze fireball
    SoundBlazeFireball = 1018,
    /// Sound zombie door bump
    SoundZombieDoorBump = 1019,
    /// Sound zombie door crash
    SoundZombieDoorCrash = 1020,
    /// Sound zombie infected
    SoundZombieInfected = 1024,
    /// Sound zombie converted
    SoundZombieConverted = 1025,
    /// Sound enderman teleport
    SoundEndermanTeleport = 1026,
    /// Sound anvil broken
    SoundAnvilBroken = 1029,
    /// Sound anvil used
    SoundAnvilUsed = 1030,
    /// Sound anvil land
    SoundAnvilLand = 1031,
    /// Sound portal travel
    SoundPortalTravel = 1032,
    /// Sound item frame item added
    SoundItemFrameItemAdded = 1040,
    /// Sound item frame place
    SoundItemFramePlace = 1041,
    /// Sound item frame removed
    SoundItemFrameRemoved = 1042,
    /// Sound item frame rotated
    SoundItemFrameRotated = 1043,
    /// Sound experience orb pickup
    SoundExperienceOrbPickup = 1051,
    /// Sound totem used
    SoundTotemUsed = 1052,
    /// Sound armor stand break
    SoundArmorStandBreak = 1060,
    /// Sound armor stand hit
    SoundArmorStandHit = 1061,
    /// Sound armor stand land
    SoundArmorStandLand = 1062,
    /// Sound armor stand place
    SoundArmorStandPlace = 1063,
    /// Sound pointed dripstone land
    SoundPointedDripstoneLand = 1064,
    /// Sound dye used
    SoundDyeUsed = 1065,
    /// Sound ink sac used
    SoundInkSacUsed = 1066,
    /// Particle shoot
    ParticleShoot = 2000,
    /// Particle destroy block
    ParticleDestroyBlock = 2001,
    /// Particle potion splash
    ParticlePotionSplash = 2002,
    /// Particle eye of ender death
    ParticleEyeOfEnderDeath = 2003,
    /// Particle mob block spawn
    ParticleMobBlockSpawn = 2004,
    /// Particle crop growth
    ParticleCropGrowth = 2005,
    /// Sound guardian ghost
    SoundGuardianGhost = 2006,
    /// Particle death smoke
    ParticleDeathSmoke = 2007,
    /// Particle deny block
    ParticleDenyBlock = 2008,
    /// Particle generic spawn
    ParticleGenericSpawn = 2009,
    /// Particle dragon egg
    ParticleDragonEgg = 2010,
    /// Particle crop eaten
    ParticleCropEaten = 2011,
    /// Particle critical hit
    ParticleCriticalHit = 2012,
    /// Particle teleport
    ParticleTeleport = 2013,
    /// Particle crack block
    ParticleCrackBlock = 2014,
    /// Sound cauldron fill water
    SoundCauldronFillWater = 2015,
    /// Sound cauldron take water
    SoundCauldronTakeWater = 2016,
    /// Sound cauldron fill lava
    SoundCauldronFillLava = 2017,
    /// Sound cauldron take lava
    SoundCauldronTakeLava = 2018,
    /// Sound cauldron fill powder snow
    SoundCauldronFillPowderSnow = 2019,
    /// Sound cauldron take powder snow
    SoundCauldronTakePowderSnow = 2020,
    /// Start raining
    StartRaining = 3001,
    /// Start thunderstorm
    StartThunderstorm = 3002,
    /// Stop raining
    StopRaining = 3003,
    /// Stop thunderstorm
    StopThunderstorm = 3004,
    /// Global pause
    GlobalPause = 3005,
    /// Redstone trigger
    RedstoneTrigger = 3500,
    /// Cauldron explode
    CauldronExplode = 3501,
    /// Cauldron dye armor
    CauldronDyeArmor = 3502,
    /// Cauldron clean armor
    CauldronCleanArmor = 3503,
    /// Cauldron fill potion
    CauldronFillPotion = 3504,
    /// Cauldron take potion
    CauldronTakePotion = 3505,
    /// Cauldron clean banner
    CauldronCleanBanner = 3507,
    /// Cauldron flush
    CauldronFlush = 3508,
    /// Block start break
    BlockStartBreak = 3600,
    /// Block stop break
    BlockStopBreak = 3601,
    /// Block update break
    BlockUpdateBreak = 3602,
    /// All players sleeping
    AllPlayersSleeping = 9800,
    /// Sleeping players
    SleepingPlayers = 9801,
    /// Jump prevented
    JumpPrevented = 9810,
    /// Particle bubble
    ParticleBubble = 16385,
    /// Particle bubble manual
    ParticleBubbleManual = 16386,
    /// Particle critical
    ParticleCritical = 16387,
    /// Particle block force field
    ParticleBlockForceField = 16388,
    /// Particle smoke
    ParticleSmoke = 16389,
    /// Particle explode
    ParticleExplode = 16390,
    /// Particle evaporation
    ParticleEvaporation = 16391,
    /// Particle flame
    ParticleFlame = 16392,
    /// Particle candle flame
    ParticleCandleFlame = 16393,
    /// Particle lava
    ParticleLava = 16394,
    /// Particle large smoke
    ParticleLargeSmoke = 16395,
    /// Particle redstone
    ParticleRedstone = 16396,
    /// Particle rising red dust
    ParticleRisingRedDust = 16397,
    /// Particle item break
    ParticleItemBreak = 16398,
    /// Particle snowball poof
    ParticleSnowballPoof = 16399,
    /// Particle huge explode
    ParticleHugeExplode = 16400,
    /// Particle huge explode seed
    ParticleHugeExplodeSeed = 16401,
    /// Particle mob flame
    ParticleMobFlame = 16402,
    /// Particle heart
    ParticleHeart = 16403,
    /// Particle terrain
    ParticleTerrain = 16404,
    /// Particle town aura
    ParticleTownAura = 16405,
    /// Particle portal
    ParticlePortal = 16406,
    /// Particle mob portal
    ParticleMobPortal = 16407,
    /// Particle splash
    ParticleSplash = 16408,
    /// Particle splash manual
    ParticleSplashManual = 16409,
    /// Particle water wake
    ParticleWaterWake = 16410,
    /// Particle drip water
    ParticleDripWater = 16411,
    /// Particle drip lava
    ParticleDripLava = 16412,
    /// Particle drip honey
    ParticleDripHoney = 16413,
    /// Particle stalactite drip water
    ParticleStalactiteDripWater = 16414,
    /// Particle stalactite drip lava
    ParticleStalactiteDripLava = 16415,
    /// Particle falling dust
    ParticleFallingDust = 16416,
    /// Particle mob spell
    ParticleMobSpell = 16417,
    /// Particle mob spell ambient
    ParticleMobSpellAmbient = 16418,
    /// Particle mob spell instantaneous
    ParticleMobSpellInstantaneous = 16419,
    /// Particle ink
    ParticleInk = 16420,
    /// Particle slime
    ParticleSlime = 16421,
    /// Particle rain splash
    ParticleRainSplash = 16422,
    /// Particle villager angry
    ParticleVillagerAngry = 16423,
    /// Particle villager happy
    ParticleVillagerHappy = 16424,
    /// Particle enchantment table
    ParticleEnchantmentTable = 16425,
    /// Particle tracking emitter
    ParticleTrackingEmitter = 16426,
    /// Particle note
    ParticleNote = 16427,
    /// Particle witch spell
    ParticleWitchSpell = 16428,
    /// Particle carrot
    ParticleCarrot = 16429,
    /// Particle mob appearance
    ParticleMobAppearance = 16430,
    /// Particle end rod
    ParticleEndRod = 16431,
    /// Particle dragons breath
    ParticleDragonsBreath = 16432,
    /// Particle spit
    ParticleSpit = 16433,
    /// Particle totem
    ParticleTotem = 16434,
    /// Particle food
    ParticleFood = 16435,
    /// Particle fireworks starter
    ParticleFireworksStarter = 16436,
    /// Particle fireworks spark
    ParticleFireworksSpark = 16437,
    /// Particle fireworks overlay
    ParticleFireworksOverlay = 16438,
    /// Particle balloon gas
    ParticleBalloonGas = 16439,
    /// Particle colored flame
    ParticleColoredFlame = 16440,
    /// Particle sparkler
    ParticleSparkler = 16441,
    /// Particle conduit
    ParticleConduit = 16442,
    /// Particle bubble column up
    ParticleBubbleColumnUp = 16443,
    /// Particle bubble column down
    ParticleBubbleColumnDown = 16444,
    /// Particle sneeze
    ParticleSneeze = 16445,
    /// Particle shulker bullet
    ParticleShulkerBullet = 16446,
    /// Particle bleach
    ParticleBleach = 16447,
    /// Particle dragon destroy block
    ParticleDragonDestroyBlock = 16448,
    /// Particle mycelium dust
    ParticleMyceliumDust = 16449,
    /// Particle falling border dust
    ParticleFallingBorderDust = 16450,
    /// Particle campfire smoke
    ParticleCampfireSmoke = 16451,
    /// Particle campfire smoke tall
    ParticleCampfireSmokeTall = 16452,
    /// Particle dragon breath fire
    ParticleDragonBreathFire = 16453,
    /// Particle dragon breath trail
    ParticleDragonBreathTrail = 16454,
    /// Particle blue fire
    ParticleBlueFire = 16469,
    /// Particle soul
    ParticleSoul = 16470,
    /// Particle obsidian tear
    ParticleObsidianTear = 16471,
    /// Unknown/custom
    Unknown = -1,
}

impl BedrockLevelEventType {
    /// Get from raw event ID
    pub fn from_id(id: i32) -> Self {
        // This is a simplified version - in practice you'd have a more complete mapping
        match id {
            1000 => BedrockLevelEventType::SoundClick,
            2001 => BedrockLevelEventType::ParticleDestroyBlock,
            3001 => BedrockLevelEventType::StartRaining,
            3003 => BedrockLevelEventType::StopRaining,
            3600 => BedrockLevelEventType::BlockStartBreak,
            3601 => BedrockLevelEventType::BlockStopBreak,
            _ => BedrockLevelEventType::Unknown,
        }
    }

    /// Get raw event ID
    pub fn id(&self) -> i32 {
        *self as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_event_data() {
        let event = LevelEventData::new(2001, 10, 64, -20, 1, false);
        assert_eq!(event.position(), (10, 64, -20));
        assert_eq!(event.event_id, 2001);
    }

    #[test]
    fn test_bedrock_event() {
        let event = BedrockLevelEvent::new(
            BedrockLevelEventType::ParticleDestroyBlock,
            10.5,
            64.0,
            -20.5,
            42,
        );
        assert_eq!(event.event_type, BedrockLevelEventType::ParticleDestroyBlock);
    }
}
