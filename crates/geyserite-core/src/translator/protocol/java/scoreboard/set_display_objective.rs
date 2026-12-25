//! Java set display objective translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetDisplayObjectiveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetDisplayObjectiveTranslator.java
//!
//! This translator handles setting which objective is displayed in a specific slot.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::fmt::Debug;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundSetDisplayObjectivePacket;

/// Translator for Java set display objective packets
pub struct JavaSetDisplayObjectiveTranslator;

impl PacketTranslator<ClientboundSetDisplayObjectivePacket> for JavaSetDisplayObjectiveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetDisplayObjectivePacket) {
        let position = packet.position;
        log_display_objective(position, packet.name.len(), packet.name.is_empty());

        let update = session.world_cache().scoreboard_session().count_packet();
        let mut scoreboard = session.scoreboard();
        scoreboard.display_objective(session, &packet.name, position);

        // Above the packet threshold the ScoreboardUpdater does it
        if update {
            scoreboard.on_update(session);
        }
    }
}

pub(crate) fn log_display_objective(
    position: impl Debug,
    objective_len: usize,
    cleared: bool,
) {
    tracing::debug!("Display objective position={position:?} objective_len={objective_len} cleared={cleared}");
}

impl JavaSetDisplayObjectiveTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetDisplayObjectiveTranslator {
    fn default() -> Self {
        Self::new()
    }
}
