//! The player has edited a sign or a jigsaw block
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockEntityDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockEntityDataTranslator.java

use bedrock_protocol_rs::packet::BlockEntityDataPacket;
use geyserite_api::util::Identifier;

use crate::session::GeyserSession;
use crate::translator::text::convert_incoming_to_plain_text;
use crate::translator::PacketTranslator;
use crate::util::nbt_map::{as_compound, Compound, NbtMapExt};
use crate::util::sign::wrap_sign_text;

pub struct BedrockBlockEntityDataTranslator;

impl PacketTranslator<BlockEntityDataPacket> for BedrockBlockEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: BlockEntityDataPacket) {
        let tag: nbtx::Value = match nbtx::from_net_bytes(&mut packet.data.as_slice()) {
            Ok(tag) => tag,
            Err(error) => {
                tracing::debug!("Failed to read a block entity of the client: {error}");
                return;
            }
        };
        let Some(tag) = as_compound(&tag) else { return };
        match tag.string("id") {
            "JigsawBlock" => update_jigsaw(session, tag),
            id if id.ends_with("Sign") => update_sign(session, tag, id.starts_with("Hanging")),
            _ => {}
        }
    }
}

fn update_sign(session: &GeyserSession, tag: &Compound, hanging: bool) {
    let is_front = session.world_cache().is_editing_sign_on_front();
    let side = tag.compound(if is_front { "FrontText" } else { "BackText" });
    let text = side.map_or("", |side| side.string("Text"));
    // Note: as of 1.18.30, only one packet is sent from Bedrock when the sign is finished.
    let lines = wrap_sign_text(&convert_incoming_to_plain_text(text), hanging);
    session.send_sign_update(tag.int("x"), tag.int("y"), tag.int("z"), is_front, lines);
}

fn update_jigsaw(session: &GeyserSession, tag: &Compound) {
    let keys = ["name", "target", "target_pool"].map(|key| java_key(tag.string(key)));
    let [Some(name), Some(target), Some(pool)] = keys else {
        tracing::debug!("The jigsaw block has an invalid key");
        return;
    };
    session.send_set_jigsaw_block(
        tag.int("x"),
        tag.int("y"),
        tag.int("z"),
        name,
        target,
        pool,
        tag.string("final_state").to_string(),
        tag.string("joint").to_string(),
    );
}

/// The server disconnects players who send invalid keys, but one without a path is valid
fn java_key(key: &str) -> Option<String> {
    if key.is_empty() {
        return Some("minecraft:".to_string());
    }
    Identifier::parse(key).ok().map(|key| key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::packet::BlockPosition;
    use geyserite_protocol_java::packets::serverbound::{
        ServerboundSetJigsawBlockPacket, ServerboundSignUpdatePacket,
    };
    use nbtx::Value;

    async fn edit(front: bool, tag: Compound) -> Vec<(i32, bytes::Bytes)> {
        let session = GeyserSession::for_test().await;
        session.world_cache().set_editing_sign_on_front(front);
        let mut tag = tag;
        for (key, value) in [("x", 10), ("y", 64), ("z", -30)] {
            tag.insert(key.to_string(), Value::Int(value));
        }
        let packet = BlockEntityDataPacket {
            block_position: BlockPosition { x: 10, y: 64, z: -30 },
            data: nbtx::to_net_bytes(&Value::Compound(tag)).unwrap(),
        };
        BedrockBlockEntityDataTranslator.translate(&session, packet);
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        sent
    }

    fn strings<const N: usize>(values: [(&str, &str); N]) -> Compound {
        values.map(|(key, value)| (key.to_string(), Value::String(value.to_string()))).into()
    }

    #[tokio::test]
    async fn the_edited_side_of_a_sign_is_sent_in_lines() {
        let mut sign = strings([("id", "HangingSign")]);
        for (side, text) in [("FrontText", "front"), ("BackText", "§cto the\nmarket place")] {
            sign.insert(side.to_string(), Value::Compound(strings([("Text", text)])));
        }
        let lines = ["to the", "market", "place", ""].map(str::to_string);
        let mut expected = bytes::BytesMut::new();
        ServerboundSignUpdatePacket::new(10, 64, -30, false, lines).encode(&mut expected);
        let expected = (ServerboundSignUpdatePacket::PACKET_ID, expected.freeze());
        assert_eq!(edit(false, sign).await, [expected]);
    }

    #[tokio::test]
    async fn a_jigsaw_block_needs_valid_keys() {
        let jigsaw = |pool| {
            strings([
                ("id", "JigsawBlock"),
                ("name", "door"),
                ("target_pool", pool),
                ("final_state", "minecraft:air"),
                ("joint", "aligned"),
            ])
        };
        let mut expected = bytes::BytesMut::new();
        ServerboundSetJigsawBlockPacket::new(
            10,
            64,
            -30,
            "minecraft:door".to_string(),
            "minecraft:".to_string(),
            "my:houses/small".to_string(),
            "minecraft:air".to_string(),
            "aligned".to_string(),
            0,
            0,
        )
        .encode(&mut expected);
        let expected = (ServerboundSetJigsawBlockPacket::PACKET_ID, expected.freeze());
        assert_eq!(edit(true, jigsaw("my:houses/small")).await, [expected]);
        assert!(edit(true, jigsaw("My houses")).await.is_empty());
    }
}
