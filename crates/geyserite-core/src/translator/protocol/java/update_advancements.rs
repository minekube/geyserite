//! Java update advancements translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaUpdateAdvancementsTranslator.java
//!
//! Handles advancement updates from the Java server.

use std::collections::HashMap;

use crate::session::cache::{AdvancementDisplayData, AdvancementType, GeyserAdvancement};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Advancement display data from the Java server
#[derive(Debug, Clone)]
pub struct JavaAdvancementDisplayData {
    /// Title of the advancement
    pub title: String,
    /// Description of the advancement
    pub description: String,
    /// Whether this advancement is hidden until earned
    pub hidden: bool,
    /// Whether to show a toast notification
    pub show_toast: bool,
    /// The frame type (task, goal, challenge)
    pub advancement_type: JavaAdvancementType,
}

/// Java advancement frame types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaAdvancementType {
    Task,
    Goal,
    Challenge,
}

impl JavaAdvancementType {
    /// Convert to internal advancement type
    pub fn to_internal(&self) -> AdvancementType {
        match self {
            Self::Task => AdvancementType::Task,
            Self::Goal => AdvancementType::Goal,
            Self::Challenge => AdvancementType::Challenge,
        }
    }
}

/// Java advancement data
#[derive(Debug, Clone)]
pub struct JavaAdvancement {
    /// Advancement ID
    pub id: String,
    /// Parent advancement ID (None for root)
    pub parent_id: Option<String>,
    /// Display data (None for hidden/internal advancements)
    pub display_data: Option<JavaAdvancementDisplayData>,
    /// Requirements (outer list is AND, inner list is OR)
    pub requirements: Vec<Vec<String>>,
}

/// Java update advancements packet
#[derive(Debug, Clone)]
pub struct ClientboundUpdateAdvancementsPacket {
    /// Whether to reset/clear all advancements first
    pub reset: bool,
    /// New advancements to add
    pub advancements: Vec<JavaAdvancement>,
    /// Advancement IDs to remove
    pub removed_advancements: Vec<String>,
    /// Progress updates (advancement ID -> (criterion ID -> timestamp))
    pub progress: HashMap<String, HashMap<String, i64>>,
}

/// Translator for Java update advancements packets
pub struct JavaUpdateAdvancementsTranslator;

impl PacketTranslator<ClientboundUpdateAdvancementsPacket> for JavaUpdateAdvancementsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateAdvancementsPacket) {
        let advancements_cache = session.advancements_cache();

        // Clear existing advancements if reset is requested
        if packet.reset {
            advancements_cache.clear();
        }

        // Remove specified advancements
        for removed_id in &packet.removed_advancements {
            advancements_cache.remove_advancement(removed_id);
        }

        // Update progress
        for (advancement_id, progress) in packet.progress.clone() {
            advancements_cache.update_progress(&advancement_id, progress);
        }

        // Add new advancements. The Java server already evaluates visibility and only syncs
        // advancements the client should see - a hidden advancement is only sent once it is
        // completed. Filtering hidden ones out here made completed hidden advancements vanish
        // from the list once resynced (e.g. across a reconnect). Unearned hidden entries from
        // legacy servers are filtered when the form is built instead (see
        // `AdvancementsCache::build_form`). Ported from GeyserMC/Geyser@1e448d692 ("Fix: Keep
        // completed hidden advancements in the advancements list", #6616).
        for advancement in &packet.advancements {
            if let Some(ref display_data) = advancement.display_data {
                let geyser_advancement = GeyserAdvancement {
                    id: advancement.id.clone(),
                    parent_id: advancement.parent_id.clone(),
                    display_data: AdvancementDisplayData {
                        title: display_data.title.clone(),
                        description: display_data.description.clone(),
                        hidden: display_data.hidden,
                        advancement_type: display_data.advancement_type.to_internal(),
                    },
                    requirements: advancement.requirements.clone(),
                };
                advancements_cache.add_advancement(geyser_advancement);
            }
        }

        // Send toast notifications for newly earned advancements
        if !packet.reset {
            self.send_advancement_toasts(session, &packet);
        }

        tracing::trace!(
            "Updated advancements: {} added, {} removed, {} progress updates",
            packet.advancements.len(),
            packet.removed_advancements.len(),
            packet.progress.len()
        );
    }
}

impl JavaUpdateAdvancementsTranslator {
    pub fn new() -> Self {
        Self
    }

    /// Send toast notifications for earned advancements
    fn send_advancement_toasts(
        &self,
        session: &GeyserSession,
        packet: &ClientboundUpdateAdvancementsPacket,
    ) {
        use bedrock_protocol_rs::packet::ToastRequestPacket;

        let advancements_cache = session.advancements_cache();
        let stored_advancements = advancements_cache.stored_advancements.read();

        for advancement_id in packet.progress.keys() {
            if let Some(advancement) = stored_advancements.get(advancement_id) {
                // Check if advancement should show toast and is now earned
                if !advancement.display_data.hidden && advancements_cache.is_earned(advancement) {
                    // Get frame type name for the toast title
                    let frame_type = match advancement.display_data.advancement_type {
                        AdvancementType::Task => "task",
                        AdvancementType::Goal => "goal",
                        AdvancementType::Challenge => "challenge",
                    };

                    // Format: "Advancement Made!" or "Goal Reached!" or "Challenge Complete!"
                    let frame_title = match advancement.display_data.advancement_type {
                        AdvancementType::Task => format!("{}Advancement Made!", advancement.get_display_color()),
                        AdvancementType::Goal => format!("{}Goal Reached!", advancement.get_display_color()),
                        AdvancementType::Challenge => format!("{}Challenge Complete!", advancement.get_display_color()),
                    };

                    // Matches Java: `MessageTranslator.convertMessage(advancement.getDisplayData().getTitle(), session.locale())` -
                    // the title is stored as a JSON text-component string (decoded from the
                    // packet's NBT component) and only resolved to legacy Bedrock text here,
                    // at send time, using the session's locale.
                    let advancement_name = crate::translator::text::convert_message(
                        &advancement.display_data.title,
                        &session.locale(),
                    );
                    let toast_packet = ToastRequestPacket::new(frame_title, advancement_name);
                    session.send_packet(&toast_packet);

                    tracing::debug!(
                        "Sent advancement toast for: {} ({})",
                        advancement.id,
                        frame_type
                    );
                }
            }
        }
    }
}

impl Default for JavaUpdateAdvancementsTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundUpdateAdvancementsPacket {
            reset: false,
            advancements: vec![],
            removed_advancements: vec![],
            progress: HashMap::new(),
        };

        assert!(!packet.reset);
        assert!(packet.advancements.is_empty());
    }

    #[test]
    fn test_advancement_type_conversion() {
        assert_eq!(
            JavaAdvancementType::Task.to_internal(),
            AdvancementType::Task
        );
        assert_eq!(
            JavaAdvancementType::Goal.to_internal(),
            AdvancementType::Goal
        );
        assert_eq!(
            JavaAdvancementType::Challenge.to_internal(),
            AdvancementType::Challenge
        );
    }

    #[test]
    fn test_reset_packet() {
        let packet = ClientboundUpdateAdvancementsPacket {
            reset: true,
            advancements: vec![],
            removed_advancements: vec![],
            progress: HashMap::new(),
        };

        assert!(packet.reset);
    }
}
