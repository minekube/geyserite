//! The positions in the packets of the Java server
//!
//! Every packet that we read has to say here what is moved in it, or else `JavaPacketHandler` can't read it. The test
//! `every_packet_is_decided` has a list of what nobody reads yet.
//!
//! What is relative stays as it is, and so do positions in items: the player reads them, and the server gets them back.
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use geyserite_protocol_java::data::{Particle, ParticleData, PositionSource};
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::ClientboundTabListPacket;

use super::world::World;
use super::Shift;

/// A packet of the Java server
pub trait JavaPositions {
    /// Moves everything in it that is a place in the world
    fn shift(&mut self, shift: Shift);

    /// Remembers what the client has to get again after its 0/0 moved, and nothing else in the session still knows.
    /// The positions are moved already.
    fn remember(&self, _world: &mut World) {}
}

macro_rules! no_positions {
    ($($packet:ident),* $(,)?) => {
        $(impl JavaPositions for $packet {
            /// No Java counterpart, and nothing to move
            #[inline(always)]
            fn shift(&mut self, _shift: Shift) {}
        })*
        #[cfg(test)]
        pub(super) const WITHOUT_POSITIONS: &[&str] = &[$(stringify!($packet)),*];
    };
}

macro_rules! positions {
    ($($packet:ident => |$it:ident, $shift:ident| $body:expr $(, remembers |$packet_ref:ident, $world:ident| $remember:expr)?;)*) => {
        $(impl JavaPositions for $packet {
            fn shift(&mut self, $shift: Shift) {
                let $it = self;
                $body;
            }

            $(fn remember(&self, $world: &mut World) {
                let $packet_ref = self;
                $remember;
            })?
        })*
        #[cfg(test)]
        pub(super) const WITH_POSITIONS: &[&str] = &[$(stringify!($packet)),*];
    };
}

positions! {
    ClientboundAddEntityPacket => |it, by| by.move_point(&mut it.x, &mut it.y, &mut it.z);
    ClientboundMoveVehiclePacket => |it, by| by.move_point(&mut it.x, &mut it.y, &mut it.z);
    ClientboundTeleportEntityPacket => |it, by| {
        let relatives = PositionFlags::new(it.relatives as u32);
        shift_absolute(by, [&mut it.x, &mut it.y, &mut it.z], &relatives);
    };
    ClientboundPlayerPositionPacket => |it, by| {
        let Vec3d { x, y, z } = &mut it.position;
        shift_absolute(by, [x, y, z], &it.relatives);
    };
    ClientboundEntityPositionSyncPacket => |it, by| match &mut it.position {
        SyncedPosition::End(position) => *position = by.point(*position),
        SyncedPosition::Steps { steps, .. } => {
            steps.iter_mut().for_each(|step| by.move_point(&mut step.x, &mut step.y, &mut step.z));
        }
    };
    ClientboundMoveMinecartPacket => |it, by| {
        it.lerp_steps.iter_mut().for_each(|step| by.move_point(&mut step.x, &mut step.y, &mut step.z));
    };
    ClientboundPlayerLookAtPacket => |it, by| by.move_point(&mut it.x, &mut it.y, &mut it.z);
    ClientboundDamageEventPacket => |it, by| {
        if let Some((x, y, z)) = &mut it.source_position {
            by.move_point(x, y, z);
        }
    };
    // `offset_x` and the speed of particles are relative
    ClientboundExplodePacket => |it, by| {
        by.move_point(&mut it.center_x, &mut it.center_y, &mut it.center_z);
        it.explosion_particle.iter_mut().for_each(|particle| shift_particle(by, particle));
        it.block_particles.entries.iter_mut().for_each(|entry| shift_particle(by, &mut entry.data.particle));
    };
    ClientboundLevelParticlesPacket => |it, by| {
        by.move_point(&mut it.x, &mut it.y, &mut it.z);
        shift_particle(by, &mut it.particle);
    };
    ClientboundSoundPacket => |it, by| by.move_point(&mut it.x, &mut it.y, &mut it.z);
    ClientboundLevelEventPacket => |it, by| (it.x, it.y, it.z) = by.block((it.x, it.y, it.z));
    ClientboundBlockUpdatePacket => |it, by| by.move_block(&mut it.entry.position),
        remembers |it, world| world.block_changed(&it.entry);
    ClientboundSectionBlocksUpdatePacket => |it, by| {
        (it.section_x, it.section_y, it.section_z) = by.section((it.section_x, it.section_y, it.section_z));
        it.entries.iter_mut().for_each(|entry| by.move_block(&mut entry.position));
    }, remembers |it, world| it.entries.iter().for_each(|entry| world.block_changed(entry));
    ClientboundBlockEntityDataPacket => |it, by| by.move_block(&mut it.position),
        remembers |it, world| world.block_entity_changed(it);
    ClientboundBlockEventPacket => |it, by| by.move_block(&mut it.position);
    ClientboundBlockDestructionPacket => |it, by| by.move_block(&mut it.position);
    ClientboundOpenSignEditorPacket => |it, by| by.move_block(&mut it.position);
    // The block entities in it are relative to the chunk, but not to the height of anything
    ClientboundLevelChunkWithLightPacket => |it, by| {
        (it.x, it.z) = by.chunk((it.x, it.z));
        it.block_entities.iter_mut().for_each(|block_entity| shift_height(by, &mut block_entity.y));
    }, remembers |it, world| world.chunk_loaded(it);
    ClientboundForgetLevelChunkPacket => |it, by| (it.x, it.z) = by.chunk((it.x, it.z)),
        remembers |it, world| world.chunk_forgotten((it.x, it.z));
    ClientboundSetChunkCacheCenterPacket => |it, by| (it.chunk_x, it.chunk_z) = by.chunk((it.chunk_x, it.chunk_z));
    ClientboundSetDefaultSpawnPositionPacket => |it, by| by.move_block(&mut it.global_pos.position),
        remembers |it, world| world.spawn = Some(it.clone());
    ClientboundInitializeBorderPacket => |it, by| {
        by.move_point(&mut it.new_center_x, &mut 0.0, &mut it.new_center_z);
    };
    ClientboundSetBorderCenterPacket => |it, by| by.move_point(&mut it.new_center_x, &mut 0.0, &mut it.new_center_z);
    ClientboundLoginPacket => |it, by| shift_death(by, &mut it.spawn_info),
        remembers |it, world| world.last_death.clone_from(&it.spawn_info.last_death_pos);
    ClientboundRespawnPacket => |it, by| shift_death(by, &mut it.spawn_info),
        remembers |it, world| world.last_death.clone_from(&it.spawn_info.last_death_pos);
    ClientboundTrackedWaypointPacket => |it, by| match &mut it.data {
        WaypointData::Vec3i { x, y, z } => (*x, *y, *z) = by.block((*x, *y, *z)),
        WaypointData::Chunk { chunk_x, chunk_z } => (*chunk_x, *chunk_z) = by.chunk((*chunk_x, *chunk_z)),
        WaypointData::Azimuth { .. } | WaypointData::Empty => {}
    };
    ClientboundSetEntityDataPacket => |it, by| it.metadata.iter_mut().for_each(|entry| shift_metadata(by, entry)),
        remembers |it, world| world.metadata_changed(it);
    // Has none, but what was remembered of the entities is not needed anymore
    ClientboundRemoveEntitiesPacket => |_it, _by| {},
        remembers |it, world| world.entities_removed(&it.entity_ids);
}

