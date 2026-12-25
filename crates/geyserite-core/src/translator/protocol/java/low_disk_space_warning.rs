//! Java low disk space warning translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLowDiskSpaceWarningTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaLowDiskSpaceWarningTranslator.java

use crate::session::GeyserSession;
use crate::translator::text::TextTranslator;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundLowDiskSpaceWarningPacket;

const LOW_DISK_SPACE: &str = r#"{"translate":"chunk.toast.lowDiskSpace"}"#;
const LOW_DISK_SPACE_DESCRIPTION: &str = r#"{"translate":"chunk.toast.lowDiskSpace.description"}"#;

/// Shows that the Java server is running low on disk space
pub struct JavaLowDiskSpaceWarningTranslator;

impl PacketTranslator<ClientboundLowDiskSpaceWarningPacket> for JavaLowDiskSpaceWarningTranslator {
    fn translate(&self, session: &GeyserSession, _packet: ClientboundLowDiskSpaceWarningPacket) {
        session.send_toast(
            &session.convert_text(LOW_DISK_SPACE),
            &session.convert_text(LOW_DISK_SPACE_DESCRIPTION),
        );
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::ToastRequestPacket;
    use serial_test::serial;

    use super::*;
    use crate::text::MinecraftLocale;

    #[tokio::test]
    #[serial]
    async fn the_player_sees_a_toast() {
        let translations = r#"{"chunk.toast.lowDiskSpace":"Low disk space!","chunk.toast.lowDiskSpace.description":"Some chunks may be lost"}"#;
        MinecraftLocale::load_locale_from_string("xx_disk", translations).unwrap();
        let session = GeyserSession::for_test().await;
        session.set_language_for_test("xx_disk");
        JavaLowDiskSpaceWarningTranslator.translate(&session, ClientboundLowDiskSpaceWarningPacket);
        let toasts = session.take_sent::<ToastRequestPacket>();
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts[0].title, "§rLow disk space!");
        assert_eq!(toasts[0].content, "§rSome chunks may be lost");
    }
}
