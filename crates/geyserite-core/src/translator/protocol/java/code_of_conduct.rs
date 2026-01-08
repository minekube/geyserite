//! Java code of conduct translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java
//!
//! Handles code of conduct display from Java servers (1.21.5+).
//! Shows the server's rules/guidelines to players.

use geyserite_api::GeyserConnection;
use crate::session::cache::{FormResponse, FormValue};
use crate::session::{CustomFormElement, GeyserSession};
use crate::translator::PacketTranslator;

/// Java code of conduct packet
#[derive(Debug, Clone)]
pub struct ClientboundCodeOfConductPacket {
    /// The code of conduct text
    pub code_of_conduct: String,
}

/// Translator for Java code of conduct packets
pub struct JavaCodeOfConductTranslator;

impl PacketTranslator<ClientboundCodeOfConductPacket> for JavaCodeOfConductTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCodeOfConductPacket) {
        // Check if already accepted
        if session.has_accepted_code_of_conduct() {
            return;
        }

        // Show form to player asking them to accept
        show_code_of_conduct_form(session, &packet.code_of_conduct);
    }
}

/// Show a code of conduct form to the player
///
/// Based on Java's showCodeOfConductForm() method.
/// Uses a CustomForm with a label for the code text and a toggle for accepting.
fn show_code_of_conduct_form(session: &GeyserSession, code_of_conduct: &str) {
    // Build form elements:
    // 1. Label with the code of conduct text
    // 2. Toggle for accepting
    let elements = vec![
        CustomFormElement::label(code_of_conduct),
        CustomFormElement::toggle("I have read and accept the code of conduct", false),
    ];

    // Get an Arc to the session for use in the callback
    if let Some(session_arc) = session.get_arc() {
        let handler: Box<dyn Fn(FormResponse) + Send + Sync> = Box::new(move |response| {
            match response {
                FormResponse::CustomData(values) => {
                    // Element 0 is the label (null), element 1 is the toggle
                    if values.len() >= 2 {
                        if let FormValue::Bool(accepted) = &values[1] {
                            if *accepted {
                                // Player accepted the code of conduct
                                session_arc.accept_code_of_conduct();
                                tracing::info!("Player accepted the code of conduct");
                            } else {
                                // Player didn't accept - disconnect them
                                session_arc.disconnect("You must accept the server's code of conduct to play.");
                                tracing::info!("Player rejected the code of conduct - disconnecting");
                            }
                        }
                    }
                }
                FormResponse::Cancelled => {
                    // Player closed the form without responding - disconnect them
                    session_arc.disconnect("You must accept the server's code of conduct to play.");
                    tracing::info!("Player closed code of conduct form - disconnecting");
                }
                _ => {}
            }
        });

        let form_id = session.send_custom_form_with_handler("Server Code of Conduct", &elements, Some(handler));

        tracing::debug!(
            "Sent code of conduct form (id={}, {} chars)",
            form_id,
            code_of_conduct.len()
        );
    } else {
        // Fallback if session Arc not available - just show the form and auto-accept
        let form_id = session.send_custom_form("Server Code of Conduct", &elements);
        tracing::debug!(
            "Sent code of conduct form (id={}, {} chars) - auto-accepting (no session arc)",
            form_id,
            code_of_conduct.len()
        );
        session.accept_code_of_conduct();
    }
}

impl JavaCodeOfConductTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaCodeOfConductTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCodeOfConductPacket {
            code_of_conduct: "Be nice to others!".to_string(),
        };
        assert!(!packet.code_of_conduct.is_empty());
    }
}
