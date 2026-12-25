//! Available commands packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AvailableCommandsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AvailableCommandsPacket.java
//!
//! Serializers:
//! - v291: Base implementation
//! - v340: Added chained subcommands (inline format)
//! - v388: Added command enum constraints
//! - v448: Added chaining flag to overloads, flags as u16
//! - v594: Added param options, subcommand values array (indexed format)
//! - v898: Permission as string, larger index sizes (i32 for enums/subcommands),
//!         VarInt for subcommand values
//!
//! Packet ID: 76
//!
//! Tier 2 packet: Very complex command data structure.
//!
//! This packet sends available commands and their syntax to the client for
//! autocomplete and validation. Due to its complexity, this implementation
//! stores raw data for serialization and provides structured access to
//! parsed commands.
//!
//! ## Data Structure
//! The packet contains:
//! - Enum values (shared string pool)
//! - Subcommand values (v594+, shared string pool for chained subcommands)
//! - Postfixes (for parameter validation)
//! - Enums (named sets of enum values)
//! - Chained subcommands (v594+)
//! - Commands (with overloads and parameters)
//! - Soft enums (dynamic enums that can be updated)
//! - Enum constraints (v388+)

use bytes::{BufMut, Bytes, BytesMut};
use indexmap::IndexSet;
use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::packet::update_soft_enum::{CommandEnumConstraint, CommandEnumData};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

// Flag constants for parameter types
const ARG_FLAG_VALID: i32 = 0x100000;
const ARG_FLAG_ENUM: i32 = 0x200000;
const ARG_FLAG_POSTFIX: i32 = 0x1000000;
const ARG_FLAG_SOFT_ENUM: i32 = 0x4000000;

/// Permission level string names used in v898+ serialization.
/// Order matches CommandPermissionLevel enum ordinal values.
const PERMISSION_LEVEL_STRINGS: [&str; 6] =
    ["any", "gamedirectors", "admin", "host", "owner", "internal"];

/// Command permission level
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CommandPermissionLevel {
    #[default]
    Any = 0,
    GameDirectors = 1,
    Admin = 2,
    Host = 3,
    Owner = 4,
    Internal = 5,
}

impl CommandPermissionLevel {
    pub fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Any,
            1 => Self::GameDirectors,
            2 => Self::Admin,
            3 => Self::Host,
            4 => Self::Owner,
            5 => Self::Internal,
            _ => Self::Any,
        }
    }

    /// Convert from string name (v898+).
    pub fn from_string(s: &str) -> Self {
        match s {
            "any" => Self::Any,
            "gamedirectors" => Self::GameDirectors,
            "admin" => Self::Admin,
            "host" => Self::Host,
            "owner" => Self::Owner,
            "internal" => Self::Internal,
            _ => Self::Any,
        }
    }

    /// Convert to string name (v898+).
    pub fn to_string_name(&self) -> &'static str {
        PERMISSION_LEVEL_STRINGS[*self as usize]
    }
}

/// Command data flags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CommandFlag {
    TestUsage = 0,
    HiddenFromCommandBlock = 1,
    HiddenFromPlayer = 2,
    HiddenFromAutomation = 3,
    LocalSync = 4,
    ExecuteDisallowed = 5,
    MessageType = 6,
    NotCheat = 7,
    Async = 8,
}

/// Chained subcommand value pair (v594+)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChainedSubCommandValue {
    /// First value in the pair
    pub first: String,
    /// Second value in the pair
    pub second: String,
}

impl ChainedSubCommandValue {
    pub fn new(first: impl Into<String>, second: impl Into<String>) -> Self {
        Self {
            first: first.into(),
            second: second.into(),
        }
    }
}

/// Chained subcommand data (v594+)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChainedSubCommandData {
    /// Subcommand name
    pub name: String,
    /// Value pairs for this subcommand
    pub values: Vec<ChainedSubCommandValue>,
}

impl ChainedSubCommandData {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            values: Vec::new(),
        }
    }

    pub fn with_values(name: impl Into<String>, values: Vec<ChainedSubCommandValue>) -> Self {
        Self {
            name: name.into(),
            values,
        }
    }
}

/// Command parameter data
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandParamData {
    /// Parameter name
    pub name: String,
    /// Whether this parameter is optional
    pub optional: bool,
    /// Enum data if this parameter uses an enum. Many parameters have the same one, for example with
    /// the names of all blocks.
    pub enum_data: Option<Arc<CommandEnumData>>,
    /// Parameter type ID
    pub param_type: i32,
    /// Postfix string for validation
    pub postfix: Option<String>,
    /// Parameter options (v594+)
    pub options: u8,
}

