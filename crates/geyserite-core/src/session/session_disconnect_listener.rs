//! Session disconnect listener for user-friendly disconnect messages
//!
//! Ported from: org/geysermc/geyser/session/SessionDisconnectListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/SessionDisconnectListener.java
//!
//! This module modifies disconnection messages to be more user-friendly.
//! By listening to the event instead of firing the event with the changed message,
//! third-party users are able to see the original disconnection message.

use std::sync::Arc;

use geyserite_api::util::PlatformType;

use crate::network::protocol;
use crate::session::GeyserSession;
use crate::text::geyser_locale::GeyserLocale;
use crate::text::MinecraftLocale;

/// Message translator for converting components to localized strings
struct MessageTranslator;

impl MessageTranslator {
    /// Convert a DisconnectComponent to a localized string
    ///
    /// For translatable components, looks up the translation in Minecraft's locale files.
    /// For text components, returns the content directly.
    fn convert_message(component: &DisconnectComponent, locale: &str) -> String {
        match component {
            DisconnectComponent::Translatable { key } => {
                // Look up the translation from Minecraft locale
                // Returns the key itself if no translation found
                MinecraftLocale::get_locale_string(key, locale)
            }
            DisconnectComponent::Text { content, children } => {
                if children.is_empty() {
                    content.clone()
                } else {
                    // Combine content with translated children
                    let mut result = content.clone();
                    for child in children {
                        result.push_str(&Self::convert_message(child, locale));
                    }
                    result
                }
            }
        }
    }
}

/// Text component for disconnect messages
///
/// Represents either a translatable message (with a translation key) or
/// a literal text message (with content and optional children).
#[derive(Debug, Clone)]
pub enum DisconnectComponent {
    /// A translatable component with a key that maps to a localized string
    Translatable { key: String },
    /// A text component with literal content and optional children
    Text {
        content: String,
        children: Vec<DisconnectComponent>,
    },
}

impl DisconnectComponent {
    /// Create a translatable component
    pub fn translatable(key: impl Into<String>) -> Self {
        Self::Translatable { key: key.into() }
    }

    /// Create a text component
    pub fn text(content: impl Into<String>) -> Self {
        Self::Text {
            content: content.into(),
            children: Vec::new(),
        }
    }

    /// Create a text component with children
    pub fn text_with_children(content: impl Into<String>, children: Vec<DisconnectComponent>) -> Self {
        Self::Text {
            content: content.into(),
            children,
        }
    }

    /// Check if this is a translatable component
    pub fn is_translatable(&self) -> bool {
        matches!(self, Self::Translatable { .. })
    }

    /// Check if this is a text component
    pub fn is_text(&self) -> bool {
        matches!(self, Self::Text { .. })
    }

    /// Get the translation key if this is a translatable component
    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Translatable { key } => Some(key),
            _ => None,
        }
    }

    /// Get the content if this is a text component
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::Text { content, .. } => Some(content),
            _ => None,
        }
    }

    /// Get the children if this is a text component
    pub fn children(&self) -> &[DisconnectComponent] {
        match self {
            Self::Text { children, .. } => children,
            _ => &[],
        }
    }
}

/// Session disconnect event for internal processing
///
/// Contains the disconnect reason and session reference.
/// This is the internal implementation that stores the Component.
pub struct SessionDisconnectEventImpl {
    /// Reference to the disconnecting session
    session: Arc<GeyserSession>,
    /// The original disconnect reason as a component
    reason_component: DisconnectComponent,
    /// The disconnect reason as a string (may be modified by listeners)
    disconnect_reason: String,
}

impl SessionDisconnectEventImpl {
    /// Create a new session disconnect event
    pub fn new(session: Arc<GeyserSession>, reason_component: DisconnectComponent) -> Self {
        // Convert the component to a string for the initial disconnect reason
        let locale = session.locale();
        let disconnect_reason = crate::translator::text::convert_to_plain_text(
            &MessageTranslator::convert_message(&reason_component, &locale),
        );
        Self {
            session,
            reason_component,
            disconnect_reason,
        }
    }

    /// Get the session connection
    pub fn connection(&self) -> &Arc<GeyserSession> {
        &self.session
    }

    /// Get the reason component
    pub fn reason_component(&self) -> &DisconnectComponent {
        &self.reason_component
    }

    /// Get the current disconnect reason string
    pub fn disconnect_reason(&self) -> &str {
        &self.disconnect_reason
    }

    /// Set the disconnect reason string
    ///
    /// This allows listeners to modify the message shown to the user.
    pub fn set_disconnect_reason(&mut self, reason: impl Into<String>) {
        self.disconnect_reason = reason.into();
    }
}

/// Geyser's internal listener to modify disconnection messages for user-friendly messages.
///
/// By listening to the event instead of firing the event with the changed message,
/// third-party users are able to see the original disconnection message.
pub struct SessionDisconnectListener;

