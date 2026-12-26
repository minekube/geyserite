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
//! `tools/extract_block_hardness.ts`. The program reads `tables/java_blocks.bin`, which a test makes
//! from both.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use geyserite_api::block::custom::nonvanilla::JavaBlockState;
use geyserite_protocol_java::data::component::HolderSet;
use geyserite_protocol_java::data::BlockEntityType;

use crate::level::physics::{Direction, PistonBehavior};
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::tables::Parts;

static TABLE: Parts = Parts::new(include_bytes!("../../../tables/java_blocks.bin"));

/// The parts of the table. Most lists have an entry for each block, in the order of Blocks.java.
mod part {
    /// The different texts, the first one is empty
    pub const TEXTS: usize = 0;
    /// The different lists of properties, the first one is empty. A property is a list of its name and
    /// its values.
    pub const PROPERTIES: usize = 1;
    /// The registry IDs of the blocks in the order of their identifiers
    pub const BY_NAME: usize = 2;
    /// With their namespace
    pub const IDENTIFIERS: usize = 3;
    /// The number of its list
    pub const PROPERTIES_OF_BLOCKS: usize = 4;
    /// The place in [`super::BlockClass::ALL`]
    pub const CLASSES: usize = 5;
    /// 0 for none, or one more than the ID of the type
    pub const BLOCK_ENTITIES: usize = 6;
    /// The number of its text
    pub const ARGUMENTS: usize = 7;
    /// The number of its text, 0 if the item has the name of the block
    pub const ITEMS: usize = 8;
    /// The bits of an `f32`
    pub const DESTROY_TIMES: usize = 9;
    pub const REQUIRES_TOOL: usize = 10;
    /// The number of its text
    pub const PUSH_REACTIONS: usize = 11;
    /// The registry ID of the block of every state, as this is asked for all the time
    pub const BLOCKS_OF_STATES: usize = 12;
}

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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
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

impl BlockClass {
    const ALL: [Self; 16] = [
        Self::Block,
        Self::BannerBlock,
        Self::BedBlock,
        Self::ButtonBlock,
        Self::CauldronBlock,
        Self::ChestBlock,
        Self::DoorBlock,
        Self::FlowerPotBlock,
        Self::FurnaceBlock,
        Self::LecternBlock,
        Self::MovingPistonBlock,
        Self::PistonBlock,
        Self::ShulkerBoxBlock,
        Self::SkullBlock,
        Self::TrapDoorBlock,
        Self::WallSkullBlock,
    ];
}

#[derive(Debug)]
pub struct JavaBlock {
    /// With its namespace
    identifier: &'static str,
    first_state: i32,
    state_count: i32,
    registry_id: i32,
    destroy_time: f32,
    /// Which of the lists in the table has its properties
    properties: u16,
    /// Which of the texts in the table the constructor of the subclass gets on top of the identifier
    argument: u16,
    /// Which of the texts in the table is the name of its item, 0 if it has the name of the block
    item: u16,
    block_entity_type: Option<BlockEntityType>,
    class: BlockClass,
    push_reaction: PistonBehavior,
    requires_correct_tool: bool,
}

/// A property of a block with its values
#[derive(Clone, Copy)]
struct Property(Parts);

impl Property {
    fn name(self) -> &'static str {
        self.0.text(0)
    }

    fn value_count(self) -> i32 {
        self.0.len() as i32 - 1
    }

    fn value(self, index: i32) -> &'static str {
        self.0.text(index as usize + 1)
    }

    fn values(self) -> impl Iterator<Item = &'static str> {
        (0..self.value_count()).map(move |index| self.value(index))
    }

    fn index_of(self, value: &str) -> Option<i32> {
        (0..self.value_count()).find(|index| self.value(*index) == value)
    }
}

