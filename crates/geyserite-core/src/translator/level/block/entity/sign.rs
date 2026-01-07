//! Sign block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/SignBlockEntityTranslator.java

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Translator for sign block entities
pub struct SignBlockEntityTranslator;

impl BlockEntityTranslator for SignBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        if let Some(nbtx::Value::Compound(compound)) = java_nbt {
            // Signs have front and back text (1.20+)
            // Each side has lines of text and properties

            // Front text
            if let Some(nbtx::Value::Compound(front)) = compound.get("front_text") {
                translate_sign_side(front, builder, true);
            }

            // Back text
            if let Some(nbtx::Value::Compound(back)) = compound.get("back_text") {
                translate_sign_side(back, builder, false);
            }

            // Is waxed (prevents editing)
            if let Some(nbtx::Value::Byte(waxed)) = compound.get("is_waxed") {
                builder.put_bool("IsWaxed", *waxed != 0);
            }
        }
    }
}

fn translate_sign_side(
    side: &std::collections::HashMap<String, nbtx::Value>,
    builder: &mut BlockEntityNbtBuilder,
    is_front: bool,
) {
    let prefix = if is_front { "Front" } else { "Back" };

    // Text lines
    if let Some(nbtx::Value::List(messages)) = side.get("messages") {
        for (i, msg) in messages.iter().take(4).enumerate() {
            if let nbtx::Value::String(text) = msg {
                // Parse JSON text component to plain text
                let plain_text = parse_text_component(text);
                builder.put_string(format!("{}Text{}", prefix, i + 1), plain_text);
            }
        }
    }

    // Color
    if let Some(nbtx::Value::String(color)) = side.get("color") {
        builder.put_string(format!("{}TextColor", prefix), color.clone());
    }

    // Glowing
    if let Some(nbtx::Value::Byte(glowing)) = side.get("has_glowing_text") {
        builder.put_bool(format!("{}GlowingText", prefix), *glowing != 0);
    }
}

/// Parse a JSON text component to plain text
fn parse_text_component(json: &str) -> String {
    // Simple extraction - in full implementation would parse JSON
    // For now, just extract the "text" field if it looks like JSON
    if json.starts_with('{') {
        // Try to find "text":"..." pattern
        if let Some(start) = json.find("\"text\":\"") {
            let start = start + 8;
            if let Some(end) = json[start..].find('"') {
                return json[start..start + end].to_string();
            }
        }
        // Fallback - return empty or the raw JSON
        String::new()
    } else {
        json.to_string()
    }
}
