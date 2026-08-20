//! Java set camera translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetCameraTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaSetCameraTranslator.java
//!
//! Translates `ClientboundSetCameraPacket` - the server putting a client into (or out of)
//! spectate-an-entity mode - into the Bedrock "ride-along" camera lock. See
//! `crate::entity::spectate::EntitySpectateHelper` for the actual camera/visibility logic this
//! dispatches into.

use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::ClientboundSetCameraPacket;

use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::Entity;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java set camera translator
///
/// Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaSetCameraTranslator.java
pub struct JavaSetCameraTranslator;

impl PacketTranslator<ClientboundSetCameraPacket> for JavaSetCameraTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetCameraPacket) {
        // Java: `Entity target = session.getEntityCache().getEntityByJavaId(packet.getCameraEntityId());
        // if (target == null || target == session.getPlayerEntity()) { stop } else { start }`
        //
        // This port's entity cache doesn't hold the session's own player entity as an
        // `Arc<dyn Entity>` (it's a separate, non-cached `SessionPlayerEntity` field - see
        // `GeyserSession::player_entity()`/`is_session_player()`), so the "target is the local
        // player" check is done directly against the Java entity ID instead of an identity
        // comparison against a cache lookup result.
        if session.is_session_player(packet.camera_entity_id) {
            EntitySpectateHelper::stop(session);
            return;
        }

        let target: Option<Arc<dyn Entity>> = session
            .entity_cache()
            .read()
            .get_entity_by_java_id(packet.camera_entity_id);

        match target {
            Some(target) => EntitySpectateHelper::start(session, target),
            None => EntitySpectateHelper::stop(session),
        }
    }
}

// See `crate::network::java_handler::dispatch_tests::set_camera_is_registered_at_the_id_dispatch_depends_on`
// for the regression test proving `ClientboundSetCameraPacket` resolves to the exact
// clientbound ID `JavaPacketHandler::handle_packet`'s dispatch branch for this translator
// compares against (the "ported but never wired" bug class this project's CLAUDE.md warns
// about) - constructing `JavaSetCameraTranslator` directly in a unit test here would not prove
// real dispatch reachability, since that requires a live `GeyserSession`/`Connection`.
