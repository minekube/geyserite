//! The blocks of Java Edition and the properties of their states
//!
//! Ported from: org/geysermc/geyser/level/block/type/Block.java
//! Ported from: org/geysermc/geyser/level/block/type/BlockState.java
//! Ported from: org/geysermc/geyser/level/block/type/BannerBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/ChestBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/WallSkullBlock.java
//!
//! `block_states.json` and `block_hardness.json` are extracted from Blocks.java by
//! `tools/extract_block_states.ts` and `tools/extract_block_hardness.ts`.

use std::collections::HashMap;
use std::sync::OnceLock;

use geyserite_protocol_java::data::component::HolderSet;
use geyserite_protocol_java::data::{BlockEntityType, ResourceKey};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::level::physics::{Direction, PistonBehavior};
use crate::session::GeyserSession;

const NAMESPACE: &str = "minecraft:";

/// The state of a Java block. What it means follows from its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockState {
    java_id: i32,
}

impl BlockState {
    pub fn from_java_id(java_id: i32) -> Self {
        Self { java_id }
    }

    pub fn java_id(&self) -> i32 {
        self.java_id
    }
}

/// The subclass of `Block` in Java
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum BlockClass {
    #[default]
    Block,
    BannerBlock,
    BedBlock,
    ButtonBlock,
    CauldronBlock,
    ChestBlock,
    DoorBlock,
    FlowerPotBlock,
    FurnaceBlock,
    LecternBlock,
    MovingPistonBlock,
    PistonBlock,
    ShulkerBoxBlock,
    SkullBlock,
    TrapDoorBlock,
    WallSkullBlock,
}

#[derive(Debug, Deserialize)]
pub struct JavaBlock {
    /// With its namespace. The file doesn't have the namespace.
    #[serde(rename = "id")]
    identifier: String,
    /// The properties with their values, the last of which changes fastest
    #[serde(default)]
    states: Vec<(String, Vec<String>)>,
    #[serde(default, rename = "entity", deserialize_with = "block_entity_type")]
    block_entity_type: Option<BlockEntityType>,
    #[serde(default)]
    class: BlockClass,
    /// What the constructor of the subclass gets on top of the identifier
    #[serde(default)]
    argument: Option<String>,
    #[serde(default)]
    item: Option<String>,
    #[serde(skip)]
    first_state: i32,
    #[serde(skip)]
    registry_id: i32,
    #[serde(skip)]
    breaking: Breaking,
}

/// What Blocks.java says about breaking and moving a block
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Breaking {
    destroy_time: f32,
    requires_correct_tool: bool,
    push_reaction: Option<String>,
}

fn load_mapping<T: DeserializeOwned>(name: &str) -> T {
    serde_json::from_str(&crate::resources::text(&format!("mappings/{name}")))
        .unwrap_or_else(|error| panic!("mappings/{name}: {error}"))
}

/// The value of a property, which compares to others like in Java
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum PropertyValue<'a> {
    /// Numbers, and enums by their order
    Number(i32),
    Text(&'a str),
}

fn direction(name: &str) -> Option<Direction> {
    Some(match name {
        "down" => Direction::Down,
        "up" => Direction::Up,
        "north" => Direction::North,
        "south" => Direction::South,
        "west" => Direction::West,
        "east" => Direction::East,
        _ => return None,
    })
}

fn block_entity_type<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<BlockEntityType>, D::Error> {
    let name = String::deserialize(deserializer)?;
    (0..)
        .map_while(BlockEntityType::from_id)
        .find(|it| it.name() == name)
        .map(Some)
        .ok_or_else(|| serde::de::Error::custom(format!("unknown block entity type {name}")))
}