no_positions! {
    ClientboundAddEntityMotionPacket, ClientboundAnimatePacket, ClientboundAwardStatsPacket, ClientboundBlockChangedAckPacket, ClientboundBossEventPacket, ClientboundChangeDifficultyPacket, ClientboundChunkBatchFinishedPacket, ClientboundClearDialogPacket, ClientboundClearTitlesPacket, ClientboundCommandsPacket, ClientboundContainerClosePacket, ClientboundContainerSetContentPacket, ClientboundContainerSetDataPacket, ClientboundContainerSetSlotPacket, ClientboundCookieRequestPacket, ClientboundCooldownPacket, ClientboundCustomPayloadPacket, ClientboundDisconnectPacket, ClientboundDisguisedChatPacket, ClientboundEntityEventPacket, ClientboundGameEventPacket, ClientboundGameRuleValuesPacket, ClientboundKeepAlivePacket, ClientboundLowDiskSpaceWarningPacket, ClientboundMapItemDataPacket, ClientboundMerchantOffersPacket, ClientboundMountScreenOpenPacket, ClientboundMoveEntityPosPacket, ClientboundMoveEntityPosRotPacket, ClientboundMoveEntityRotPacket, ClientboundOpenBookPacket, ClientboundOpenScreenPacket, ClientboundPingPacket, ClientboundPlayerAbilitiesPacket, ClientboundPlayerChatPacket, ClientboundPlayerCombatKillPacket, ClientboundPlayerInfoRemovePacket, ClientboundPlayerInfoUpdatePacket, ClientboundPlayerRotationPacket, ClientboundRecipeBookAddPacket, ClientboundRecipeBookRemovePacket, ClientboundRemoveMobEffectPacket, ClientboundResetScorePacket, ClientboundResourcePackPushPacket, ClientboundRotateHeadPacket, ClientboundSelectAdvancementsTabPacket, ClientboundServerLinksPacket, ClientboundSetActionBarTextPacket, ClientboundSetBorderLerpSizePacket, ClientboundSetBorderSizePacket, ClientboundSetBorderWarningDelayPacket, ClientboundSetBorderWarningDistancePacket, ClientboundSetCameraPacket, ClientboundSetChunkCacheRadiusPacket, ClientboundSetCursorItemPacket, ClientboundSetDisplayObjectivePacket, ClientboundSetEntityLinkPacket, ClientboundSetEntityMotionPacket, ClientboundSetEquipmentPacket, ClientboundSetExperiencePacket, ClientboundSetHealthPacket, ClientboundSetHeldSlotPacket, ClientboundSetObjectivePacket, ClientboundSetPassengersPacket, ClientboundSetPlayerInventoryPacket, ClientboundSetPlayerTeamPacket, ClientboundSetScorePacket, ClientboundSetSubtitleTextPacket, ClientboundSetTimePacket, ClientboundSetTitleTextPacket, ClientboundSetTitlesAnimationPacket, ClientboundShowDialogGamePacket, ClientboundSoundEntityPacket, ClientboundStartConfigurationPacket, ClientboundStopSoundPacket, ClientboundStoreCookiePacket, ClientboundSwingAnimationPacket, ClientboundSystemChatPacket, ClientboundTabListPacket, ClientboundTakeItemEntityPacket, ClientboundTickingStatePacket, ClientboundTickingStepPacket, ClientboundTransferPacket, ClientboundUpdateAdvancementsPacket, ClientboundUpdateAttributesPacket, ClientboundUpdateMobEffectPacket, ClientboundUpdateRecipesPacket, ClientboundUpdateTagsPacket,
}