/// Command overload (a specific syntax for a command)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandOverloadData {
    /// Whether this overload supports chaining (v448+)
    pub chaining: bool,
    /// Parameters for this overload
    pub parameters: Vec<CommandParamData>,
}

/// Command data
#[derive(Debug, Clone, Default)]
pub struct CommandData {
    /// Command name
    pub name: String,
    /// Command description
    pub description: String,
    /// Command flags
    pub flags: HashSet<CommandFlag>,
    /// Required permission level
    pub permission: CommandPermissionLevel,
    /// Alias enum (if any)
    pub aliases: Option<CommandEnumData>,
    /// Chained subcommands (v594+)
    pub subcommands: Vec<ChainedSubCommandData>,
    /// Command overloads (different syntax options)
    pub overloads: Vec<CommandOverloadData>,
}

/// Packet ID: 76
///
/// Sent to provide available commands to the client.
///
/// ## Version History
/// - v291: Base implementation
/// - v340: Added chained subcommands
/// - v388: Added command enum constraints
/// - v448: Added chaining flag to overloads
/// - v594: Added param options
/// - v898: Added hidden parameter
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AvailableCommandsPacket.java
#[derive(Debug, Clone, Default)]
pub struct AvailableCommandsPacket {
    /// List of commands
    pub commands: Vec<CommandData>,
}

impl AvailableCommandsPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 76;

    /// Create a new empty AvailableCommandsPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with commands
    pub fn with_commands(commands: Vec<CommandData>) -> Self {
        Self { commands }
    }
}

