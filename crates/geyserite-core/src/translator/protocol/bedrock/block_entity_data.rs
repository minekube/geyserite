//! Bedrock block entity data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockEntityDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockEntityDataTranslator.java
//!
//! Handles block entity data updates from Bedrock clients (signs, jigsaw blocks).
//! Note: Command blocks are handled by BedrockCommandBlockUpdateTranslator.

use nbtx::{from_net_bytes, Value};
use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::translator::text::convert_incoming_to_plain_text;
use crate::translator::PacketTranslator;
use crate::util::sign::wrap_sign_text;

/// Bedrock block entity data packet
#[derive(Debug, Clone)]
pub struct ServerboundBlockEntityDataPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// NBT data (network little-endian format)
    pub nbt: Vec<u8>,
}

/// Translator for Bedrock block entity data packets
///
/// Handles:
/// - Sign editing (both regular and hanging signs)
/// - Jigsaw block configuration
pub struct BedrockBlockEntityDataTranslator;

impl PacketTranslator<ServerboundBlockEntityDataPacket> for BedrockBlockEntityDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundBlockEntityDataPacket) {
        // Parse NBT data from Bedrock (network little-endian format)
        let nbt: Value = match from_net_bytes(&mut packet.nbt.as_slice()) {
            Ok(value) => value,
            Err(e) => {
                tracing::debug!(
                    "Failed to parse block entity NBT at ({}, {}, {}): {}",
                    packet.x,
                    packet.y,
                    packet.z,
                    e
                );
                return;
            }
        };

        // NBT must be a compound tag
        let compound = match nbt.as_compound() {
            Some(c) => c,
            None => {
                tracing::debug!(
                    "Block entity NBT is not a compound at ({}, {}, {})",
                    packet.x,
                    packet.y,
                    packet.z
                );
                return;
            }
        };

        // Get the block entity ID
        let id = match compound.get("id").and_then(|v| v.as_string()) {
            Some(id) => id.as_str(),
            None => {
                tracing::trace!(
                    "Block entity NBT missing 'id' at ({}, {}, {})",
                    packet.x,
                    packet.y,
                    packet.z
                );
                return;
            }
        };

        if id.ends_with("Sign") {
            handle_sign_update(session, &packet, compound, id);
        } else if id == "JigsawBlock" {
            handle_jigsaw_update(session, &packet, compound);
        } else {
            tracing::trace!(
                "Unhandled block entity type '{}' at ({}, {}, {})",
                id,
                packet.x,
                packet.y,
                packet.z
            );
        }
    }
}

/// Handle sign text update from Bedrock client
///
/// Signs in Bedrock send their text as a single string in NBT, while Java expects
/// exactly 4 separate lines. This function handles text wrapping based on character
/// widths to match how Bedrock displays text.
fn handle_sign_update(
    session: &GeyserSession,
    packet: &ServerboundBlockEntityDataPacket,
    compound: &HashMap<String, Value>,
    block_id: &str,
) {
    // Hanging signs are narrower
    let is_hanging = block_id.starts_with("Hanging");

    // Determine if editing front or back text
    let is_front = session.world_cache().is_editing_sign_on_front();

    // Get the text compound (FrontText or BackText)
    let text_key = if is_front { "FrontText" } else { "BackText" };
    let text_compound = match compound.get(text_key).and_then(|v| v.as_compound()) {
        Some(c) => c,
        None => {
            tracing::debug!(
                "Sign NBT missing '{}' at ({}, {}, {})",
                text_key,
                packet.x,
                packet.y,
                packet.z
            );
            return;
        }
    };

    // Get the text content
    let raw_text = match text_compound.get("Text").and_then(|v| v.as_string()) {
        Some(t) => t.as_str(),
        None => {
            tracing::debug!(
                "Sign NBT missing 'Text' in '{}' at ({}, {}, {})",
                text_key,
                packet.x,
                packet.y,
                packet.z
            );
            return;
        }
    };

    // Convert any formatting codes to plain text
    let plain_text = convert_incoming_to_plain_text(raw_text);

    // Wrap the text into 4 lines according to Minecraft font widths
    let lines = wrap_sign_text(&plain_text, is_hanging);

    tracing::debug!(
        "Sign update at ({}, {}, {}): front={}, hanging={}, lines={:?}",
        packet.x,
        packet.y,
        packet.z,
        is_front,
        is_hanging,
        lines
    );

    // Send the sign update to the Java server
    session.send_sign_update(packet.x, packet.y, packet.z, is_front, lines);
}

/// Handle jigsaw block configuration update from Bedrock client
fn handle_jigsaw_update(
    session: &GeyserSession,
    packet: &ServerboundBlockEntityDataPacket,
    compound: &HashMap<String, Value>,
) {
    // Get jigsaw block properties from NBT
    let name = compound
        .get("name")
        .and_then(|v| v.as_string())
        .map(|s| ensure_namespaced(s))
        .unwrap_or_else(|| "minecraft:empty".to_string());

    let target = compound
        .get("target")
        .and_then(|v| v.as_string())
        .map(|s| ensure_namespaced(s))
        .unwrap_or_else(|| "minecraft:empty".to_string());

    let pool = compound
        .get("target_pool")
        .and_then(|v| v.as_string())
        .map(|s| ensure_namespaced(s))
        .unwrap_or_else(|| "minecraft:empty".to_string());

    let final_state = compound
        .get("final_state")
        .and_then(|v| v.as_string())
        .cloned()
        .unwrap_or_else(|| "minecraft:air".to_string());

    let joint = compound
        .get("joint")
        .and_then(|v| v.as_string())
        .cloned()
        .unwrap_or_else(|| "rollable".to_string());

    tracing::debug!(
        "Jigsaw update at ({}, {}, {}): name={}, target={}, pool={}, final_state={}, joint={}",
        packet.x,
        packet.y,
        packet.z,
        name,
        target,
        pool,
        final_state,
        joint
    );

    // Send the jigsaw block update to the Java server
    // Note: Bedrock doesn't have priority values yet, so the session method uses 0 for both
    session.send_set_jigsaw_block(
        packet.x,
        packet.y,
        packet.z,
        name,
        target,
        pool,
        final_state,
        joint,
    );
}

/// Ensure a resource location has a namespace (defaults to "minecraft:")
fn ensure_namespaced(s: &str) -> String {
    if s.contains(':') {
        s.to_string()
    } else {
        format!("minecraft:{}", s)
    }
}

impl BedrockBlockEntityDataTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockBlockEntityDataTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ServerboundBlockEntityDataPacket {
            x: 0,
            y: 64,
            z: 0,
            nbt: vec![],
        };
        assert_eq!(packet.y, 64);
    }

    #[test]
    fn test_ensure_namespaced() {
        assert_eq!(ensure_namespaced("foo"), "minecraft:foo");
        assert_eq!(ensure_namespaced("minecraft:bar"), "minecraft:bar");
        assert_eq!(ensure_namespaced("custom:baz"), "custom:baz");
    }
}
