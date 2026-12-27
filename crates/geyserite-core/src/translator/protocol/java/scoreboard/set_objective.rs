//! Java set objective translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetObjectiveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetObjectiveTranslator.java
//!
//! This translator handles objective creation, updates, and removal.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use std::fmt::Debug;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::{ClientboundSetObjectivePacket, ObjectiveAction, ScoreType};

/// Translator for Java set objective packets
pub struct JavaSetObjectiveTranslator;

impl PacketTranslator<ClientboundSetObjectivePacket> for JavaSetObjectiveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetObjectivePacket) {
        log_objective_packet(
            packet.action,
            packet.name.len(),
            packet.display_name.as_deref().map_or(0, str::len),
        );

        let update = session.world_cache().scoreboard_session().count_packet();
        let mut scoreboard = session.scoreboard();
        if packet.action == ObjectiveAction::Add && !scoreboard.register_new_objective(&packet.name) {
            log_duplicate_objective(packet.name.len());
            return;
        }

        let displayed = match (packet.action, packet.display_name, packet.score_type) {
            (ObjectiveAction::Remove, ..) => scoreboard.remove_objective(&packet.name),
            (_, Some(display_name), Some(score_type)) => {
                let format = packet.number_format;
                scoreboard.update_objective(session, &packet.name, &display_name, score_type, format);
                scoreboard.objective(&packet.name).is_some_and(crate::scoreboard::Objective::has_display_slot)
            }
            // Only a removal comes without a display name and a type
            _ => return,
        };

        // Above the packet threshold the ScoreboardUpdater does it
        if displayed && update {
            scoreboard.on_update(session);
        }
    }
}

/// Objective and display components are server-provided free-form text, not diagnostics.
pub(crate) fn log_duplicate_objective(objective_len: usize) {
    if *crate::scoreboard::SHOW_SCOREBOARD_LOGS {
        tracing::warn!("An objective with the same name already exists! Ignoring new objective! (objective_len={objective_len})");
    }
}

pub(crate) fn log_objective_packet(
    action: impl Debug,
    objective_len: usize,
    display_len: usize,
) {
    tracing::debug!(
        "Objective action={action:?} objective_len={objective_len} display_len={display_len}"
    );
}

impl JavaSetObjectiveTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetObjectiveTranslator {
    fn default() -> Self {
        Self::new()
    }
}