fn text(number: u16) -> Option<&'static str> {
    (number != 0).then(|| TABLE.parts(part::TEXTS).text(number.into()))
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
            // They stay until the process ends, like the ones of vanilla
            let block = JavaBlock {
                identifier: identifier.split('[').next().unwrap_or_default().to_string().leak(),
                first_state: java_id,
                state_count: 1,
                registry_id: state.state_group_id(),
                destroy_time: state.block_hardness(),
                properties: 0,
                argument: 0,
                item: 0,
                block_entity_type: None,
                class: BlockClass::Block,
                push_reaction: state.piston_behavior().map_or_else(Default::default, PistonBehavior::by_name),
                requires_correct_tool: !state.can_break_with_hand(),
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

impl JavaBlock {
    /// Every block of vanilla in the order of Blocks.java, which is the one of their state ids
    pub fn all() -> &'static [JavaBlock] {
        static BLOCKS: OnceLock<Vec<JavaBlock>> = OnceLock::new();
        BLOCKS.get_or_init(|| {
            let mut next_state = 0;
            let number = |part, block| TABLE.numbers::<2>(part).at(block) as u16;
            let byte = |part, block| TABLE.numbers::<1>(part).at(block);
            let block = |id| {
                let properties = number(part::PROPERTIES_OF_BLOCKS, id);
                let state_count = properties_of(properties).map(Property::value_count).product();
                let first_state = next_state;
                next_state += state_count;
                let block_entity = byte(part::BLOCK_ENTITIES, id).checked_sub(1);
                let push_reaction = text(number(part::PUSH_REACTIONS, id));
                JavaBlock {
                    identifier: TABLE.parts(part::IDENTIFIERS).text(id),
                    first_state,
                    state_count,
                    registry_id: id as i32,
                    destroy_time: f32::from_bits(TABLE.numbers::<4>(part::DESTROY_TIMES).at(id) as u32),
                    properties,
                    argument: number(part::ARGUMENTS, id),
                    item: number(part::ITEMS, id),
                    block_entity_type: block_entity.and_then(|id| BlockEntityType::from_id(id as i32)),
                    class: BlockClass::ALL[byte(part::CLASSES, id)],
                    push_reaction: push_reaction.map_or_else(Default::default, PistonBehavior::by_name),
                    requires_correct_tool: byte(part::REQUIRES_TOOL, id) != 0,
                }
            };
            (0..TABLE.parts(part::IDENTIFIERS).len()).map(block).collect()
        })
    }

    /// How many states all blocks of vanilla have together
    pub fn vanilla_states() -> usize {
        Self::all().last().map_or(0, |block| (block.first_state + block.state_count) as usize)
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
        let id = identifier.strip_prefix(NAMESPACE).unwrap_or(identifier);
        let blocks = Self::all();
        let by_name = TABLE.numbers::<2>(part::BY_NAME);
        let place = by_name.partition_point(|block| blocks[block].id() < id);
        by_name.get(place).map(|block| &blocks[block]).filter(|block| block.id() == id)
    }

    pub fn identifier(&self) -> &'static str {
        self.identifier
    }

    /// The identifier, without its namespace if it's a block of vanilla
    pub fn id(&self) -> &'static str {
        self.identifier.strip_prefix(NAMESPACE).unwrap_or(self.identifier)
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
        self.destroy_time
    }

    pub fn requires_correct_tool_for_drops(&self) -> bool {
        self.requires_correct_tool
    }

    pub fn push_reaction(&self) -> PistonBehavior {
        self.push_reaction
    }

    /// Whether the block is in a list or a tag of the server
    ///
    /// Ported from: `Block.is(GeyserSession, HolderSet)`
    pub fn is(&self, session: &GeyserSession, blocks: &HolderSet) -> bool {
        session.java_registries().is_in_set(JavaRegistries::BLOCK, blocks, self.registry_id)
    }

    /// The item that places the block, without its namespace
    fn item(&self) -> Option<&'static str> {
        let item = text(self.item).unwrap_or(self.id());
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
            .then(|| text(self.argument)?.parse().ok())
            .flatten()
    }

    /// The identifier of the plant in a flower pot, without its namespace
    pub fn flower(&self) -> Option<&'static str> {
        // An empty one has air in the table
        text(self.argument).filter(|flower| self.class == BlockClass::FlowerPotBlock && *flower != "air")
    }

    /// Whether this is the head of a player, on the ground or at a wall
    pub fn is_player_head(&self) -> bool {
        self.is_skull() && text(self.argument) == Some("player")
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
        (first..first + self.state_count).map(BlockState::from_java_id)
    }

    pub fn has_property(&self, property: &str) -> bool {
        self.properties().any(|it| it.name() == property)
    }

    /// The last one changes fastest
    fn properties(&self) -> impl DoubleEndedIterator<Item = Property> {
        properties_of(self.properties)
    }

    /// Reads a value of a property of the block, `None` if the property can't have it
    ///
    /// Ported from: `Property.valueOf`
    pub fn parse_value<'a>(&self, property: &str, value: &'a str) -> Option<PropertyValue<'a>> {
        let values = self.properties().find(|it| it.name() == property)?;
        if values.value(0).parse::<i32>().is_ok() {
            let number: i32 = value.parse().ok()?;
            let is_known = values.values().any(|it| it.parse() == Ok(number));
            return is_known.then_some(PropertyValue::Number(number));
        }
        let index = values.index_of(value)?;
        Some(match property {
            "facing" | "vertical_direction" => PropertyValue::Number(direction(value)? as i32),
            // The other enums of Java that aren't in the order of the alphabet
            "orientation" => PropertyValue::Number(index),
            "type" if self.class == BlockClass::ChestBlock => PropertyValue::Number(index),
            _ => PropertyValue::Text(value),
        })
    }
}

