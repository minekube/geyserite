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
///
/// Handles Java text components which can be:
/// - Plain string: "Hello"
/// - JSON object: {"text":"Hello","color":"red"}
/// - JSON array: ["Hello"," ","World"]
/// - Nested: {"text":"","extra":[{"text":"Hello"}]}
fn parse_text_component(json: &str) -> String {
    // Try to parse as JSON
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(json) {
        extract_text_from_component(&value)
    } else {
        // Not valid JSON, return as-is (it's plain text)
        json.to_string()
    }
}

/// Recursively extract plain text from a JSON text component
fn extract_text_from_component(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(obj) => {
            let mut result = String::new();

            // Get the "text" field
            if let Some(serde_json::Value::String(text)) = obj.get("text") {
                result.push_str(text);
            }

            // Get "extra" array for nested components
            if let Some(serde_json::Value::Array(extra)) = obj.get("extra") {
                for item in extra {
                    result.push_str(&extract_text_from_component(item));
                }
            }

            result
        }
        serde_json::Value::Array(arr) => {
            // Array of components - concatenate them
            arr.iter()
                .map(extract_text_from_component)
                .collect::<Vec<_>>()
                .join("")
        }
        _ => String::new(),
    }
}