impl VersionedPacket for AvailableCommandsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Build indexed collections
        let mut enum_values: IndexSet<&str> = IndexSet::new();
        let mut subcommand_values: IndexSet<&str> = IndexSet::new();
        let mut postfixes: IndexSet<&str> = IndexSet::new();
        let mut enums = EnumIndex::default();
        let mut subcommands: Vec<&ChainedSubCommandData> = Vec::new();
        let mut soft_enums = EnumIndex::default();
        let mut constraints: IndexSet<(usize, usize, Vec<u8>)> = IndexSet::new();

        for command in &self.commands {
            if let Some(ref aliases) = command.aliases {
                if enums.insert(aliases).is_some() {
                    enum_values.extend(aliases.values.keys().map(String::as_str));
                }
            }

            // v594+: Collect subcommand values
            if version >= 594 {
                for subcommand in &command.subcommands {
                    if !subcommands.contains(&subcommand) {
                        subcommands.push(subcommand);
                        for value in &subcommand.values {
                            subcommand_values.insert(&value.first);
                            subcommand_values.insert(&value.second);
                        }
                    }
                }
            }

            for overload in &command.overloads {
                for param in &overload.parameters {
                    if let Some(enum_data) = param.enum_data.as_deref() {
                        if enum_data.is_soft {
                            soft_enums.insert(enum_data);
                        } else if let Some(enum_index) = enums.insert(enum_data) {
                            for (value, value_constraints) in &enum_data.values {
                                let (value_index, _) = enum_values.insert_full(value);
                                if !value_constraints.is_empty() {
                                    let mut ids: Vec<u8> =
                                        value_constraints.iter().map(CommandEnumConstraint::id).collect();
                                    ids.sort_unstable();
                                    constraints.insert((value_index, enum_index, ids));
                                }
                            }
                        }
                    }

                    if let Some(ref postfix) = param.postfix {
                        postfixes.insert(postfix);
                    }
                }
            }
        }

        // Write enum values
        buf.write_unsigned_var_int(enum_values.len() as u32);
        for value in &enum_values {
            buf.write_string(value);
        }

        // v594+: Write subcommand values
        if version >= 594 {
            buf.write_unsigned_var_int(subcommand_values.len() as u32);
            for value in &subcommand_values {
                buf.write_string(value);
            }
        }

        // Write postfixes
        buf.write_unsigned_var_int(postfixes.len() as u32);
        for postfix in &postfixes {
            buf.write_string(postfix);
        }

        // Write enums with value indices
        write_enums(buf, &enum_values, &enums.enums, version)?;

        // v594+: Write chained subcommands
        if version >= 594 {
            buf.write_unsigned_var_int(subcommands.len() as u32);
            for subcommand in &subcommands {
                write_subcommand(buf, subcommand, &subcommand_values, version)?;
            }
        }

        // Write commands
        buf.write_unsigned_var_int(self.commands.len() as u32);
        for command in &self.commands {
            write_command(
                buf,
                command,
                &enums,
                &soft_enums,
                &postfixes,
                &subcommands,
                version,
            )?;
        }

        // Write soft enums
        buf.write_unsigned_var_int(soft_enums.enums.len() as u32);
        for soft_enum in &soft_enums.enums {
            buf.write_string(&soft_enum.name);
            buf.write_unsigned_var_int(soft_enum.values.len() as u32);
            for value in soft_enum.values.keys() {
                buf.write_string(value);
            }
        }

        // v388+: Write enum constraints
        if version >= 388 {
            buf.write_unsigned_var_int(constraints.len() as u32);
            for (value_index, enum_index, ids) in &constraints {
                buf.put_i32_le(*value_index as i32);
                buf.put_i32_le(*enum_index as i32);
                buf.write_unsigned_var_int(ids.len() as u32);
                buf.put_slice(ids);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Read enum values
        let enum_values_count = buf.read_unsigned_var_int()? as usize;
        let mut enum_values = Vec::new();
        for _ in 0..enum_values_count {
            enum_values.push(buf.read_string()?);
        }

        // v594+: Read subcommand values
        let mut subcommand_values: Vec<String> = Vec::new();
        if version >= 594 {
            let subcommand_values_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..subcommand_values_count {
                subcommand_values.push(buf.read_string()?);
            }
        }

        // Read postfixes
        let postfixes_count = buf.read_unsigned_var_int()? as usize;
        let mut postfixes = Vec::new();
        for _ in 0..postfixes_count {
            postfixes.push(buf.read_string()?);
        }

        // Read enums
        let mut enums = read_enums(buf, &enum_values, version)?;

        // v594+: Read chained subcommands
        let mut subcommands_list: Vec<ChainedSubCommandData> = Vec::new();
        if version >= 594 {
            let subcommands_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..subcommands_count {
                subcommands_list.push(read_subcommand(buf, &subcommand_values, version)?);
            }
        }

        // Read commands
        let commands_count = buf.read_unsigned_var_int()? as usize;
        let mut commands = Vec::new();
        let mut enum_uses = Vec::new();
        for _ in 0..commands_count {
            commands.push(read_command(
                buf,
                &mut enum_uses,
                &postfixes,
                &subcommands_list,
                version,
            )?);
        }

        // Read soft enums
        let soft_enums_count = buf.read_unsigned_var_int()? as usize;
        let mut soft_enums = Vec::new();
        for _ in 0..soft_enums_count {
            soft_enums.push(CommandEnumData::deserialize_soft(buf)?);
        }

        // v388+: Read enum constraints
        if version >= 388 {
            let constraints_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..constraints_count {
                let value_index = buf.read_i32_le()? as u32 as usize;
                let enum_index = buf.read_i32_le()? as u32 as usize;
                let constraints = enum_values
                    .get(value_index)
                    .and_then(|value| enums.get_mut(enum_index)?.values.get_mut(value))
                    .ok_or_else(|| {
                        ProtocolError::DeserializeError(format!("Value {value_index} is not in the enum {enum_index}"))
                    })?;
                let ids_count = buf.read_unsigned_var_int()? as usize;
                for _ in 0..ids_count {
                    let id = buf.read_u8()?;
                    constraints.insert(CommandEnumConstraint::from_id(id).ok_or_else(|| {
                        ProtocolError::DeserializeError(format!("Unknown command enum constraint: {id}"))
                    })?);
                }
            }
        }

        // The enums are only complete now
        let [enums, soft_enums] =
            [enums, soft_enums].map(|enums| enums.into_iter().map(Arc::new).collect::<Vec<_>>());
        let mut enum_uses = enum_uses.into_iter();
        let mut next_enum = || {
            let (known, index) = match enum_uses.next() {
                None | Some(EnumUse::None) => return Ok(None),
                Some(EnumUse::Hard(index)) => (&enums, index),
                Some(EnumUse::Soft(index)) => (&soft_enums, index),
            };
            known.get(index).cloned().map(Some).ok_or_else(|| {
                ProtocolError::DeserializeError(format!("A command uses the enum {index} of {}", known.len()))
            })
        };
        for command in &mut commands {
            command.aliases = next_enum()?.map(|aliases| aliases.as_ref().clone());
            for parameter in command.overloads.iter_mut().flat_map(|overload| &mut overload.parameters) {
                parameter.enum_data = next_enum()?;
            }
        }

        Ok(Self { commands })
    }
}

/// The enum that the aliases of a command or a parameter refer to
#[derive(Debug, Clone, Copy)]
enum EnumUse {
    None,
    Hard(usize),
    Soft(usize),
}

/// The numbers of the enums. Enums are the same only if their values are, too: two commands may well
/// have different enums of the same name.
///
/// Thousands of parameters can share an enum with all items, so its values are only looked at once.
#[derive(Default)]
struct EnumIndex<'a> {
    enums: Vec<&'a CommandEnumData>,
    /// By the address, as nothing moves while the packet is written
    known: HashMap<*const CommandEnumData, usize>,
    by_content: HashMap<u64, usize>,
    hasher: RandomState,
}