impl JavaBlock {
    /// Every block in the order of Blocks.java, which is the one of their state ids
    pub fn all() -> &'static [JavaBlock] {
        static BLOCKS: OnceLock<Vec<JavaBlock>> = OnceLock::new();
        BLOCKS.get_or_init(|| {
            let mut blocks: Vec<JavaBlock> = load_mapping("block_states.json");
            let mut breaking: HashMap<String, Breaking> = load_mapping("block_hardness.json");
            let mut next_state = 0;
            for (id, block) in (0..).zip(&mut blocks) {
                match breaking.remove(&block.identifier) {
                    Some(it) => block.breaking = it,
                    None => tracing::error!("block_hardness.json lacks {}", block.identifier),
                }
                block.identifier.insert_str(0, NAMESPACE);
                block.registry_id = id;
                block.first_state = next_state;
                next_state += block.state_count();
            }
            blocks
        })
    }

    /// How many states all blocks have together
    pub fn total_states() -> usize {
        Self::all().last().map_or(0, |block| (block.first_state + block.state_count()) as usize)
    }

    pub fn by_identifier(identifier: &str) -> Option<&'static JavaBlock> {
        static BLOCKS: OnceLock<HashMap<&str, &JavaBlock>> = OnceLock::new();
        let blocks =
            BLOCKS.get_or_init(|| Self::all().iter().map(|block| (block.id(), block)).collect());
        blocks.get(identifier.strip_prefix(NAMESPACE).unwrap_or(identifier)).copied()
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The identifier without its namespace
    pub fn id(&self) -> &str {
        &self.identifier[NAMESPACE.len()..]
    }

    /// Tags use it
    pub fn registry_id(&self) -> i32 {
        self.registry_id
    }

    pub fn class(&self) -> BlockClass {
        self.class
    }

    pub fn block_entity_type(&self) -> Option<BlockEntityType> {
        self.block_entity_type
    }

    /// How long it takes to break the block, -1 if it can't be broken
    pub fn destroy_time(&self) -> f32 {
        self.breaking.destroy_time
    }

    pub fn requires_correct_tool_for_drops(&self) -> bool {
        self.breaking.requires_correct_tool
    }

    pub fn push_reaction(&self) -> PistonBehavior {
        self.breaking.push_reaction.as_deref().map_or_else(Default::default, PistonBehavior::by_name)
    }

    /// Whether the block is in a list or a tag of the server
    ///
    /// Ported from: `Block.is(GeyserSession, HolderSet)`
    pub fn is(&self, session: &GeyserSession, blocks: &HolderSet) -> bool {
        match blocks {
            HolderSet::Direct(ids) => ids.contains(&self.registry_id),
            HolderSet::Tag(tag) => {
                session.tag_cache().is_block_in_tag(&ResourceKey::parse(tag), self.registry_id)
            }
        }
    }

    /// The item that places the block, without its namespace
    fn item(&self) -> Option<&str> {
        let item = self.item.as_deref().unwrap_or(self.id());
        (item != "air").then_some(item)
    }

    /// The identifier of the item that places the block
    ///
    /// Ported from: `Block.asItem`
    pub fn item_identifier(&self) -> Option<String> {
        Some(format!("minecraft:{}", self.item()?))
    }

    /// Java's `instanceof BlockItem`
    pub fn is_block_item(identifier: &str) -> bool {
        let id = identifier.strip_prefix(NAMESPACE).unwrap_or(identifier);
        Self::all().iter().any(|block| block.item() == Some(id))
    }

    /// The color of a banner or a bed, 0 is white
    pub fn dye_color(&self) -> Option<i32> {
        matches!(self.class, BlockClass::BannerBlock | BlockClass::BedBlock)
            .then(|| self.argument.as_deref()?.parse().ok())
            .flatten()
    }

    /// The identifier of the plant in a flower pot, without its namespace. `air` if it's empty.
    pub fn flower(&self) -> Option<&str> {
        self.argument.as_deref().filter(|_| self.class == BlockClass::FlowerPotBlock)
    }

    /// Whether this is the head of a player, on the ground or at a wall
    pub fn is_player_head(&self) -> bool {
        self.is_skull() && self.argument.as_deref() == Some("player")
    }

    /// Java's `instanceof SkullBlock`
    pub fn is_skull(&self) -> bool {
        matches!(self.class, BlockClass::SkullBlock | BlockClass::WallSkullBlock)
    }

    /// The first state of a block that has these properties
    pub fn state_with(identifier: &str, properties: &[(&str, &str)]) -> Option<BlockState> {
        let first = Self::by_identifier(identifier)?.states().next()?;
        properties.iter().try_fold(first, |state, (name, value)| state.with_value(name, value))
    }

    /// All states of the block
    pub fn states(&self) -> impl Iterator<Item = BlockState> {
        let first = self.first_state;
        (first..first + self.state_count()).map(BlockState::from_java_id)
    }

    pub fn has_property(&self, property: &str) -> bool {
        self.states.iter().any(|(name, _)| name == property)
    }

    /// Reads a value of a property of the block, `None` if the property can't have it
    ///
    /// Ported from: `Property.valueOf`
    pub fn parse_value<'a>(&self, property: &str, value: &'a str) -> Option<PropertyValue<'a>> {
        let (_, values) = self.states.iter().find(|(name, _)| name == property)?;
        if values[0].parse::<i32>().is_ok() {
            let number: i32 = value.parse().ok()?;
            let is_known = values.iter().any(|it| it.parse() == Ok(number));
            return is_known.then_some(PropertyValue::Number(number));
        }
        let index = values.iter().position(|it| it == value)?;
        Some(match property {
            "facing" | "vertical_direction" => PropertyValue::Number(direction(value)? as i32),
            // The other enums of Java that aren't in the order of the alphabet
            "orientation" => PropertyValue::Number(index as i32),
            "type" if self.class == BlockClass::ChestBlock => PropertyValue::Number(index as i32),
            _ => PropertyValue::Text(value),
        })
    }

    fn state_count(&self) -> i32 {
        self.states.iter().map(|(_, values)| values.len() as i32).product()
    }
}

