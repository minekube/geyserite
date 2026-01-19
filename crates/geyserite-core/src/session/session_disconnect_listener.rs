//! Session disconnect listener for user-friendly disconnect messages
//!
//! Ported from: org/geysermc/geyser/session/SessionDisconnectListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/SessionDisconnectListener.java

use crate::event::r#type::SessionDisconnectEventImpl;
use geyserite_api::util::PlatformType;

// Placeholder types for session disconnect handling.
// TODO: Replace with actual GeyserSession when on_session_disconnect is wired up.
#[allow(dead_code)]
struct GeyserSessionPlaceholder;

#[allow(dead_code)]
impl GeyserSessionPlaceholder {
    fn locale(&self) -> &str {
        "en_us"
    }

    fn geyser(&self) -> &GeyserImplPlaceholder {
        &GeyserImplPlaceholder
    }
}

#[allow(dead_code)]
struct GeyserImplPlaceholder;

#[allow(dead_code)]
impl GeyserImplPlaceholder {
    fn platform_type(&self) -> PlatformType {
        PlatformType::Standalone
    }
}

// Placeholder for Component types
#[derive(Debug, Clone)]
pub enum Component {
    Text { content: String, children: Vec<Component> },
    Translatable { key: String },
}

impl Component {
    pub fn is_translatable(&self) -> bool {
        matches!(self, Component::Translatable { .. })
    }

    pub fn is_text(&self) -> bool {
        matches!(self, Component::Text { .. })
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Component::Translatable { key } => Some(key),
            _ => None,
        }
    }

    pub fn content(&self) -> Option<&str> {
        match self {
            Component::Text { content, .. } => Some(content),
            _ => None,
        }
    }

    pub fn children(&self) -> &[Component] {
        match self {
            Component::Text { children, .. } => children,
            _ => &[],
        }
    }
}

/// Geyser's internal listener to modify disconnection messages for user-friendly messages.
///
/// By listening to the event instead of firing the event with the changed message,
/// third-party users are able to see the original disconnection message.
pub struct SessionDisconnectListener;

impl SessionDisconnectListener {
    /// Handles a session disconnect event
    pub fn on_session_disconnect(_event: &mut SessionDisconnectEventImpl) {
        // TODO: implement SessionDisconnectEventImpl methods:
        // - reason_component()
        // - connection()
        // - set_disconnect_reason()

        // let disconnect_reason = event.reason_component();
        // let _session = event.connection();
        // ...
    }

    /// Converts a component message to a string
    // TODO: Wire up when MessageTranslator is ported
    #[allow(dead_code)]
    fn convert_message(_component: &Component, _locale: &str) -> String {
        // TODO: implement MessageTranslator::convertMessage
        "Disconnect message".to_string()
    }

    /// Tests if the disconnect reason is due to an outdated server
    // TODO: Call from on_session_disconnect when fully implemented
    #[allow(dead_code)]
    fn test_for_outdated_server(disconnect_reason: &Component) -> bool {
        if let Some(key) = disconnect_reason.key() {
            return key == "multiplayer.disconnect.incompatible"
                || key == "multiplayer.disconnect.outdated_client"
                || key == "multiplayer.disconnect.outdated_server"
                || key.starts_with("Outdated server!");
        }

        if let Some(content) = disconnect_reason.content() {
            if content.starts_with("Outdated server!") {
                return true;
            }

            for child in disconnect_reason.children() {
                if let Some(child_content) = child.content() {
                    if child_content.starts_with("Outdated server!") {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Tests if the disconnect reason is due to a missing profile public key
    // TODO: Call from on_session_disconnect when fully implemented
    #[allow(dead_code)]
    fn test_for_missing_profile_public_key(disconnect_reason: &Component) -> bool {
        disconnect_reason.key() == Some("multiplayer.disconnect.missing_public_key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_outdated_server_detection() {
        let comp = Component::Translatable {
            key: "multiplayer.disconnect.incompatible".to_string(),
        };
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));

        let comp = Component::Translatable {
            key: "multiplayer.disconnect.outdated_server".to_string(),
        };
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));

        let comp = Component::Text {
            content: "Outdated server! 1.19".to_string(),
            children: vec![],
        };
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));

        let comp = Component::Translatable {
            key: "multiplayer.disconnect.kicked".to_string(),
        };
        assert!(!SessionDisconnectListener::test_for_outdated_server(
            &comp
        ));
    }

    #[test]
    fn test_missing_public_key_detection() {
        let comp = Component::Translatable {
            key: "multiplayer.disconnect.missing_public_key".to_string(),
        };
        assert!(
            SessionDisconnectListener::test_for_missing_profile_public_key(&comp)
        );

        let comp = Component::Translatable {
            key: "multiplayer.disconnect.kicked".to_string(),
        };
        assert!(
            !SessionDisconnectListener::test_for_missing_profile_public_key(&comp)
        );
    }
}