impl<'a> EnumIndex<'a> {
    /// Returns the number of an enum that wasn't there before
    fn insert(&mut self, data: &'a CommandEnumData) -> Option<usize> {
        if self.known.contains_key(&std::ptr::from_ref(data)) {
            return None;
        }
        let hash = data.content_hash(&self.hasher);
        let equal = self.by_content.get(&hash).copied().filter(|&index| self.enums[index] == data);
        let index = equal.unwrap_or(self.enums.len());
        self.known.insert(data, index);
        if equal.is_some() {
            return None;
        }
        self.enums.push(data);
        self.by_content.insert(hash, index);
        Some(index)
    }

    /// The number of an enum that was inserted
    fn index_of(&self, data: &CommandEnumData) -> i32 {
        self.known[&std::ptr::from_ref(data)] as i32
    }
}

/// Write enums with version-specific index sizes.
/// v898+: Always uses i32
/// v291-v897: Uses dynamic size based on enum_values count
fn write_enums(
    buf: &mut BytesMut,
    enum_values: &IndexSet<&str>,
    enums: &[&CommandEnumData],
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_unsigned_var_int(enums.len() as u32);
    for cmd_enum in enums {
        buf.write_string(&cmd_enum.name);
        buf.write_unsigned_var_int(cmd_enum.values.len() as u32);
        for value in cmd_enum.values.keys() {
            let index = enum_values.get_index_of(value.as_str()).unwrap_or(0);
            // v898+: Always use i32 for indices
            // v291-v897: Use dynamic size based on enum_values count
            if version >= 898 {
                buf.put_i32_le(index as i32);
            } else if enum_values.len() <= 256 {
                buf.put_u8(index as u8);
            } else if enum_values.len() <= 65536 {
                buf.put_u16_le(index as u16);
            } else {
                buf.put_i32_le(index as i32);
            }
        }
    }
    Ok(())
}

/// Read enums with version-specific index sizes.
fn read_enums(
    buf: &mut Bytes,
    enum_values: &[String],
    version: i32,
) -> Result<Vec<CommandEnumData>, ProtocolError> {
    let enums_count = buf.read_unsigned_var_int()? as usize;
    let mut enums = Vec::new();
    for _ in 0..enums_count {
        let name = buf.read_string()?;
        let values_count = buf.read_unsigned_var_int()? as usize;
        let mut values = Vec::new();
        for _ in 0..values_count {
            // v898+: Always read i32 (unsigned)
            // v291-v897: Use dynamic size based on enum_values count
            let index = if version >= 898 {
                buf.read_i32_le()? as u32 as usize
            } else if enum_values.len() <= 256 {
                buf.read_u8()? as usize
            } else if enum_values.len() <= 65536 {
                buf.read_u16_le()? as usize
            } else {
                buf.read_i32_le()? as usize
            };
            if index < enum_values.len() {
                values.push(enum_values[index].clone());
            }
        }
        enums.push(CommandEnumData::hard_enum(name, values));
    }
    Ok(enums)
}

/// Write chained subcommand data.
/// v898+: Uses VarInt for value indices
/// v594-v897: Uses u16 for value indices
fn write_subcommand(
    buf: &mut BytesMut,
    subcommand: &ChainedSubCommandData,
    values: &IndexSet<&str>,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&subcommand.name);
    buf.write_unsigned_var_int(subcommand.values.len() as u32);
    for value in &subcommand.values {
        let first_idx = values.get_index_of(value.first.as_str()).unwrap_or(0);
        let second_idx = values.get_index_of(value.second.as_str()).unwrap_or(0);
        // v898+: Uses VarInt
        // v594-v897: Uses u16
        if version >= 898 {
            buf.write_unsigned_var_int(first_idx as u32);
            buf.write_unsigned_var_int(second_idx as u32);
        } else {
            buf.put_u16_le(first_idx as u16);
            buf.put_u16_le(second_idx as u16);
        }
    }
    Ok(())
}

/// Read chained subcommand data.
fn read_subcommand(
    buf: &mut Bytes,
    values: &[String],
    version: i32,
) -> Result<ChainedSubCommandData, ProtocolError> {
    let name = buf.read_string()?;
    let mut subcommand = ChainedSubCommandData::new(name);
    let values_count = buf.read_unsigned_var_int()? as usize;
    for _ in 0..values_count {
        // v898+: Uses VarInt
        // v594-v897: Uses u16
        let (first_idx, second_idx) = if version >= 898 {
            (
                buf.read_unsigned_var_int()? as usize,
                buf.read_unsigned_var_int()? as usize,
            )
        } else {
            (buf.read_u16_le()? as usize, buf.read_u16_le()? as usize)
        };
        let first = values.get(first_idx).cloned().unwrap_or_default();
        let second = values.get(second_idx).cloned().unwrap_or_default();
        subcommand
            .values
            .push(ChainedSubCommandValue { first, second });
    }
    Ok(subcommand)
}