/// Reading the block and the properties. In Java every state carries them; here they follow from
/// the id.
impl BlockState {
    pub fn block(&self) -> Option<&'static JavaBlock> {
        let blocks = JavaBlock::all();
        let next = blocks.partition_point(|block| block.first_state <= self.java_id());
        let block = blocks.get(next.checked_sub(1)?)?;
        (self.java_id() < block.first_state + block.state_count()).then_some(block)
    }

    /// Whether this is a state of the block with this id, which comes without a namespace
    ///
    /// Ported from: `BlockState.is`
    pub fn is(&self, block_id: &str) -> bool {
        self.block().is_some_and(|block| block.id() == block_id)
    }

    /// The identifier of the block, without the properties of the state
    pub fn identifier(&self) -> Option<&'static str> {
        self.block().map(JavaBlock::identifier)
    }

    /// Finds the state that `Display` writes this way
    ///
    /// Ported from: `BlockRegistries.JAVA_BLOCK_STATE_IDENTIFIER_TO_ID`
    pub fn by_identifier(state: &str) -> Option<BlockState> {
        let (identifier, properties) = match state.strip_suffix(']') {
            Some(state) => state.split_once('[')?,
            None => (state, ""),
        };
        let block =
            JavaBlock::by_identifier(identifier).filter(|block| block.identifier == identifier)?;
        let mut properties = properties.split_terminator(',');
        let mut index = 0;
        for (name, values) in &block.states {
            let value = properties.next()?.strip_prefix(name)?.strip_prefix('=')?;
            index = index * values.len() + values.iter().position(|it| it == value)?;
        }
        let state = BlockState::from_java_id(block.first_state + index as i32);
        properties.next().is_none().then_some(state)
    }

    /// The value of a property, or `None` if the block doesn't have it
    ///
    /// Ported from: `BlockState.getValue`
    pub fn value(&self, property: &str) -> Option<&'static str> {
        let block = self.block()?;
        let mut rest = self.java_id() - block.first_state;
        for (name, values) in block.states.iter().rev() {
            let count = values.len() as i32;
            if name == property {
                return Some(&values[(rest % count) as usize]);
            }
            rest /= count;
        }
        None
    }

    /// Whether a boolean property is there and true
    pub fn is_true(&self, property: &str) -> bool {
        self.value(property) == Some("true")
    }

    /// The value of a number property
    pub fn number(&self, property: &str) -> Option<i32> {
        self.value(property)?.parse().ok()
    }

    /// The direction the property `facing` points to
    pub fn facing(&self) -> Option<Direction> {
        direction(self.value("facing")?)
    }

    /// The state of the same block with another value for one property
    ///
    /// Ported from: `BlockState.withValue`
    pub fn with_value(&self, property: &str, value: &str) -> Option<BlockState> {
        let block = self.block()?;
        let mut step = 1;
        for (name, values) in block.states.iter().rev() {
            let count = values.len() as i32;
            if name == property {
                let old = (self.java_id() - block.first_state) / step % count;
                let new = values.iter().position(|it| it == value)? as i32;
                return Some(BlockState::from_java_id(self.java_id() + (new - old) * step));
            }
            step *= count;
        }
        None
    }
}

/// How a Java block state is written: `minecraft:lever[face=wall,facing=north,powered=true]`
///
/// Ported from: `BlockState.toString`
impl std::fmt::Display for BlockState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some(block) = self.block() else { return write!(f, "minecraft:air") };
        write!(f, "{}", block.identifier)?;
        for (index, (name, _)) in block.states.iter().enumerate() {
            let separator = if index == 0 { '[' } else { ',' };
            write!(f, "{separator}{name}={}", self.value(name).unwrap_or_default())?;
        }
        if block.states.is_empty() { Ok(()) } else { write!(f, "]") }
    }
}

/// The degrees of a head at a wall
///
/// Ported from: `WallSkullBlock.getDegrees`
pub fn wall_skull_degrees(facing: Direction) -> f32 {
    match facing {
        Direction::North => 180.0,
        Direction::West => 90.0,
        Direction::East => 270.0,
        // Heads can't be at the floor or the ceiling
        Direction::South | Direction::Up | Direction::Down => 0.0,
    }
}

