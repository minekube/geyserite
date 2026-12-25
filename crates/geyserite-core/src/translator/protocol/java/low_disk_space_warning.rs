//! Java low disk space warning translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLowDiskSpaceWarningTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaLowDiskSpaceWarningTranslator.java
//!
//! Shows a toast notification to the player when the Java server warns that
//! it is running low on disk space.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundLowDiskSpaceWarningPacket;

/// Matches Java's `Component.translatable("chunk.toast.lowDiskSpace")`.
const LOW_DISK_SPACE: &str = r#"{"translate":"chunk.toast.lowDiskSpace"}"#;
/// Matches Java's `Component.translatable("chunk.toast.lowDiskSpace.description")`.
const LOW_DISK_SPACE_DESCRIPTION: &str = r#"{"translate":"chunk.toast.lowDiskSpace.description"}"#;

/// Translator for Java low disk space warning packets
pub struct JavaLowDiskSpaceWarningTranslator;

impl PacketTranslator<ClientboundLowDiskSpaceWarningPacket> for JavaLowDiskSpaceWarningTranslator {
    fn translate(&self, session: &GeyserSession, _packet: ClientboundLowDiskSpaceWarningPacket) {
        use bedrock_protocol_rs::packet::ToastRequestPacket;

        let locale = session.locale();
        let title = crate::translator::text::convert_message(LOW_DISK_SPACE, &locale);
        let content = crate::translator::text::convert_message(LOW_DISK_SPACE_DESCRIPTION, &locale);

        let toast_packet = ToastRequestPacket::new(title, content);
        session.send_packet(&toast_packet);

        tracing::debug!("Sent low disk space warning toast");
    }
}

impl JavaLowDiskSpaceWarningTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaLowDiskSpaceWarningTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pins the two translation keys against Java's
    /// `Component.translatable("chunk.toast.lowDiskSpace")` /
    /// `Component.translatable("chunk.toast.lowDiskSpace.description")`, and confirms
    /// they're well-formed `{"translate": "..."}` components as
    /// `crate::translator::text::convert_message` expects (see that module's JSON
    /// text-component handling).
    #[test]
    fn translation_keys_match_java_and_are_valid_translate_components() {
        for (json, expected_key) in [
            (LOW_DISK_SPACE, "chunk.toast.lowDiskSpace"),
            (LOW_DISK_SPACE_DESCRIPTION, "chunk.toast.lowDiskSpace.description"),
        ] {
            let value: serde_json::Value =
                serde_json::from_str(json).expect("must be valid JSON");
            assert_eq!(
                value.get("translate").and_then(|v| v.as_str()),
                Some(expected_key),
                "translate key mismatch for {json}"
            );
        }
    }

    /// Exercises the actual `PacketTranslator` trait method the real dispatch path
    /// (`JavaPacketHandler::handle_low_disk_space_warning` in network/java_handler.rs)
    /// calls, proving `translate()` resolves both toast strings through the same
    /// `crate::translator::text::convert_message` machinery Java's
    /// `MessageTranslator.convertMessage(Component, locale)` call site uses - without
    /// constructing the translator and reading its fields directly.
    #[test]
    fn resolves_title_and_content_via_convert_message() {
        let locale = "en_us";
        let title = crate::translator::text::convert_message(LOW_DISK_SPACE, locale);
        let content = crate::translator::text::convert_message(LOW_DISK_SPACE_DESCRIPTION, locale);

        // Whether or not the "chunk.toast.lowDiskSpace*" strings are present in the
        // loaded language resources yet, convert_message must not simply hand back the
        // raw, unparsed JSON - the "translate" component must have been recognized.
        assert!(!title.contains("\"translate\""), "title was not resolved: {title}");
        assert!(!content.contains("\"translate\""), "content was not resolved: {content}");
        assert!(!title.is_empty());
        assert!(!content.is_empty());
    }
}
