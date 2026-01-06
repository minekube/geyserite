//! Available commands packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AvailableCommandsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AvailableCommandsPacket.java
//!
//! Serializers:
//! - v291: Base implementation
//! - v340: Added chained subcommands
//! - v388: Added command enum constraints
//! - v448: Added chaining flag to overloads
//! - v594: Added param options
//! - v898: Added hidden parameter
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
//! - Postfixes (for parameter validation)
//! - Enums (named sets of enum values)
//! - Commands (with overloads and parameters)
//! - Soft enums (dynamic enums that can be updated)
//! - Enum constraints (v388+)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::collections::HashSet;

use crate::packet::update_soft_enum::CommandEnumData;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

// Flag constants for parameter types
const ARG_FLAG_VALID: i32 = 0x100000;
const ARG_FLAG_ENUM: i32 = 0x200000;
const ARG_FLAG_POSTFIX: i32 = 0x1000000;
const ARG_FLAG_SOFT_ENUM: i32 = 0x4000000;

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

/// Command parameter data
#[derive(Debug, Clone, Default)]
pub struct CommandParamData {
    /// Parameter name
    pub name: String,
    /// Whether this parameter is optional
    pub optional: bool,
    /// Enum data if this parameter uses an enum
    pub enum_data: Option<CommandEnumData>,
    /// Parameter type ID
    pub param_type: i32,
    /// Postfix string for validation
    pub postfix: Option<String>,
    /// Parameter options (v594+)
    pub options: u8,
}

/// Command overload (a specific syntax for a command)
#[derive(Debug, Clone, Default)]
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

impl BedrockPacket for AvailableCommandsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::AvailableCommands
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for AvailableCommandsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Build indexed collections
        let mut enum_values: Vec<String> = Vec::new();
        let mut postfixes: Vec<String> = Vec::new();
        let mut enums: Vec<&CommandEnumData> = Vec::new();
        let mut soft_enums: Vec<&CommandEnumData> = Vec::new();

        // Collect all enum values, postfixes, and enums from commands
        for command in &self.commands {
            if let Some(ref aliases) = command.aliases {
                for value in aliases.values.keys() {
                    if !enum_values.contains(value) {
                        enum_values.push(value.clone());
                    }
                }
                if !enums.iter().any(|e| e.name == aliases.name) {
                    enums.push(aliases);
                }
            }

            for overload in &command.overloads {
                for param in &overload.parameters {
                    if let Some(ref enum_data) = param.enum_data {
                        if enum_data.is_soft {
                            if !soft_enums.iter().any(|e| e.name == enum_data.name) {
                                soft_enums.push(enum_data);
                            }
                        } else {
                            for value in enum_data.values.keys() {
                                if !enum_values.contains(value) {
                                    enum_values.push(value.clone());
                                }
                            }
                            if !enums.iter().any(|e| e.name == enum_data.name) {
                                enums.push(enum_data);
                            }
                        }
                    }

                    if let Some(ref postfix) = param.postfix {
                        if !postfixes.contains(postfix) {
                            postfixes.push(postfix.clone());
                        }
                    }
                }
            }
        }

        // Write enum values
        buf.write_unsigned_var_int(enum_values.len() as u32);
        for value in &enum_values {
            buf.write_string(value);
        }

        // Write postfixes
        buf.write_unsigned_var_int(postfixes.len() as u32);
        for postfix in &postfixes {
            buf.write_string(postfix);
        }

        // Write enums with value indices
        buf.write_unsigned_var_int(enums.len() as u32);
        for cmd_enum in &enums {
            buf.write_string(&cmd_enum.name);
            buf.write_unsigned_var_int(cmd_enum.values.len() as u32);
            for value in cmd_enum.values.keys() {
                let index = enum_values.iter().position(|v| v == value).unwrap_or(0);
                // Write index based on enum_values size
                if enum_values.len() <= 256 {
                    buf.put_u8(index as u8);
                } else if enum_values.len() <= 65536 {
                    buf.put_u16_le(index as u16);
                } else {
                    buf.put_i32_le(index as i32);
                }
            }
        }

        // Write commands
        buf.write_unsigned_var_int(self.commands.len() as u32);
        for command in &self.commands {
            write_command(buf, command, &enums, &soft_enums, &postfixes, version)?;
        }

        // Write soft enums
        buf.write_unsigned_var_int(soft_enums.len() as u32);
        for soft_enum in &soft_enums {
            buf.write_string(&soft_enum.name);
            buf.write_unsigned_var_int(soft_enum.values.len() as u32);
            for value in soft_enum.values.keys() {
                buf.write_string(value);
            }
        }

        // v388+: Write enum constraints (empty for now)
        if version >= 388 {
            buf.write_unsigned_var_int(0);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Read enum values
        let enum_values_count = buf.read_unsigned_var_int()? as usize;
        let mut enum_values = Vec::with_capacity(enum_values_count);
        for _ in 0..enum_values_count {
            enum_values.push(buf.read_string()?);
        }

        // Read postfixes
        let postfixes_count = buf.read_unsigned_var_int()? as usize;
        let mut postfixes = Vec::with_capacity(postfixes_count);
        for _ in 0..postfixes_count {
            postfixes.push(buf.read_string()?);
        }

        // Read enums
        let enums_count = buf.read_unsigned_var_int()? as usize;
        let mut enums = Vec::with_capacity(enums_count);
        for _ in 0..enums_count {
            let name = buf.read_string()?;
            let values_count = buf.read_unsigned_var_int()? as usize;
            let mut values = Vec::with_capacity(values_count);
            for _ in 0..values_count {
                let index = if enum_values.len() <= 256 {
                    buf.get_u8() as usize
                } else if enum_values.len() <= 65536 {
                    buf.get_u16_le() as usize
                } else {
                    buf.get_i32_le() as usize
                };
                if index < enum_values.len() {
                    values.push(enum_values[index].clone());
                }
            }
            enums.push(CommandEnumData::hard_enum(name, values));
        }

        // Read commands
        let commands_count = buf.read_unsigned_var_int()? as usize;
        let mut commands = Vec::with_capacity(commands_count);
        for _ in 0..commands_count {
            commands.push(read_command(buf, &enums, &postfixes, version)?);
        }

        // Read soft enums
        let soft_enums_count = buf.read_unsigned_var_int()? as usize;
        let mut _soft_enums = Vec::with_capacity(soft_enums_count);
        for _ in 0..soft_enums_count {
            let name = buf.read_string()?;
            let values_count = buf.read_unsigned_var_int()? as usize;
            let mut values = Vec::with_capacity(values_count);
            for _ in 0..values_count {
                values.push(buf.read_string()?);
            }
            _soft_enums.push(CommandEnumData::soft_enum(name, values));
        }

        // v388+: Read enum constraints
        if version >= 388 {
            let constraints_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..constraints_count {
                // Skip constraint data: enum_value_index, enum_index, constraints_count, constraints
                let _enum_value_index = buf.get_i32_le();
                let _enum_index = buf.get_i32_le();
                let constraint_indices_count = buf.read_unsigned_var_int()? as usize;
                for _ in 0..constraint_indices_count {
                    let _constraint_index = buf.get_u8();
                }
            }
        }

        Ok(Self { commands })
    }
}