/// The height of a block, as chunks have it
pub(super) fn shift_height(by: Shift, y: &mut i16) {
    let (_, new, _) = by.block((0, i32::from(*y), 0));
    *y = new as i16;
}

/// Only the axes that aren't relative to where it is now
fn shift_absolute(by: Shift, [x, y, z]: [&mut f64; 3], relatives: &PositionFlags) {
    let [new_x, new_y, new_z] = by.point([*x, *y, *z]);
    for (value, new, axis) in
        [(x, new_x, PositionElement::X), (y, new_y, PositionElement::Y), (z, new_z, PositionElement::Z)]
    {
        if !relatives.contains(axis) {
            *value = new;
        }
    }
}

fn shift_death(by: Shift, info: &mut PlayerSpawnInfo) {
    if let Some(death) = &mut info.last_death_pos {
        by.move_block(&mut death.position);
    }
}

fn shift_particle(by: Shift, particle: &mut Particle) {
    match &mut particle.data {
        ParticleData::Trail { target_x, target_y, target_z, .. } => by.move_point(target_x, target_y, target_z),
        ParticleData::Vibration { source: PositionSource::Block(position), .. } => by.move_block(position),
        ParticleData::Vibration { source: PositionSource::Entity { .. }, .. }
        | ParticleData::None
        | ParticleData::Block(_)
        | ParticleData::Geyser { .. }
        | ParticleData::GeyserBase { .. }
        | ParticleData::Power(_)
        | ParticleData::Dust { .. }
        | ParticleData::DustColorTransition { .. }
        | ParticleData::Spell { .. }
        | ParticleData::Color(_)
        | ParticleData::Item(_)
        | ParticleData::SculkCharge { .. }
        | ParticleData::Shriek(_)
        | ParticleData::CurrentDown { .. }
        | ParticleData::BubbleColumnUp { .. } => {}
    }
}

/// `Vector3` is where a display entity is drawn, seen from the entity.
pub(super) fn shift_metadata(by: Shift, entry: &mut EntityMetadataEntry) {
    use EntityMetadataValue as Value;
    match &mut entry.value {
        Value::BlockPos(position) | Value::OptionalBlockPos(Some(position)) => by.move_block(position),
        Value::OptionalGlobalPos(Some(position)) => by.move_block(&mut position.position),
        Value::Particle(particle) => shift_particle(by, particle),
        Value::Particles(particles) => particles.iter_mut().for_each(|particle| shift_particle(by, particle)),
        Value::OptionalBlockPos(None)
        | Value::OptionalGlobalPos(None)
        | Value::Byte(_)
        | Value::Int(_)
        | Value::Long(_)
        | Value::Float(_)
        | Value::String(_)
        | Value::Component(_)
        | Value::OptionalComponent(_)
        | Value::ItemStack(_)
        | Value::Boolean(_)
        | Value::Rotations { .. }
        | Value::Direction(_)
        | Value::OptionalUuid(_)
        | Value::BlockState(_)
        | Value::OptionalBlockState(_)
        | Value::VillagerData { .. }
        | Value::OptionalUnsignedInt(_)
        | Value::Pose(_)
        | Value::Variant { .. }
        | Value::PaintingVariant(_)
        | Value::SnifferState(_)
        | Value::ArmadilloState(_)
        | Value::CopperGolemState(_)
        | Value::WeatheringCopperState(_)
        | Value::Vector3 { .. }
        | Value::Quaternion { .. }
        | Value::ResolvableProfile(_)
        | Value::HumanoidArm(_)
        | Value::DyeColor(_) => {}
    }
}
