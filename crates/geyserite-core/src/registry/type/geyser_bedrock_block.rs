//! Geyser Bedrock block implementation
//!
//! Ported from: org/geysermc/geyser/registry/type/GeyserBedrockBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/GeyserBedrockBlock.java

use std::collections::HashMap;

/// NBT tag value for block state properties
///
/// Bedrock block states use simple key-value pairs where values are typically strings.
/// Additional variants can be added as needed for complex block state properties.
#[derive(Debug, Clone)]
pub enum NbtTag {
    /// String value (most common for block state properties)
    String(String),
}

/// Bedrock block definition with runtime ID and state
#[derive(Debug, Clone)]
pub struct GeyserBedrockBlock {
    runtime_id: i32,
    state: HashMap<String, NbtTag>,
}

impl GeyserBedrockBlock {
    pub fn new(runtime_id: i32, state: HashMap<String, NbtTag>) -> Self {
        Self { runtime_id, state }
    }

    pub fn runtime_id(&self) -> i32 {
        self.runtime_id
    }

    pub fn state(&self) -> &HashMap<String, NbtTag> {
        &self.state
    }
}

impl std::fmt::Display for GeyserBedrockBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(NbtTag::String(name)) = self.state.get("name") {
            write!(f, "GeyserBedrockBlock{{{}}}", name)
        } else {
            write!(f, "GeyserBedrockBlock{{unknown}}")
        }
    }
}