fn write_command(
    buf: &mut BytesMut,
    command: &CommandData,
    enums: &EnumIndex,
    soft_enums: &EnumIndex,
    postfixes: &IndexSet<&str>,
    subcommands: &[&ChainedSubCommandData],
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&command.name);
    buf.write_string(&command.description);

    // Write flags
    // v448+: u16
    // v291-v447: u8
    let mut flag_bits: u16 = 0;
    for flag in &command.flags {
        flag_bits |= 1 << (*flag as u16);
    }
    if version >= 448 {
        buf.put_u16_le(flag_bits);
    } else {
        buf.put_u8(flag_bits as u8);
    }

    // Write permission
    // v898+: Write as string
    // v291-v897: Write as byte ordinal
    if version >= 898 {
        buf.write_string(command.permission.to_string_name());
    } else {
        buf.put_u8(command.permission as u8);
    }

    // Write alias index
    if let Some(ref aliases) = command.aliases {
        buf.put_i32_le(enums.index_of(aliases));
    } else {
        buf.put_i32_le(-1);
    }

    // v340-v593: Write empty chained subcommands (inline format not supported)
    // v594+: Write subcommand indices referencing global subcommand list
    if version >= 594 {
        buf.write_unsigned_var_int(command.subcommands.len() as u32);
        for subcommand in &command.subcommands {
            let index = subcommands
                .iter()
                .position(|s| *s == subcommand)
                .unwrap_or(0);
            // v898+: i32, v594-v897: u16
            if version >= 898 {
                buf.put_i32_le(index as i32);
            } else {
                buf.put_u16_le(index as u16);
            }
        }
    } else if version >= 340 {
        // v340-v593: Write empty subcommands (old inline format)
        buf.write_unsigned_var_int(0);
    }

    // Write overloads
    buf.write_unsigned_var_int(command.overloads.len() as u32);
    for overload in &command.overloads {
        // v448+: Write chaining flag
        if version >= 448 {
            buf.write_bool(overload.chaining);
        }

        buf.write_unsigned_var_int(overload.parameters.len() as u32);
        for param in &overload.parameters {
            write_parameter(buf, param, enums, soft_enums, postfixes, version)?;
        }
    }

    Ok(())
}

fn write_parameter(
    buf: &mut BytesMut,
    param: &CommandParamData,
    enums: &EnumIndex,
    soft_enums: &EnumIndex,
    postfixes: &IndexSet<&str>,
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&param.name);

    // Determine symbol (type flags + index)
    let symbol: i32 = if let Some(ref postfix) = param.postfix {
        let index = postfixes.get_index_of(postfix.as_str()).unwrap_or(0) as i32;
        index | ARG_FLAG_POSTFIX
    } else if let Some(enum_data) = param.enum_data.as_deref() {
        if enum_data.is_soft {
            soft_enums.index_of(enum_data) | ARG_FLAG_SOFT_ENUM | ARG_FLAG_VALID
        } else {
            enums.index_of(enum_data) | ARG_FLAG_ENUM | ARG_FLAG_VALID
        }
    } else {
        param.param_type | ARG_FLAG_VALID
    };

    buf.put_i32_le(symbol);
    buf.write_bool(param.optional);

    // v594+: Write options
    if version >= 594 {
        buf.put_u8(param.options);
    }

    Ok(())
}

