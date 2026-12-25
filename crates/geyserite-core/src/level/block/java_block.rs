//! The blocks of Java Edition and the properties of their states
//!
//! Ported from: org/geysermc/geyser/level/block/type/Block.java
//! Ported from: org/geysermc/geyser/item/type/BlockItem.java
//! Ported from: org/geysermc/geyser/level/block/type/BlockState.java
//! Ported from: org/geysermc/geyser/level/block/type/BannerBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/ChestBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/WallSkullBlock.java
//! Ported from: org/geysermc/geyser/level/block/property/Property.java
//! Ported from: org/geysermc/geyser/level/block/property/BasicEnumProperty.java
//! Ported from: org/geysermc/geyser/level/block/property/BooleanProperty.java
//! Ported from: org/geysermc/geyser/level/block/property/EnumProperty.java
//! Ported from: org/geysermc/geyser/level/block/property/IntegerProperty.java
//! Ported from: org/geysermc/geyser/level/block/property/Properties.java
//! Ported from: org/geysermc/geyser/level/block/property/ChestType.java
//! Ported from: org/geysermc/geyser/level/block/property/FrontAndTop.java
//! Ported from: org/geysermc/geyser/level/block/type/ButtonBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/FurnaceBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/TrapDoorBlock.java
//! Ported from: org/geysermc/geyser/item/type/BlockItem.java
//!
//! `block_states.json` has the blocks of Blocks.java with the values of their properties. It and
//! `block_hardness.json` are extracted by `tools/extract_block_states.ts` and
//! `tools/extract_block_hardness.ts`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::iter::repeat_n;
use std::sync::OnceLock;

use geyserite_api::block::custom::nonvanilla::JavaBlockState;
use geyserite_protocol_java::data::component::HolderSet;
use geyserite_protocol_java::data::BlockEntityType;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::level::physics::{Direction, PistonBehavior};
use crate::registry::java::JavaRegistries;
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

/// The blocks that mods add to the Java server, by the IDs the server has for them
#[derive(Debug)]
pub struct NonVanillaBlocks {
    /// Java has a block for each of the states too, because they can differ in how they are mined
    by_state: BTreeMap<i32, JavaBlock>,
    state_by_identifier: HashMap<String, i32>,
    waterlogged: HashSet<i32>,
}

static NON_VANILLA: OnceLock<NonVanillaBlocks> = OnceLock::new();

