//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAddEntityTranslator.java
//! Ported from: org/geysermc/geyser/entity/spawn/EntitySpawnContext.java

use std::sync::{Arc, LazyLock};

use geyserite_api::{EventBus, GeyserEntity, ServerSpawnEntityEvent};
use geyserite_protocol_java::packets::clientbound::ObjectData;

pub use geyserite_protocol_java::packets::clientbound::ClientboundAddEntityPacket;

use crate::entity::class::living::{FrostbiteEntity, WardenEntity};
use crate::entity::class::projectile::FishingHookEntity;
use crate::entity::class::{Cx, FallingBlockEntity, HangingEntity, PlayerClass};
use crate::entity::{
    vanilla_definition, Entity, EntityApiView, JavaEntityType, NetworkEntity, PlayerEntity, Pose, SpawnContext,
    ENTITY_DEFINITIONS,
};
use crate::geyser::Geyser;
use crate::session::{GeyserSession, SessionConnection};
use crate::skin::manager::request_and_handle_skin_and_cape;
use crate::skin::Avatar;
use crate::text::GeyserLocale;
use crate::translator::PacketTranslator;

#[derive(Default)]
pub struct JavaAddEntityTranslator;

impl PacketTranslator<ClientboundAddEntityPacket> for JavaAddEntityTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAddEntityPacket) {
        let Some(definition) = ENTITY_DEFINITIONS.get_by_id(packet.entity_type) else {
            tracing::debug!("There is no entity on Bedrock for the Java type {}", packet.entity_type);
            return;
        };
        let player = session.player_entity();
        if player.removed_player_vehicle_id() == Some(packet.entity_id) {
            player.set_removed_player_vehicle_id(None);
        }

        let mut context = SpawnContext::from_packet(definition, &packet);
        if definition.entity_type == JavaEntityType::Player {
            spawn_player(session, context);
            return;
        }

        let version = session.protocol_version();
        context.bedrock_definition = vanilla_definition(definition.identifier_for(version));
        let Some(shared) = session.get_arc() else { return };
        let mut event = ServerSpawnEntityEvent::new(
            Box::new(SessionConnection::new(shared)),
            packet.entity_id,
            packet.uuid,
            definition,
            context.bedrock_definition.clone(),
        );
        Geyser::instance().event_bus().fire(&mut event);
        let Some(bedrock_definition) = event.definition().filter(|_| !event.is_cancelled()) else {
            tracing::debug!("An extension cancelled the spawn of the entity {}", definition.identifier_for(version));
            return;
        };
        context.bedrock_definition = bedrock_definition.clone();

        // Java clients only show the hook of a player, as the line needs one
        let hook_owner = match packet.data {
            ObjectData::Projectile { owner_id } if definition.entity_type == JavaEntityType::FishingBobber => {
                let owner = session.get_entity_by_java_id(owner_id);
                let owner = owner.filter(|owner| owner.as_entity().class().is::<PlayerClass>());
                let Some(owner) = owner else { return };
                Some(owner.geyser_id())
            }
            _ => None,
        };

        let entity = NetworkEntity::new(session, context);
        let cx = Cx::new(session, entity.as_ref());
        let class = cx.class();
        if let (Some(hook), Some(owner)) = (class.find::<FishingHookEntity>(), hook_owner) {
            hook.set_owner(cx, owner);
        }
        match packet.data {
            ObjectData::FallingBlock { block_state, .. } => {
                if let Some(falling_block) = class.find::<FallingBlockEntity>() {
                    falling_block.set_block(cx, block_state);
                }
            }
            ObjectData::Direction(direction) if class.is::<HangingEntity>() => class.set_direction(cx, direction),
            ObjectData::Warden { emerging: true } if class.is::<WardenEntity>() => class.set_pose(cx, Pose::Emerging),
            _ => {}
        }
        // A swing of a frostbite that just threw one is a throw
        if let (JavaEntityType::IceBall, ObjectData::Projectile { owner_id }) = (definition.entity_type, &packet.data) {
            let owner = session.get_entity_by_java_id(*owner_id);
            if let Some(frostbite) =
                owner.as_ref().and_then(|owner| owner.as_entity().class().find::<FrostbiteEntity>())
            {
                frostbite.mark_ranged_attack();
            }
        }
        let entity: Arc<dyn Entity> = entity;
        let view: Arc<dyn GeyserEntity> = Arc::new(EntityApiView::other(session, entity.clone()));
        event.invoke_pre_spawn_consumers(&view);
        session.spawn_entity(&entity);
    }
}

pub(crate) fn log_unlisted_player(uuid: impl std::fmt::Display) {
    let uuid = uuid.to_string();
    tracing::error!("{}", GeyserLocale::get_locale_string_log_args("geyser.entity.player.failed_list", &[&uuid]));
}

/// The system property `Geyser.ShowPlayerListLogs` in Java
static SHOW_PLAYER_LIST_LOGS: LazyLock<bool> =
    LazyLock::new(|| crate::config::is_on("GEYSER_SHOW_PLAYER_LIST_LOGS", true));

/// Players must be in the player list before they can be spawned.
fn spawn_player(session: &GeyserSession, context: SpawnContext) {
    let own = session.player_entity();
    let player = if context.uuid == own.uuid() {
        // The server shows a fake version of the own player
        let geyser_id = session.entity_cache().read().next_entity_id();
        Arc::new(PlayerEntity::new(geyser_id, own.uuid(), Some(session.username()), own.textures()))
    } else {
        let player = session.entity_cache().read().spawnable_player(&context.uuid);
        let Some((player, is_new)) = player else {
            if *SHOW_PLAYER_LIST_LOGS {
                log_unlisted_player(crate::privacy::runtime_detail(&context.uuid));
            }
            return;
        };
        if is_new {
            session.scoreboard().player_entity_created(session, &player);
        }
        player
    };
    player.set_entity_id(context.java_id);
    player.set_position(context.position);
    player.set_motion(context.motion);
    player.set_rotation(context.rotation.yaw, context.rotation.pitch, context.rotation.head_yaw);
    player.send_player(session);
    request_and_handle_skin_and_cape(session, Avatar::player(&player));
}