/// Reads a command without its enums. `enum_uses` gets those of the aliases and of each parameter.
fn read_command(
    buf: &mut Bytes,
    enum_uses: &mut Vec<EnumUse>,
    postfixes: &[String],
    subcommands_list: &[ChainedSubCommandData],
    version: i32,
) -> Result<CommandData, ProtocolError> {
    let name = buf.read_string()?;
    let description = buf.read_string()?;

    // Read flags
    // v448+: u16
    // v291-v447: u8
    let flag_bits: u16 = if version >= 448 {
        buf.read_u16_le()?
    } else {
        buf.read_u8()? as u16
    };
    let mut flags = HashSet::new();
    for i in 0..9u16 {
        if flag_bits & (1u16 << i) != 0 {
            let flag = match i {
                0 => CommandFlag::TestUsage,
                1 => CommandFlag::HiddenFromCommandBlock,
                2 => CommandFlag::HiddenFromPlayer,
                3 => CommandFlag::HiddenFromAutomation,
                4 => CommandFlag::LocalSync,
                5 => CommandFlag::ExecuteDisallowed,
                6 => CommandFlag::MessageType,
                7 => CommandFlag::NotCheat,
                8 => CommandFlag::Async,
                _ => continue,
            };
            flags.insert(flag);
        }
    }

    // Read permission
    // v898+: Read as string
    // v291-v897: Read as byte ordinal
    let permission = if version >= 898 {
        CommandPermissionLevel::from_string(&buf.read_string()?)
    } else {
        CommandPermissionLevel::from_id(buf.read_u8()?)
    };

    // Read alias index
    let alias_index = buf.read_i32_le()?;
    enum_uses.push(if alias_index == -1 { EnumUse::None } else { EnumUse::Hard(alias_index as u32 as usize) });

    // Read chained subcommands
    let mut subcommands: Vec<ChainedSubCommandData> = Vec::new();
    if version >= 594 {
        // v594+: Read subcommand indices referencing global subcommand list
        let subcommands_count = buf.read_unsigned_var_int()? as usize;
        for _ in 0..subcommands_count {
            // v898+: i32 (unsigned read), v594-v897: u16
            let index = if version >= 898 {
                buf.read_i32_le()? as u32 as usize
            } else {
                buf.read_u16_le()? as usize
            };
            if index < subcommands_list.len() {
                subcommands.push(subcommands_list[index].clone());
            }
        }
    } else if version >= 340 {
        // v340-v593: Read inline subcommands (old format, discard)
        let subcommands_count = buf.read_unsigned_var_int()? as usize;
        for _ in 0..subcommands_count {
            let _name = buf.read_string()?;
            let values_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..values_count {
                let _value_index = buf.read_u16_le()?;
            }
        }
    }

    // Read overloads
    let overloads_count = buf.read_unsigned_var_int()? as usize;
    let mut overloads = Vec::new();
    for _ in 0..overloads_count {
        // v448+: Read chaining flag
        let chaining = if version >= 448 {
            buf.read_bool()?
        } else {
            false
        };

        let params_count = buf.read_unsigned_var_int()? as usize;
        let mut parameters = Vec::new();
        for _ in 0..params_count {
            parameters.push(read_parameter(buf, enum_uses, postfixes, version)?);
        }
        overloads.push(CommandOverloadData {
            chaining,
            parameters,
        });
    }

    Ok(CommandData {
        name,
        description,
        flags,
        permission,
        aliases: None,
        subcommands,
        overloads,
    })
}