/// The first state of the block with the properties that are given as `name=value`
#[cfg(test)]
pub(crate) fn state(identifier: &str, properties: &[(&str, &str)]) -> BlockState {
    let block = JavaBlock::by_identifier(identifier).expect(identifier);
    let first = block.states().next().unwrap();
    properties.iter().fold(first, |state, (name, value)| {
        state.with_value(name, value).unwrap_or_else(|| panic!("{identifier} has no {name}={value}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_know_their_block_and_properties() {
        let door = state("oak_door", &[("facing", "west"), ("half", "upper"), ("open", "true")]);
        assert_eq!(door.block().unwrap().class(), BlockClass::DoorBlock);
        assert_eq!(door.facing(), Some(Direction::West));
        assert_eq!(door.value("half"), Some("upper"));
        assert!(door.is_true("open"));
        assert_eq!(door.value("rotation"), None);
        let closed = door.with_value("open", "false").unwrap();
        assert!(!closed.is_true("open"));
        assert_eq!(closed.value("half"), Some("upper"));
        assert_eq!(closed.with_value("open", "maybe").map(|it| it.java_id()), None);
    }

    #[test]
    fn states_are_written_like_in_java() {
        let states: Vec<String> =
            JavaBlock::all().iter().flat_map(JavaBlock::states).map(|it| it.to_string()).collect();
        assert_eq!(states[0], "minecraft:air");
        assert_eq!(states[8], "minecraft:grass_block[snowy=true]");
        let sorted_by_id = states.iter().enumerate().all(|(id, name)| {
            BlockState::from_java_id(id as i32).to_string() == *name
        });
        assert!(sorted_by_id);
        assert!(BlockState::from_java_id(states.len() as i32).block().is_none());
        assert!(BlockState::from_java_id(-1).block().is_none());
    }

    #[test]
    fn blocks_know_how_they_break() {
        let block = |id| JavaBlock::by_identifier(id).unwrap();
        assert_eq!(block("stone").destroy_time(), 1.5);
        assert!(block("stone").requires_correct_tool_for_drops());
        assert_eq!(block("bedrock").destroy_time(), -1.0);
        assert_eq!(block("oak_planks").push_reaction(), PistonBehavior::PushPull);
        assert_eq!(block("oak_sapling").push_reaction(), PistonBehavior::Popped);
        assert_eq!(block("red_glazed_terracotta").push_reaction(), PistonBehavior::Push);
        assert_eq!(block("moving_piston").push_reaction(), PistonBehavior::Immoveable);
    }

    #[test]
    fn states_are_found_by_how_they_are_written() {
        for state in JavaBlock::all().iter().flat_map(JavaBlock::states) {
            let found = BlockState::by_identifier(&state.to_string());
            assert_eq!(found, Some(state));
            assert_eq!(state.identifier(), state.to_string().split('[').next());
        }
        for unknown in [
            "stone",
            "minecraft:sand_castle",
            "minecraft:grass_block",
            "minecraft:grass_block[snowy=maybe]",
            "minecraft:grass_block[snowy=true,facing=up]",
            "minecraft:grass_block[facing=up]",
            "minecraft:stone[snowy=true]",
        ] {
            assert!(BlockState::by_identifier(unknown).is_none(), "{unknown}");
        }
    }

    #[test]
    fn blocks_know_what_their_class_needs() {
        let block = |id| JavaBlock::by_identifier(id).unwrap();
        assert_eq!(block("minecraft:red_wall_banner").dye_color(), Some(14));
        assert_eq!(block("minecraft:red_wool").dye_color(), None);
        assert_eq!(block("minecraft:potted_azalea_bush").flower(), Some("azalea"));
        assert!(block("minecraft:player_wall_head").is_player_head());
        assert!(!block("minecraft:zombie_head").is_player_head());
        assert_eq!(block("oak_shelf").block_entity_type(), Some(BlockEntityType::Shelf));
        assert_eq!(block("stone").block_entity_type(), None);
    }

    #[test]
    fn blocks_know_their_item() {
        let item = |id| JavaBlock::by_identifier(id).unwrap().item_identifier();
        assert_eq!(item("stone").as_deref(), Some("minecraft:stone"));
        assert_eq!(item("tripwire").as_deref(), Some("minecraft:string"));
        assert_eq!(item("water_cauldron").as_deref(), Some("minecraft:cauldron"));
        assert_eq!(item("oak_wall_hanging_sign").as_deref(), Some("minecraft:oak_hanging_sign"));
        assert_eq!(item("air"), None);
        assert_eq!(item("potted_fern"), None);
        assert!(JavaBlock::is_block_item("minecraft:powder_snow_bucket"));
        assert!(!JavaBlock::is_block_item("minecraft:wheat"));
        assert!(!JavaBlock::is_block_item("minecraft:air"));
    }
}
