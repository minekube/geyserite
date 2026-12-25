//! Update tags translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaUpdateTagsTranslator.java
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistryTagCache.java (`loadTags`)

use geyserite_protocol_java::data::ResourceKey;
use geyserite_protocol_java::packets::ClientboundUpdateTagsPacket;

use crate::registry::java::JavaRegistries;
use crate::session::cache::registry::Tags;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaUpdateTagsTranslator;

impl PacketTranslator<ClientboundUpdateTagsPacket> for JavaUpdateTagsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundUpdateTagsPacket) {
        let tags = |registry| packet.tags.get(&ResourceKey::parse(registry));
        let len = |tags: &Tags, tag| tags.get(&ResourceKey::minecraft(tag)).map_or(0, Vec::len);
        if let Some(blocks) = tags(JavaRegistries::BLOCK.name) {
            // Older servers don't have this tag. It had a typo up to Minecraft Java 26.3.
            let has_mud = len(blocks, "convertible_to_mud") > 0 || len(blocks, "convertable_to_mud") > 0;
            session.set_emulate_post_1_18_logic(has_mud);
        }
        if let Some(items) = tags(JavaRegistries::ITEM.name) {
            session.set_emulate_post_1_13_logic(len(items, "signs") > 1);
        }
        session.java_registry_cache().load_tags(packet.tags);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[tokio::test]
    async fn tags_tell_old_servers_apart() {
        let session = GeyserSession::for_test().await;
        let update = |registry: &str, tag: &str, ids: Vec<i32>| {
            let tags = HashMap::from([(ResourceKey::parse(tag), ids)]);
            let tags = HashMap::from([(ResourceKey::parse(registry), tags)]);
            JavaUpdateTagsTranslator.translate(&session, ClientboundUpdateTagsPacket { tags });
            (session.emulate_post_1_13_logic(), session.emulate_post_1_18_logic())
        };
        // Before 1.14 there was one sign, before 1.19 there was no mud
        assert_eq!(update("item", "signs", vec![1]), (false, true));
        assert_eq!(update("block", "wool", vec![1]), (false, false));
        assert_eq!(update("block", "convertable_to_mud", vec![1]), (false, true));
        assert_eq!(update("block", "wool", vec![1]), (false, false));
        assert_eq!(update("block", "convertible_to_mud", vec![1]), (false, true));
        assert_eq!(update("item", "signs", vec![1, 2]), (true, true));
    }
}