fn properties_of(list: u16) -> impl DoubleEndedIterator<Item = Property> {
    let list = TABLE.parts(part::PROPERTIES).parts(list.into());
    (0..list.len()).map(move |property| Property(list.parts(property)))
}

/// Reading the block and the properties. In Java every state carries them; here they follow from
/// the id.
impl BlockState {
    pub fn block(&self) -> Option<&'static JavaBlock> {
        let blocks = JavaBlock::all();
        let index = usize::try_from(self.java_id()).ok()?;
        if let Some(block) = TABLE.numbers::<2>(part::BLOCKS_OF_STATES).get(index) {
            return blocks.get(block);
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
        for property in block.properties() {
            let value = properties.next()?.strip_prefix(property.name())?.strip_prefix('=')?;
            index = index * property.value_count() + property.index_of(value)?;
        }
        let state = BlockState::from_java_id(block.first_state + index);
        properties.next().is_none().then_some(state)
    }

    /// The value of a property, or `None` if the block doesn't have it
    ///
    /// Ported from: `BlockState.getValue`
    pub fn value(&self, property: &str) -> Option<&'static str> {
        let block = self.block()?;
        let mut rest = self.java_id() - block.first_state;
        for its_property in block.properties().rev() {
            let count = its_property.value_count();
            if its_property.name() == property {
                return Some(its_property.value(rest % count));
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
        for its_property in block.properties().rev() {
            let count = its_property.value_count();
            if its_property.name() == property {
                let old = (self.java_id() - block.first_state) / step % count;
                let new = its_property.index_of(value)?;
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
        let mut separator = '[';
        for property in block.properties() {
            let name = property.name();
            write!(f, "{separator}{name}={}", self.value(name).unwrap_or_default())?;
            separator = ',';
        }
        if separator == '[' { Ok(()) } else { write!(f, "]") }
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
    use serde::de::DeserializeOwned;
    use serde::Deserialize;

    use super::*;
    use crate::level::block::GeyserJavaBlockState;
    use crate::registry::java::JavaRegistryProvider;
    use crate::tables::making::{self, Distinct};
    use std::iter::repeat_n;

    /// A block of `block_states.json`
    #[derive(Deserialize)]
    struct BlockEntry {
        /// Without its namespace
        id: String,
        /// The properties with their values, the last of which changes fastest
        #[serde(default)]
        states: Vec<(String, Vec<String>)>,
        #[serde(default)]
        entity: Option<String>,
        #[serde(default)]
        class: BlockClass,
        #[serde(default)]
        argument: Option<String>,
        #[serde(default)]
        item: Option<String>,
    }

    /// What Blocks.java says about breaking and moving a block
    #[derive(Deserialize)]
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

    fn load_blocks() -> Vec<(BlockEntry, Breaking)> {
        let blocks: Vec<BlockEntry> = load_mapping("block_states.json");
        let mut breaking: HashMap<String, Breaking> = load_mapping("block_hardness.json");
        let blocks = blocks.into_iter().map(|block| {
            let breaking = breaking.remove(&block.id).unwrap_or_else(|| panic!("no hardness of {}", block.id));
            (block, breaking)
        });
        blocks.collect()
    }

    fn block_entity_type(name: &str) -> BlockEntityType {
        let mut types = (0..).map_while(BlockEntityType::from_id);
        types.find(|it| it.name() == name).unwrap_or_else(|| panic!("unknown block entity type {name}"))
    }

    #[test]
    fn java_blocks_table_fits() {
        let blocks = load_blocks();
        let (mut texts, mut lists) = (Distinct::default(), Distinct::default());
        // The first ones are for blocks without any
        assert_eq!((texts.number_of(""), lists.number_of(making::parts::<&str>([]))), (0, 0));

        let mut by_name: Vec<_> = (0..blocks.len()).collect();
        by_name.sort_unstable_by_key(|id| &blocks[*id].0.id);
        let properties = blocks.iter().map(|(block, _)| {
            let properties = block.states.iter();
            lists.number_of(making::parts(
                properties.map(|(name, values)| making::parts([name].into_iter().chain(values))),
            ))
        });
        let properties: Vec<_> = properties.collect();
        let mut numbers_of = |text_of: fn(&(BlockEntry, Breaking)) -> Option<&String>| {
            making::numbers::<2>(blocks.iter().map(|block| text_of(block).map_or(0, |text| texts.number_of(text))))
        };
        let arguments = numbers_of(|(block, _)| block.argument.as_ref());
        let items = numbers_of(|(block, _)| block.item.as_ref());
        let push_reactions = numbers_of(|(_, breaking)| breaking.push_reaction.as_ref());
        let entities = blocks.iter().map(|(block, _)| {
            block.entity.as_ref().map_or(0, |name| block_entity_type(name) as usize + 1)
        });
        let class = |class| BlockClass::ALL.iter().position(|it| *it == class).unwrap();
        let states = blocks.iter().enumerate().flat_map(|(id, (block, _))| {
            repeat_n(id, block.states.iter().map(|(_, values)| values.len()).product())
        });
        // In the order of `part`
        let table = making::parts([
            making::parts(texts.parts),
            making::parts(lists.parts),
            making::numbers::<2>(by_name),
            making::parts(blocks.iter().map(|(block, _)| format!("{NAMESPACE}{}", block.id))),
            making::numbers::<2>(properties),
            making::numbers::<1>(blocks.iter().map(|(block, _)| class(block.class))),
            making::numbers::<1>(entities),
            arguments,
            items,
            making::numbers::<4>(blocks.iter().map(|(_, breaking)| breaking.destroy_time.to_bits() as usize)),
            making::numbers::<1>(blocks.iter().map(|(_, breaking)| usize::from(breaking.requires_correct_tool))),
            push_reactions,
            making::numbers::<2>(states),
        ]);
        making::check("java_blocks.bin", include_bytes!("../../../tables/java_blocks.bin"), &table);
    }

    #[test]
    fn every_block_is_like_in_the_files() {
        let mut next_state = 0;
        assert_eq!(JavaBlock::all().len(), load_blocks().len());
        for (id, (expected, breaking)) in (0..).zip(load_blocks()) {
            let block = JavaBlock::by_identifier(&expected.id).unwrap();
            assert!(std::ptr::eq(block, &JavaBlock::all()[id as usize]), "{}", expected.id);
            assert!(std::ptr::eq(block, JavaBlock::by_identifier(block.identifier()).unwrap()));
            assert_eq!((block.id(), block.registry_id()), (expected.id.as_str(), id));
            assert_eq!(block.identifier(), format!("minecraft:{}", expected.id));

            let properties = block.properties().map(|it| (it.name().to_string(), it.values().map(str::to_string).collect()));
            assert_eq!(properties.collect::<Vec<_>>(), expected.states, "{}", expected.id);
            let states: Vec<_> = block.states().map(|state| state.java_id()).collect();
            let count: usize = expected.states.iter().map(|(_, values)| values.len()).product();
            assert_eq!(states, (next_state..next_state + count as i32).collect::<Vec<_>>());
            next_state += count as i32;

            assert_eq!(block.class(), expected.class);
            assert_eq!(block.block_entity_type(), expected.entity.as_deref().map(block_entity_type));
            assert_eq!(text(block.argument), expected.argument.as_deref());
            assert_eq!(text(block.item), expected.item.as_deref());
            assert_eq!(block.destroy_time(), breaking.destroy_time);
            assert_eq!(block.requires_correct_tool_for_drops(), breaking.requires_correct_tool);
            let push_reaction = breaking.push_reaction.as_deref().map(PistonBehavior::by_name);
            assert_eq!(block.push_reaction(), push_reaction.unwrap_or_default());
        }
        assert_eq!(JavaBlock::vanilla_states(), next_state as usize);
        for unknown in ["", "minecraft:", "nothing", "mod:stone", "zzz"] {
            assert!(JavaBlock::by_identifier(unknown).is_none(), "{unknown}");
        }
    }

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
        assert_eq!(block("minecraft:flower_pot").flower(), None);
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
            block.properties().find(|it| it.name() == property).unwrap().values().collect::<Vec<_>>()
        };
        assert_eq!(values("chest", "type"), ["single", "left", "right"]);
        let orientations = values("crafter", "orientation");
        assert_eq!(orientations.len(), 12);
        assert_eq!(orientations[0], "down_east");
        let instruments = values("note_block", "instrument");
        assert_eq!(instruments.len(), 27);
        let pling = instruments.iter().position(|it| *it == "pling").unwrap();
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