fn read_parameter(
    buf: &mut Bytes,
    enum_uses: &mut Vec<EnumUse>,
    postfixes: &[String],
    version: i32,
) -> Result<CommandParamData, ProtocolError> {
    let name = buf.read_string()?;
    let symbol = buf.read_i32_le()?;
    let optional = buf.read_bool()?;

    // v594+: Read options
    let options = if version >= 594 { buf.read_u8()? } else { 0 };

    // Decode symbol
    let mut enum_use = EnumUse::None;
    let mut param_type = 0;
    let mut postfix = None;
    if symbol & ARG_FLAG_POSTFIX != 0 {
        let index = (symbol & !ARG_FLAG_POSTFIX) as usize;
        postfix = Some(postfixes.get(index).cloned().ok_or_else(|| {
            ProtocolError::DeserializeError(format!("The parameter {name} uses the postfix {index} of {}", postfixes.len()))
        })?);
    } else if symbol & ARG_FLAG_VALID == 0 {
        return Err(ProtocolError::DeserializeError(format!("No type for the parameter {name}")));
    } else if symbol & ARG_FLAG_SOFT_ENUM != 0 {
        enum_use = EnumUse::Soft((symbol & !(ARG_FLAG_SOFT_ENUM | ARG_FLAG_VALID)) as usize);
    } else if symbol & ARG_FLAG_ENUM != 0 {
        enum_use = EnumUse::Hard((symbol & !(ARG_FLAG_ENUM | ARG_FLAG_VALID)) as usize);
    } else {
        param_type = symbol & !ARG_FLAG_VALID;
    }
    enum_uses.push(enum_use);

    Ok(CommandParamData {
        name,
        optional,
        enum_data: None,
        param_type,
        postfix,
        options,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let packet = AvailableCommandsPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableCommandsPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.commands.is_empty());
    }

    #[test]
    fn test_roundtrip_simple_command() {
        let packet = AvailableCommandsPacket::with_commands(vec![CommandData {
            name: "test".to_string(),
            description: "A test command".to_string(),
            flags: HashSet::new(),
            permission: CommandPermissionLevel::Any,
            aliases: None,
            subcommands: vec![],
            overloads: vec![CommandOverloadData {
                chaining: false,
                parameters: vec![],
            }],
        }]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableCommandsPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.commands.len(), 1);
        assert_eq!(decoded.commands[0].name, "test");
        assert_eq!(decoded.commands[0].description, "A test command");
    }

    #[test]
    fn test_roundtrip_v448_with_chaining() {
        let packet = AvailableCommandsPacket::with_commands(vec![CommandData {
            name: "execute".to_string(),
            description: "Execute a command".to_string(),
            flags: HashSet::new(),
            permission: CommandPermissionLevel::Any,
            aliases: None,
            subcommands: vec![],
            overloads: vec![CommandOverloadData {
                chaining: true,
                parameters: vec![CommandParamData {
                    name: "command".to_string(),
                    optional: false,
                    enum_data: None,
                    param_type: 1,
                    postfix: None,
                    options: 0,
                }],
            }],
        }]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 448).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableCommandsPacket::deserialize(&mut read_buf, 448).unwrap();

        assert_eq!(decoded.commands.len(), 1);
        assert!(decoded.commands[0].overloads[0].chaining);
    }

    #[test]
    fn test_roundtrip_v594_with_options() {
        let packet = AvailableCommandsPacket::with_commands(vec![CommandData {
            name: "help".to_string(),
            description: "Get help".to_string(),
            flags: HashSet::new(),
            permission: CommandPermissionLevel::Any,
            aliases: None,
            subcommands: vec![],
            overloads: vec![CommandOverloadData {
                chaining: false,
                parameters: vec![CommandParamData {
                    name: "page".to_string(),
                    optional: true,
                    enum_data: None,
                    param_type: 1, // INT
                    postfix: None,
                    options: 0x01,
                }],
            }],
        }]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 594).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableCommandsPacket::deserialize(&mut read_buf, 594).unwrap();

        assert_eq!(decoded.commands.len(), 1);
        assert_eq!(decoded.commands[0].overloads[0].parameters[0].options, 0x01);
    }

    #[test]
    fn test_roundtrip_v898_with_permission_string() {
        let packet = AvailableCommandsPacket::with_commands(vec![CommandData {
            name: "gamemode".to_string(),
            description: "Change game mode".to_string(),
            flags: HashSet::new(),
            permission: CommandPermissionLevel::Admin,
            aliases: None,
            subcommands: vec![],
            overloads: vec![CommandOverloadData {
                chaining: false,
                parameters: vec![CommandParamData {
                    name: "mode".to_string(),
                    optional: false,
                    enum_data: None,
                    param_type: 1,
                    postfix: None,
                    options: 0,
                }],
            }],
        }]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 898).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableCommandsPacket::deserialize(&mut read_buf, 898).unwrap();

        assert_eq!(decoded.commands.len(), 1);
        assert_eq!(decoded.commands[0].name, "gamemode");
        assert_eq!(decoded.commands[0].permission, CommandPermissionLevel::Admin);
    }

    #[test]
    fn soft_enums_and_constraints_are_read_again() {
        let mut aliases = CommandEnumData::hard_enum("GiveAliases", vec!["give".to_owned(), "g".to_owned()]);
        aliases.values["give"].insert(CommandEnumConstraint::AllowAliases);
        let mut modes = CommandEnumData::hard_enum("Mode", vec!["creative".to_owned(), "g".to_owned()]);
        modes.values["creative"].extend([CommandEnumConstraint::Cheats, CommandEnumConstraint::Host]);
        let players = CommandEnumData::soft_enum("Players", vec!["Steve".to_owned(), "Alex".to_owned()]);
        let teams = CommandEnumData::soft_enum("Teams", vec!["red".to_owned()]);
        let parameter = |name: &str, enum_data: &CommandEnumData| CommandParamData {
            name: name.to_owned(),
            enum_data: Some(Arc::new(enum_data.clone())),
            ..Default::default()
        };
        let packet = AvailableCommandsPacket::with_commands(vec![CommandData {
            name: "give".to_owned(),
            aliases: Some(aliases.clone()),
            overloads: vec![CommandOverloadData {
                chaining: false,
                parameters: vec![parameter("mode", &modes), parameter("player", &players), parameter("team", &teams)],
            }],
            ..Default::default()
        }]);

        for version in [388, 594, 898, 2169] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let bytes = buf.freeze();
            let decoded = AvailableCommandsPacket::deserialize(&mut bytes.clone(), version).unwrap();
            // Only the constraints of parameters are sent
            assert!(decoded.commands[0].aliases.as_ref().unwrap().values["give"].is_empty(), "{version}");
            assert_eq!(decoded.commands[0].overloads, packet.commands[0].overloads, "{version}");
            let mut again = BytesMut::new();
            decoded.serialize(&mut again, version).unwrap();
            assert_eq!(again, bytes, "{version}");
        }
    }

    /// A small packet of a server can ask for this, and the thread must not be busy with it for seconds
    #[test]
    fn many_parameters_with_enums_are_written_fast() {
        let items = |name: &str| (0..1500).map(|item| format!("{name}{item}")).collect::<Vec<_>>();
        let packet = |enums: Vec<Arc<CommandEnumData>>| {
            let parameter = |enum_data| CommandParamData { enum_data: Some(enum_data), ..Default::default() };
            let parameters = enums.into_iter().map(parameter).collect();
            AvailableCommandsPacket::with_commands(vec![CommandData {
                overloads: vec![CommandOverloadData { chaining: false, parameters }],
                ..Default::default()
            }])
        };
        let shared = Arc::new(CommandEnumData::hard_enum("item", items("a")));
        let equal = Arc::new(CommandEnumData::hard_enum("item", items("a")));
        let other = Arc::new(CommandEnumData::hard_enum("item", items("b")));
        let single = |name| Arc::new(CommandEnumData::hard_enum("same", vec![format!("{name}")]));
        for (enums, different) in [
            ([vec![shared; 20_000], vec![equal, other]].concat(), 2),
            ((0..20_000).map(single).collect(), 20_000),
        ] {
            let packet = packet(enums);
            let mut buf = BytesMut::new();
            let start = std::time::Instant::now();
            packet.serialize(&mut buf, 975).unwrap();
            assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());

            let read = AvailableCommandsPacket::deserialize(&mut buf.freeze(), 975).unwrap();
            let parameters = |packet: &AvailableCommandsPacket| packet.commands[0].overloads[0].parameters.clone();
            assert_eq!(parameters(&read).len(), parameters(&packet).len());
            let last = |packet| parameters(packet).pop().unwrap().enum_data;
            assert_eq!(last(&read), last(&packet));
            let mut index = EnumIndex::default();
            packet.commands[0].overloads[0].parameters.iter().for_each(|parameter| {
                index.insert(parameter.enum_data.as_ref().unwrap());
            });
            assert_eq!(index.enums.len(), different);
        }
    }

    #[test]
    fn test_command_permission_levels() {
        assert_eq!(CommandPermissionLevel::from_id(0), CommandPermissionLevel::Any);
        assert_eq!(CommandPermissionLevel::from_id(1), CommandPermissionLevel::GameDirectors);
        assert_eq!(CommandPermissionLevel::from_id(2), CommandPermissionLevel::Admin);
        assert_eq!(CommandPermissionLevel::from_id(3), CommandPermissionLevel::Host);
        assert_eq!(CommandPermissionLevel::from_id(4), CommandPermissionLevel::Owner);
        assert_eq!(CommandPermissionLevel::from_id(5), CommandPermissionLevel::Internal);
    }

    #[test]
    fn test_command_permission_string_conversion() {
        assert_eq!(
            CommandPermissionLevel::from_string("any"),
            CommandPermissionLevel::Any
        );
        assert_eq!(
            CommandPermissionLevel::from_string("gamedirectors"),
            CommandPermissionLevel::GameDirectors
        );
        assert_eq!(
            CommandPermissionLevel::from_string("admin"),
            CommandPermissionLevel::Admin
        );
        assert_eq!(
            CommandPermissionLevel::from_string("host"),
            CommandPermissionLevel::Host
        );
        assert_eq!(
            CommandPermissionLevel::from_string("owner"),
            CommandPermissionLevel::Owner
        );
        assert_eq!(
            CommandPermissionLevel::from_string("internal"),
            CommandPermissionLevel::Internal
        );
        // Test unknown defaults to Any
        assert_eq!(
            CommandPermissionLevel::from_string("unknown"),
            CommandPermissionLevel::Any
        );

        // Test to_string_name roundtrip
        assert_eq!(CommandPermissionLevel::Any.to_string_name(), "any");
        assert_eq!(
            CommandPermissionLevel::GameDirectors.to_string_name(),
            "gamedirectors"
        );
        assert_eq!(CommandPermissionLevel::Admin.to_string_name(), "admin");
        assert_eq!(CommandPermissionLevel::Host.to_string_name(), "host");
        assert_eq!(CommandPermissionLevel::Owner.to_string_name(), "owner");
        assert_eq!(
            CommandPermissionLevel::Internal.to_string_name(),
            "internal"
        );
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AvailableCommandsPacket::PACKET_ID, 76);
        assert_eq!(AvailableCommandsPacket::packet_id(), 76);
    }
}