impl NonVanillaBlocks {
    /// The states have to come after the ones of vanilla
    ///
    /// Ported from: `CustomBlockRegistryPopulator.populateNonVanilla`
    pub fn new<'a>(
        states: impl IntoIterator<Item = &'a dyn JavaBlockState>,
    ) -> Result<Self, String> {
        let vanilla_states = JavaBlock::vanilla_states() as i32;
        let mut blocks = Self {
            by_state: BTreeMap::new(),
            state_by_identifier: HashMap::new(),
            waterlogged: HashSet::new(),
        };
        for state in states {
            let (identifier, java_id) = (state.identifier(), state.java_id());
            if java_id < vanilla_states {
                return Err(format!(
                    "Non vanilla custom block state overrides runtime ID must start after the last \
                     vanilla block state ({vanilla_states})"
                ));
            }
            let block = JavaBlock {
                identifier: identifier.split('[').next().unwrap_or_default().to_string(),
                states: Vec::new(),
                block_entity_type: None,
                class: BlockClass::Block,
                argument: None,
                item: None,
                first_state: java_id,
                registry_id: state.state_group_id(),
                breaking: Breaking {
                    destroy_time: state.block_hardness(),
                    requires_correct_tool: !state.can_break_with_hand(),
                    push_reaction: state.piston_behavior().map(str::to_string),
                },
            };
            if blocks.by_state.insert(java_id, block).is_some() {
                return Err(format!(
                    "Duplicate runtime ID {java_id} for non vanilla Java block state {identifier}"
                ));
            }
            blocks.state_by_identifier.insert(identifier.to_string(), java_id);
            if state.waterlogged() {
                blocks.waterlogged.insert(java_id);
            }
        }
        Ok(blocks)
    }

    /// Makes them known to everything that asks for a block. Only the first call has an effect.
    pub fn register(self) {
        let _ = NON_VANILLA.set(self);
    }

    /// Whether a mod says that water is in the block with the state
    pub(super) fn is_waterlogged(state: i32) -> bool {
        NON_VANILLA.get().is_some_and(|blocks| blocks.waterlogged.contains(&state))
    }

    fn last_state(&self) -> Option<i32> {
        Some(*self.by_state.last_key_value()?.0)
    }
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
    /// Every block of vanilla in the order of Blocks.java, which is the one of their state ids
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

    /// How many states all blocks of vanilla have together
    pub fn vanilla_states() -> usize {
        Self::all().last().map_or(0, |block| (block.first_state + block.state_count()) as usize)
    }

    /// The highest state id plus one, with the blocks of mods
    ///
    /// Ported from: `BlockRegistries.BLOCK_STATES.get().size()`
    pub fn total_states() -> usize {
        let last = NON_VANILLA.get().and_then(NonVanillaBlocks::last_state);
        last.map_or_else(Self::vanilla_states, |last| last as usize + 1)
    }

    /// The blocks of mods with their registry ids. The states of a block share one entry.
    pub(crate) fn non_vanilla() -> impl Iterator<Item = (i32, &'static JavaBlock)> {
        let blocks = NON_VANILLA.get().into_iter().flat_map(|blocks| blocks.by_state.values());
        blocks.map(|block| (block.registry_id, block))
    }

    /// Finds a block of vanilla
    pub fn by_identifier(identifier: &str) -> Option<&'static JavaBlock> {
        static BLOCKS: OnceLock<HashMap<&str, &JavaBlock>> = OnceLock::new();
        let blocks =
            BLOCKS.get_or_init(|| Self::all().iter().map(|block| (block.id(), block)).collect());
        blocks.get(identifier.strip_prefix(NAMESPACE).unwrap_or(identifier)).copied()
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The identifier, without its namespace if it's a block of vanilla
    pub fn id(&self) -> &str {
        self.identifier.strip_prefix(NAMESPACE).unwrap_or(&self.identifier)
    }

    /// Whether it comes from a mod of the Java server
    pub fn is_non_vanilla(&self) -> bool {
        self.first_state >= Self::vanilla_states() as i32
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
        session.java_registries().is_in_set(JavaRegistries::BLOCK, blocks, self.registry_id)
    }

    /// The item that places the block, without its namespace
    fn item(&self) -> Option<&str> {
        let item = self.item.as_deref().unwrap_or(self.id());
        // Java doesn't know which item places the block of a mod either
        (item != "air" && !self.is_non_vanilla()).then_some(item)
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
        /// The index of the block of every vanilla state, as this is asked for all the time
        static INDEXES: OnceLock<Box<[u16]>> = OnceLock::new();
        let blocks = JavaBlock::all();
        let indexes = INDEXES.get_or_init(|| {
            let states = |(index, block): (usize, &JavaBlock)| repeat_n(index as u16, block.state_count() as usize);
            blocks.iter().enumerate().flat_map(states).collect()
        });
        if let Some(index) = indexes.get(usize::try_from(self.java_id()).ok()?) {
            return blocks.get(usize::from(*index));
        }
        let non_vanilla = NON_VANILLA.get()?;
        if self.java_id() > non_vanilla.last_state()? {
            return None;
        }
        // IDs between the blocks of mods are air
        Some(non_vanilla.by_state.get(&self.java_id()).unwrap_or(&blocks[0]))
    }

    /// Whether the block comes from a mod of the Java server
    ///
    /// Ported from: `BlockRegistries.NON_VANILLA_BLOCK_IDS.get().get(int)`
    pub fn is_non_vanilla(&self) -> bool {
        self.block().is_some_and(JavaBlock::is_non_vanilla)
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
        if let Some(id) = NON_VANILLA.get().and_then(|blocks| blocks.state_by_identifier.get(state)) {
            return Some(BlockState::from_java_id(*id));
        }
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

/// Adds the blocks of a mod, which are the same ones in all tests. Returns the ID of the first
/// state: two states of `mymod:crate`, a gap of two, and `mymod:lamp`.
#[cfg(test)]
pub(crate) fn register_mod_blocks() -> i32 {
    use super::geyser_java_block_state::{Builder, GeyserJavaBlockState};

    let first = JavaBlock::vanilla_states() as i32 + 3;
    let state = |identifier: &str, id: i32, block: i32, edit: fn(&mut Builder)| {
        let mut builder = GeyserJavaBlockState::builder();
        builder.identifier(identifier.to_string()).java_id(first + id).state_group_id(block);
        edit(&mut builder);
        builder.build().unwrap()
    };
    let states = [
        state("mymod:crate[open=false]", 0, MOD_CRATE_ID, |it| {
            it.block_hardness(2.0).piston_behavior(Some("popped".to_string()));
        }),
        state("mymod:crate[open=true]", 1, MOD_CRATE_ID, |it| {
            it.block_hardness(4.0).can_break_with_hand(true).waterlogged(true);
        }),
        state("mymod:lamp", 4, MOD_CRATE_ID + 2, |it| {
            it.block_hardness(-1.0).can_break_with_hand(true);
        }),
    ];
    let states = states.iter().map(|state| state as &dyn JavaBlockState);
    NonVanillaBlocks::new(states).unwrap().register();
    first
}

/// The registry ID of `mymod:crate`
#[cfg(test)]
pub(crate) const MOD_CRATE_ID: i32 = 5000;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::GeyserJavaBlockState;
    use crate::registry::java::JavaRegistryProvider;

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
        assert!(BlockState::from_java_id(i32::MAX).block().is_none());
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
    fn blocks_of_mods_are_known() {
        let first = register_mod_blocks();
        let state = |id| BlockState::from_java_id(first + id);
        let closed = state(0).block().unwrap();
        assert_eq!((closed.identifier(), closed.id()), ("mymod:crate", "mymod:crate"));
        assert_eq!(closed.push_reaction(), PistonBehavior::Popped);
        assert_eq!(state(1).block().unwrap().push_reaction(), PistonBehavior::PushPull);
        assert_eq!((closed.block_entity_type(), closed.item_identifier()), (None, None));
        assert_eq!(closed.states().map(|it| it.java_id()).collect::<Vec<_>>(), [first]);
        // Every state is mined in its own way
        let mining = |id| {
            let block = state(id).block().unwrap();
            (block.destroy_time(), block.requires_correct_tool_for_drops(), block.registry_id())
        };
        assert_eq!(mining(0), (2.0, true, MOD_CRATE_ID));
        assert_eq!(mining(1), (4.0, false, MOD_CRATE_ID));
        assert_eq!(mining(4), (-1.0, false, MOD_CRATE_ID + 2));

        // Java doesn't know their properties, only the whole text
        assert_eq!(state(1).to_string(), "mymod:crate");
        assert_eq!(state(1).value("open"), None);
        assert_eq!(BlockState::by_identifier("mymod:crate[open=true]"), Some(state(1)));
        assert_eq!(BlockState::by_identifier("mymod:crate"), None);

        // Everything between them is air
        for gap in [-3, -1, 2, 3] {
            assert_eq!(state(gap).identifier(), Some("minecraft:air"));
            assert!(!state(gap).is_non_vanilla());
        }
        assert!(state(4).is_non_vanilla() && state(5).block().is_none());
        assert_eq!(JavaBlock::total_states() as i32, first + 5);
        assert!(!state(-4).is_non_vanilla());
        assert_ne!(state(-4).identifier(), Some("minecraft:air"));
    }

    #[test]
    fn blocks_of_mods_have_the_ids_that_tags_use() {
        register_mod_blocks();
        let registries = JavaRegistryProvider::default();
        let blocks = registries.registry(JavaRegistries::BLOCK);
        let name = |id| blocks.get(id).map(|block| block.identifier());
        assert_eq!((name(0), name(1)), (Some("minecraft:air"), Some("minecraft:stone")));
        assert_eq!(name(MOD_CRATE_ID), Some("mymod:crate"));
        assert_eq!((name(MOD_CRATE_ID + 1), name(MOD_CRATE_ID + 2)), (None, Some("mymod:lamp")));
        assert_eq!((name(MOD_CRATE_ID + 3), name(-1)), (None, None));
        assert_eq!(blocks.id("mymod:lamp"), Some(MOD_CRATE_ID + 2));
        assert_eq!((blocks.id("minecraft:stone"), blocks.id("lamp")), (Some(1), None));
        let names: Vec<_> = blocks.keys().collect();
        assert_eq!((names.len(), names[1]), (JavaBlock::all().len() + 2, "minecraft:stone"));
        assert_eq!(names.last(), Some(&"mymod:lamp"));
    }

    #[test]
    fn wrong_ids_of_blocks_of_mods_are_an_error() {
        let vanilla = JavaBlock::vanilla_states() as i32;
        let blocks = |ids: [i32; 2]| {
            let states = ids.map(|id| {
                let mut state = GeyserJavaBlockState::builder();
                state.identifier(format!("mymod:block[id={id}]")).java_id(id).build().unwrap()
            });
            NonVanillaBlocks::new(states.iter().map(|it| it as &dyn JavaBlockState)).err()
        };
        assert_eq!(blocks([vanilla, vanilla + 1]), None);
        assert_eq!(
            blocks([vanilla + 1, vanilla - 1]).unwrap(),
            format!(
                "Non vanilla custom block state overrides runtime ID must start after the last \
                 vanilla block state ({vanilla})"
            )
        );
        assert_eq!(
            blocks([vanilla, vanilla]).unwrap(),
            format!(
                "Duplicate runtime ID {vanilla} for non vanilla Java block state \
                 mymod:block[id={vanilla}]"
            )
        );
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

    /// The values that aren't in the order of the alphabet decide the ids of the states
    #[test]
    fn values_have_the_order_of_java() {
        let values = |id: &str, property: &str| {
            let block = JavaBlock::by_identifier(id).unwrap();
            let (_, values) = block.states.iter().find(|(name, _)| name == property).unwrap();
            values.clone()
        };
        assert_eq!(values("chest", "type"), ["single", "left", "right"]);
        let orientations = values("crafter", "orientation");
        assert_eq!(orientations.len(), 12);
        assert_eq!(orientations[0], "down_east");
        let instruments = values("note_block", "instrument");
        assert_eq!(instruments.len(), 27);
        let pling = instruments.iter().position(|it| it == "pling").unwrap();
        let trumpets = ["trumpet", "trumpet_exposed", "trumpet_oxidized", "trumpet_weathered"];
        assert_eq!(instruments[pling + 1..pling + 5], trumpets);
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
