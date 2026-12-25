//! Java set objective translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetObjectiveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetObjectiveTranslator.java
//!
//! This translator handles objective creation, updates, and removal.

use crate::session::cache::ObjectiveRenderType;
use super::set_score::fixed_format;
use crate::session::GeyserSession;
use crate::translator::text::convert_message_raw;
use crate::translator::PacketTranslator;
use std::fmt::Debug;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::{
    ClientboundSetObjectivePacket, ObjectiveAction, ScoreType,
};

/// Convert protocol ScoreType to session cache ObjectiveRenderType
fn convert_score_type(score_type: ScoreType) -> ObjectiveRenderType {
    match score_type {
        ScoreType::Integer => ObjectiveRenderType::Integer,
        ScoreType::Hearts => ObjectiveRenderType::Hearts,
    }
}

/// Convert a Java objective component to the Bedrock scoreboard string format.
///
/// Bedrock treats percent signs as format placeholders in scoreboard objective text, so each
/// literal percent must be escaped once. Matches Java's `Objective.updateProperties`.
fn objective_display_name(display_name: &str, locale: &str) -> String {
    convert_message_raw(display_name, locale).replace('%', "%%")
}

/// Translator for Java set objective packets
pub struct JavaSetObjectiveTranslator;

impl PacketTranslator<ClientboundSetObjectivePacket> for JavaSetObjectiveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetObjectivePacket) {
        let scoreboard = session.scoreboard();

        match packet.action {
            ObjectiveAction::Add => {
                // Register the new objective
                if !scoreboard.register_objective(&packet.name) {
                    log_duplicate_objective(packet.name.len());
                    return;
                }

                // Update properties if provided
                if let (Some(display_name), Some(score_type)) =
                    (packet.display_name.as_ref(), packet.score_type)
                {
                    let render_type = convert_score_type(score_type);
                    let display_name = objective_display_name(display_name, &session.locale());
                    let format = fixed_format(packet.number_format.as_ref(), &session.locale());
                    scoreboard.update_objective(&packet.name, |obj| {
                        obj.update_properties(display_name, render_type, format);
                    });
                }
            }
            ObjectiveAction::Update => {
                // Update the objective properties
                if let (Some(display_name), Some(score_type)) =
                    (packet.display_name.as_ref(), packet.score_type)
                {
                    let render_type = convert_score_type(score_type);
                    let display_name = objective_display_name(display_name, &session.locale());
                    let format = fixed_format(packet.number_format.as_ref(), &session.locale());
                    scoreboard.update_objective(&packet.name, |obj| {
                        obj.update_properties(display_name, render_type, format);
                    });
                }

                // Trigger update if objective has a display slot
                if let Some(obj) = scoreboard.get_objective(&packet.name) {
                    if obj.has_display_slot() {
                        scoreboard.on_update(session);
                    }
                }
            }
            ObjectiveAction::Remove => {
                // Check if objective has a display slot before removing
                let needs_update = scoreboard
                    .get_objective(&packet.name)
                    .map(|obj| obj.has_display_slot())
                    .unwrap_or(false);

                scoreboard.remove_objective(&packet.name);

                if needs_update {
                    scoreboard.on_update(session);
                }
            }
        }

        log_objective_packet(
            packet.action,
            packet.name.len(),
            packet.display_name.as_deref().map_or(0, str::len),
        );
    }
}

/// Objective and display components are server-provided free-form text, not diagnostics.
pub(crate) fn log_duplicate_objective(objective_len: usize) {
    tracing::warn!("Tried to register duplicate objective (objective_len={objective_len})");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_objective_action_from_id() {
        assert_eq!(ObjectiveAction::from_id(0), Some(ObjectiveAction::Add));
        assert_eq!(ObjectiveAction::from_id(1), Some(ObjectiveAction::Remove));
        assert_eq!(ObjectiveAction::from_id(2), Some(ObjectiveAction::Update));
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetObjectivePacket {
            name: "kills".to_string(),
            action: ObjectiveAction::Add,
            display_name: Some("Kills".to_string()),
            score_type: Some(ScoreType::Integer),
            number_format: None,
        };

        assert_eq!(packet.name, "kills");
        assert_eq!(packet.action, ObjectiveAction::Add);
    }

    #[test]
    fn objective_display_name_converts_components_and_escapes_percent_signs() {
        assert_eq!(
            objective_display_name(r#"{"text":"Progress: 50%"}"#, "en_us"),
            "Progress: 50%%"
        );
    }

    #[test]
    fn test_score_type_conversion() {
        assert_eq!(convert_score_type(ScoreType::Integer), ObjectiveRenderType::Integer);
        assert_eq!(convert_score_type(ScoreType::Hearts), ObjectiveRenderType::Hearts);
    }
}
