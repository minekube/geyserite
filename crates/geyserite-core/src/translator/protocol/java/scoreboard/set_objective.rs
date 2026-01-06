//! Java set objective translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetObjectiveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/scoreboard/JavaSetObjectiveTranslator.java
//!
//! This translator handles objective creation, updates, and removal.

use crate::session::cache::ObjectiveRenderType;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Objective action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveAction {
    /// Add a new objective
    Add,
    /// Remove an objective
    Remove,
    /// Update objective properties
    Update,
}

impl ObjectiveAction {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => ObjectiveAction::Add,
            1 => ObjectiveAction::Remove,
            2 => ObjectiveAction::Update,
            _ => ObjectiveAction::Add,
        }
    }
}

/// Java set objective packet
#[derive(Debug, Clone)]
pub struct ClientboundSetObjectivePacket {
    /// Objective name (identifier)
    pub name: String,
    /// Action to perform
    pub action: ObjectiveAction,
    /// Display name (for Add/Update)
    pub display_name: Option<String>,
    /// Render type (for Add/Update)
    pub render_type: Option<ObjectiveRenderType>,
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
                    tracing::warn!("Tried to register duplicate objective: {}", packet.name);
                    return;
                }

                // Update properties if provided
                if let (Some(display_name), Some(render_type)) =
                    (packet.display_name.as_ref(), packet.render_type)
                {
                    scoreboard.update_objective(&packet.name, |obj| {
                        obj.update_properties(display_name.clone(), render_type);
                    });
                }
            }
            ObjectiveAction::Update => {
                // Update the objective properties
                if let (Some(display_name), Some(render_type)) =
                    (packet.display_name.as_ref(), packet.render_type)
                {
                    scoreboard.update_objective(&packet.name, |obj| {
                        obj.update_properties(display_name.clone(), render_type);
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

        tracing::debug!(
            "Objective {:?}: {} (display: {:?})",
            packet.action,
            packet.name,
            packet.display_name
        );
    }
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
        assert_eq!(ObjectiveAction::from_id(0), ObjectiveAction::Add);
        assert_eq!(ObjectiveAction::from_id(1), ObjectiveAction::Remove);
        assert_eq!(ObjectiveAction::from_id(2), ObjectiveAction::Update);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSetObjectivePacket {
            name: "kills".to_string(),
            action: ObjectiveAction::Add,
            display_name: Some("Kills".to_string()),
            render_type: Some(ObjectiveRenderType::Integer),
        };

        assert_eq!(packet.name, "kills");
        assert_eq!(packet.action, ObjectiveAction::Add);
    }
}
