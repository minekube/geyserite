//! Block mappings registry type
//!
//! Ported from: org/geysermc/geyser/registry/type/BlockMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/BlockMappings.java
//!
//! Maps Java block states to Bedrock block definitions.

use std::collections::{HashMap, HashSet};

/// Bedrock block definition
#[derive(Debug, Clone)]
pub struct BedrockBlockDefinition {
    /// Runtime ID in Bedrock
    pub runtime_id: i32,
    /// Block state NBT (identifier + states)
    pub state: HashMap<String, BlockStateValue>,
    /// Block identifier
    pub identifier: String,
}

impl BedrockBlockDefinition {
    /// Create a new block definition
    pub fn new(runtime_id: i32, identifier: impl Into<String>) -> Self {
        Self {
            runtime_id,
            state: HashMap::new(),
            identifier: identifier.into(),
        }
    }

    /// Add a state property
    pub fn with_state(mut self, key: impl Into<String>, value: BlockStateValue) -> Self {
        self.state.insert(key.into(), value);
        self
    }

    /// Get runtime ID
    pub fn runtime_id(&self) -> i32 {
        self.runtime_id
    }
}

/// Block state value types
#[derive(Debug, Clone, PartialEq)]
pub enum BlockStateValue {
    Int(i32),
    Bool(bool),
    String(String),
}

impl From<i32> for BlockStateValue {
    fn from(v: i32) -> Self {
        Self::Int(v)
    }
}

impl From<bool> for BlockStateValue {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<&str> for BlockStateValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_string())
    }
}

impl From<String> for BlockStateValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

/// Block mappings registry
///
/// Maps Java block states to Bedrock block definitions.
#[derive(Debug)]
pub struct BlockMappings {
    /// Air block definition
    bedrock_air: BedrockBlockDefinition,
    /// Water block definition
    bedrock_water: BedrockBlockDefinition,
    /// Moving block definition
    bedrock_moving_block: BedrockBlockDefinition,
    /// Command block definition
    command_block: BedrockBlockDefinition,
    /// Mob spawner block definition
    mob_spawner_block: BedrockBlockDefinition,
    /// Nether portal block definition
    nether_portal_block: BedrockBlockDefinition,

    /// Java block state -> Bedrock block mapping
    java_to_bedrock: Vec<BedrockBlockDefinition>,
    /// Java block state -> Vanilla Bedrock block (no custom blocks)
    java_to_vanilla_bedrock: Vec<BedrockBlockDefinition>,
    /// Bedrock runtime ID -> block definition
    bedrock_runtime_map: Vec<BedrockBlockDefinition>,

    /// Java -> Bedrock identifier differences
    java_to_bedrock_identifiers: HashMap<i32, String>,

    /// Block IDs that should be ignored for collision
    collision_ignored_blocks: Vec<i32>,

    /// Item frame block definitions
    item_frames: HashMap<String, BedrockBlockDefinition>,
    /// Flower pot block NBT (Block -> NbtMap in Java)
    /// Used by FlowerPotBlockEntityTranslator to get the correct Bedrock block state
    #[allow(dead_code)]
    flower_pot_blocks: HashMap<String, HashMap<String, BlockStateValue>>,

    /// Jigsaw block state definitions
    /// Used by JigsawBlockEntityTranslator to detect jigsaw blocks
    #[allow(dead_code)]
    jigsaw_states: HashSet<i32>,
    /// Structure block mode -> definition
    structure_block_states: HashMap<String, BedrockBlockDefinition>,
}

impl BlockMappings {
    /// Create new empty block mappings
    pub fn new() -> Self {
        let air = BedrockBlockDefinition::new(0, "minecraft:air");
        Self {
            bedrock_air: air.clone(),
            bedrock_water: BedrockBlockDefinition::new(1, "minecraft:water"),
            bedrock_moving_block: BedrockBlockDefinition::new(2, "minecraft:movingBlock"),
            command_block: BedrockBlockDefinition::new(3, "minecraft:command_block"),
            mob_spawner_block: BedrockBlockDefinition::new(4, "minecraft:mob_spawner"),
            nether_portal_block: BedrockBlockDefinition::new(5, "minecraft:portal"),
            java_to_bedrock: Vec::new(),
            java_to_vanilla_bedrock: Vec::new(),
            bedrock_runtime_map: Vec::new(),
            java_to_bedrock_identifiers: HashMap::new(),
            collision_ignored_blocks: Vec::new(),
            item_frames: HashMap::new(),
            flower_pot_blocks: HashMap::new(),
            jigsaw_states: HashSet::new(),
            structure_block_states: HashMap::new(),
        }
    }