fn write_command(
    buf: &mut BytesMut,
    command: &CommandData,
    enums: &[&CommandEnumData],
    soft_enums: &[&CommandEnumData],
    postfixes: &[String],
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&command.name);
    buf.write_string(&command.description);

    // Write flags as byte
    let mut flag_bits: u8 = 0;
    for flag in &command.flags {
        flag_bits |= 1 << (*flag as u8);
    }
    buf.put_u8(flag_bits);

    // Write permission
    buf.put_u8(command.permission as u8);

    // Write alias index
    if let Some(ref aliases) = command.aliases {
        let index = enums.iter().position(|e| e.name == aliases.name).unwrap_or(0) as i32;
        buf.put_i32_le(index);
    } else {
        buf.put_i32_le(-1);
    }

    // v340+: Write chained subcommands (empty for now)
    if version >= 340 {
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
    enums: &[&CommandEnumData],
    soft_enums: &[&CommandEnumData],
    postfixes: &[String],
    version: i32,
) -> Result<(), ProtocolError> {
    buf.write_string(&param.name);

    // Determine symbol (type flags + index)
    let symbol: i32 = if let Some(ref postfix) = param.postfix {
        let index = postfixes.iter().position(|p| p == postfix).unwrap_or(0) as i32;
        index | ARG_FLAG_POSTFIX
    } else if let Some(ref enum_data) = param.enum_data {
        if enum_data.is_soft {
            let index = soft_enums
                .iter()
                .position(|e| e.name == enum_data.name)
                .unwrap_or(0) as i32;
            index | ARG_FLAG_SOFT_ENUM | ARG_FLAG_VALID
        } else {
            let index = enums
                .iter()
                .position(|e| e.name == enum_data.name)
                .unwrap_or(0) as i32;
            index | ARG_FLAG_ENUM | ARG_FLAG_VALID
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

fn read_command(
    buf: &mut Bytes,
    enums: &[CommandEnumData],
    postfixes: &[String],
    version: i32,
) -> Result<CommandData, ProtocolError> {
    let name = buf.read_string()?;
    let description = buf.read_string()?;

    // Read flags (only lower 8 bits fit in the byte)
    let flag_bits = buf.get_u8();
    let mut flags = HashSet::new();
    for i in 0..8u8 {
        if flag_bits & (1u8 << i) != 0 {
            let flag = match i {
                0 => CommandFlag::TestUsage,
                1 => CommandFlag::HiddenFromCommandBlock,
                2 => CommandFlag::HiddenFromPlayer,
                3 => CommandFlag::HiddenFromAutomation,
                4 => CommandFlag::LocalSync,
                5 => CommandFlag::ExecuteDisallowed,
                6 => CommandFlag::MessageType,
                7 => CommandFlag::NotCheat,
                _ => continue,
            };
            flags.insert(flag);
        }
    }
    // Note: Async flag (bit 8) would require reading a u16, not implemented yet

    // Read permission
    let permission = CommandPermissionLevel::from_id(buf.get_u8());

    // Read alias index
    let alias_index = buf.get_i32_le();
    let aliases = if alias_index >= 0 && (alias_index as usize) < enums.len() {
        Some(enums[alias_index as usize].clone())
    } else {
        None
    };

    // v340+: Read chained subcommands
    if version >= 340 {
        let subcommands_count = buf.read_unsigned_var_int()? as usize;
        for _ in 0..subcommands_count {
            let _name = buf.read_string()?;
            let values_count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..values_count {
                let _value_index = buf.get_u16_le();
            }
        }
    }

    // Read overloads
    let overloads_count = buf.read_unsigned_var_int()? as usize;
    let mut overloads = Vec::with_capacity(overloads_count);
    for _ in 0..overloads_count {
        // v448+: Read chaining flag
        let chaining = if version >= 448 {
            buf.read_bool()?
        } else {
            false
        };

        let params_count = buf.read_unsigned_var_int()? as usize;
        let mut parameters = Vec::with_capacity(params_count);
        for _ in 0..params_count {
            parameters.push(read_parameter(buf, enums, postfixes, version)?);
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
        aliases,
        overloads,
    })
}

fn read_parameter(
    buf: &mut Bytes,
    enums: &[CommandEnumData],
    postfixes: &[String],
    version: i32,
) -> Result<CommandParamData, ProtocolError> {
    let name = buf.read_string()?;
    let symbol = buf.get_i32_le();
    let optional = buf.read_bool()?;

    // v594+: Read options
    let options = if version >= 594 { buf.get_u8() } else { 0 };

    // Decode symbol
    let (param_type, enum_data, postfix) = if (symbol & ARG_FLAG_POSTFIX) != 0 {
        let index = (symbol & !ARG_FLAG_POSTFIX) as usize;
        let postfix = if index < postfixes.len() {
            Some(postfixes[index].clone())
        } else {
            None
        };
        (0, None, postfix)
    } else if (symbol & ARG_FLAG_VALID) != 0 {
        if (symbol & ARG_FLAG_SOFT_ENUM) != 0 {
            let _index = (symbol & !(ARG_FLAG_SOFT_ENUM | ARG_FLAG_VALID)) as usize;
            // Soft enums are resolved later
            (0, None, None)
        } else if (symbol & ARG_FLAG_ENUM) != 0 {
            let index = (symbol & !(ARG_FLAG_ENUM | ARG_FLAG_VALID)) as usize;
            let enum_data = if index < enums.len() {
                Some(enums[index].clone())
            } else {
                None
            };
            (0, enum_data, None)
        } else {
            let param_type = symbol & !ARG_FLAG_VALID;
            (param_type, None, None)
        }
    } else {
        (0, None, None)
    };

    Ok(CommandParamData {
        name,
        optional,
        enum_data,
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
    fn test_command_permission_levels() {
        assert_eq!(CommandPermissionLevel::from_id(0), CommandPermissionLevel::Any);
        assert_eq!(CommandPermissionLevel::from_id(1), CommandPermissionLevel::GameDirectors);
        assert_eq!(CommandPermissionLevel::from_id(2), CommandPermissionLevel::Admin);
        assert_eq!(CommandPermissionLevel::from_id(3), CommandPermissionLevel::Host);
        assert_eq!(CommandPermissionLevel::from_id(4), CommandPermissionLevel::Owner);
        assert_eq!(CommandPermissionLevel::from_id(5), CommandPermissionLevel::Internal);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AvailableCommandsPacket::PACKET_ID, 76);
        assert_eq!(AvailableCommandsPacket::packet_id(), 76);
    }

    #[test]
    fn test_packet_type() {
        let packet = AvailableCommandsPacket::new();
        assert_eq!(packet.packet_type(), BedrockPacketType::AvailableCommands);
    }
}