impl SessionDisconnectListener {
    /// Handles a session disconnect event
    ///
    /// Modifies the disconnect message if it's due to:
    /// - Outdated server (provides version info and suggestions)
    /// - Missing profile public key (provides instructions to fix)
    pub fn on_session_disconnect(event: &mut SessionDisconnectEventImpl) {
        let disconnect_reason = event.reason_component();
        let session = event.connection();
        let locale = session.locale();

        let server_disconnect_message =
            MessageTranslator::convert_message(disconnect_reason, &locale);

        if Self::test_for_outdated_server(disconnect_reason) {
            // For standalone mode, always use server message
            // Proxy platforms (BungeeCord, Velocity) would use "geyser.network.remote.outdated.proxy"
            // but we only support standalone mode
            let platform = PlatformType::Standalone;
            let outdated_type = if matches!(
                platform,
                PlatformType::BungeeCord | PlatformType::Velocity
            ) {
                "geyser.network.remote.outdated.proxy"
            } else {
                "geyser.network.remote.outdated.server"
            };

            // Get the supported Java version from GameProtocol
            let java_version = protocol::java_versions()
                .first()
                .copied()
                .unwrap_or(geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION)
                .to_string();

            let outdated_msg = GeyserLocale::get_player_locale_string(outdated_type, &locale, &[&java_version]);
            let original_msg = GeyserLocale::get_player_locale_string(
                "geyser.network.remote.original_disconnect_message",
                &locale,
                &[&server_disconnect_message],
            );

            event.set_disconnect_reason(format!("{}\n{}", outdated_msg, original_msg));
        } else if Self::test_for_missing_profile_public_key(disconnect_reason) {
            let original_msg = GeyserLocale::get_player_locale_string(
                "geyser.network.remote.original_disconnect_message",
                &locale,
                &[&server_disconnect_message],
            );

            event.set_disconnect_reason(format!(
                "Please set `enforce-secure-profile` to `false` in server.properties for Bedrock players to be able to connect.\n{}",
                original_msg
            ));
        }
    }

    /// Tests if the disconnect reason is due to an outdated server
    ///
    /// Checks for various formats used by different server implementations:
    /// - Translatable keys: multiplayer.disconnect.incompatible, outdated_client, outdated_server
    /// - Text starting with "Outdated server!" (vanilla/Paper)
    fn test_for_outdated_server(disconnect_reason: &DisconnectComponent) -> bool {
        if let Some(key) = disconnect_reason.key() {
            return key == "multiplayer.disconnect.incompatible"
                // Seen with Velocity 1.18 rejecting a 1.19 client
                || key == "multiplayer.disconnect.outdated_client"
                // Legacy string (starting from at least 1.15.2)
                || key == "multiplayer.disconnect.outdated_server"
                // Reproduced on 1.15.2 server with ViaVersion 4.0.0-21w20a with 1.18.2 Java client
                || key.starts_with("Outdated server!");
        }

        if let Some(content) = disconnect_reason.content() {
            // Reproduced with vanilla 1.8.8 server and 1.18.2 Java client
            if content.starts_with("Outdated server!") {
                return true;
            }

            // Check children (reproduced on Paper 1.17.1)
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
    ///
    /// This happens when the server has `enforce-secure-profile=true` in server.properties.
    fn test_for_missing_profile_public_key(disconnect_reason: &DisconnectComponent) -> bool {
        disconnect_reason.key() == Some("multiplayer.disconnect.missing_public_key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_outdated_server_detection_incompatible() {
        let comp = DisconnectComponent::translatable("multiplayer.disconnect.incompatible");
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));
    }

    #[test]
    fn test_outdated_server_detection_outdated_server() {
        let comp = DisconnectComponent::translatable("multiplayer.disconnect.outdated_server");
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));
    }

    #[test]
    fn test_outdated_server_detection_outdated_client() {
        let comp = DisconnectComponent::translatable("multiplayer.disconnect.outdated_client");
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));
    }

    #[test]
    fn test_outdated_server_detection_text() {
        let comp = DisconnectComponent::text("Outdated server! 1.19");
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));
    }

    #[test]
    fn test_outdated_server_detection_child() {
        let comp = DisconnectComponent::text_with_children(
            "Connection refused",
            vec![DisconnectComponent::text("Outdated server! Running 1.18")],
        );
        assert!(SessionDisconnectListener::test_for_outdated_server(&comp));
    }

    #[test]
    fn test_outdated_server_detection_false() {
        let comp = DisconnectComponent::translatable("multiplayer.disconnect.kicked");
        assert!(!SessionDisconnectListener::test_for_outdated_server(&comp));
    }

    #[test]
    fn test_missing_public_key_detection() {
        let comp = DisconnectComponent::translatable("multiplayer.disconnect.missing_public_key");
        assert!(SessionDisconnectListener::test_for_missing_profile_public_key(&comp));
    }

    #[test]
    fn test_missing_public_key_detection_false() {
        let comp = DisconnectComponent::translatable("multiplayer.disconnect.kicked");
        assert!(!SessionDisconnectListener::test_for_missing_profile_public_key(&comp));
    }

    #[test]
    fn test_disconnect_component_translatable() {
        let comp = DisconnectComponent::translatable("test.key");
        assert!(comp.is_translatable());
        assert!(!comp.is_text());
        assert_eq!(comp.key(), Some("test.key"));
        assert_eq!(comp.content(), None);
    }

    #[test]
    fn test_disconnect_component_text() {
        let comp = DisconnectComponent::text("Hello world");
        assert!(!comp.is_translatable());
        assert!(comp.is_text());
        assert_eq!(comp.key(), None);
        assert_eq!(comp.content(), Some("Hello world"));
        assert!(comp.children().is_empty());
    }
}