    /// Get air block definition
    pub fn bedrock_air(&self) -> &BedrockBlockDefinition {
        &self.bedrock_air
    }

    /// Get water block definition
    pub fn bedrock_water(&self) -> &BedrockBlockDefinition {
        &self.bedrock_water
    }

    /// Get moving block definition
    pub fn bedrock_moving_block(&self) -> &BedrockBlockDefinition {
        &self.bedrock_moving_block
    }

    /// Get command block definition
    pub fn command_block(&self) -> &BedrockBlockDefinition {
        &self.command_block
    }

    /// Get mob spawner block definition
    pub fn mob_spawner_block(&self) -> &BedrockBlockDefinition {
        &self.mob_spawner_block
    }

    /// Get nether portal block definition
    pub fn nether_portal_block(&self) -> &BedrockBlockDefinition {
        &self.nether_portal_block
    }

    /// Get Bedrock block runtime ID for a Java state
    pub fn get_bedrock_block_id(&self, java_state: i32) -> i32 {
        self.get_bedrock_block(java_state).runtime_id
    }

    /// Get Bedrock block for a Java state
    pub fn get_bedrock_block(&self, java_state: i32) -> &BedrockBlockDefinition {
        if java_state < 0 || java_state as usize >= self.java_to_bedrock.len() {
            return &self.bedrock_air;
        }
        &self.java_to_bedrock[java_state as usize]
    }

    /// Get vanilla Bedrock block for a Java state (ignoring custom blocks)
    pub fn get_vanilla_bedrock_block(&self, java_state: i32) -> &BedrockBlockDefinition {
        if java_state < 0 || java_state as usize >= self.java_to_vanilla_bedrock.len() {
            return &self.bedrock_air;
        }
        &self.java_to_vanilla_bedrock[java_state as usize]
    }

    /// Get block definition by Bedrock runtime ID
    pub fn get_definition(&self, bedrock_id: i32) -> Option<&BedrockBlockDefinition> {
        if bedrock_id < 0 || bedrock_id as usize >= self.bedrock_runtime_map.len() {
            return None;
        }
        Some(&self.bedrock_runtime_map[bedrock_id as usize])
    }

    /// Check if a definition is registered
    pub fn is_registered(&self, definition: &BedrockBlockDefinition) -> bool {
        self.get_definition(definition.runtime_id)
            .map(|d| d.runtime_id == definition.runtime_id)
            .unwrap_or(false)
    }

    /// Get item frame definition by NBT state string
    pub fn get_item_frame(&self, state_key: &str) -> Option<&BedrockBlockDefinition> {
        self.item_frames.get(state_key)
    }

    /// Check if a definition is an item frame
    pub fn is_item_frame(&self, definition: &BedrockBlockDefinition) -> bool {
        self.item_frames.values().any(|d| d.runtime_id == definition.runtime_id)
    }

    /// Get structure block definition by mode
    pub fn get_structure_block_from_mode(&self, mode: &str) -> Option<&BedrockBlockDefinition> {
        self.structure_block_states.get(mode)
    }

    /// Check if a block should be ignored for collision
    pub fn is_collision_ignored(&self, java_state: i32) -> bool {
        self.collision_ignored_blocks.contains(&java_state)
    }

    /// Get Bedrock identifier for a Java block if different
    pub fn get_bedrock_identifier(&self, java_state: i32) -> Option<&String> {
        self.java_to_bedrock_identifiers.get(&java_state)
    }
}

impl Default for BlockMappings {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_definition() {
        let def = BedrockBlockDefinition::new(100, "minecraft:stone")
            .with_state("stone_type", BlockStateValue::String("granite".to_string()));
        
        assert_eq!(def.runtime_id(), 100);
        assert_eq!(def.identifier, "minecraft:stone");
    }

    #[test]
    fn test_block_state_value() {
        let int_val: BlockStateValue = 5.into();
        let bool_val: BlockStateValue = true.into();
        let str_val: BlockStateValue = "test".into();
        
        assert_eq!(int_val, BlockStateValue::Int(5));
        assert_eq!(bool_val, BlockStateValue::Bool(true));
        assert_eq!(str_val, BlockStateValue::String("test".to_string()));
    }

    #[test]
    fn test_mappings() {
        let mappings = BlockMappings::new();
        assert_eq!(mappings.bedrock_air().identifier, "minecraft:air");
        
        // Out of bounds returns air
        let def = mappings.get_bedrock_block(99999);
        assert_eq!(def.identifier, "minecraft:air");
    }
}
