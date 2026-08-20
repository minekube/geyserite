//! Data store types for Bedrock protocol
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/datastore/
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/datastore

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// The value type for data store entries
///
/// Ported from the runtime type checking in serializers
#[derive(Debug, Clone, PartialEq)]
pub enum DataStoreValue {
    /// Double/f64 value (type = 0)
    Double(f64),
    /// Boolean value (type = 1)
    Boolean(bool),
    /// String value (type = 2)
    String(String),
}

impl Default for DataStoreValue {
    fn default() -> Self {
        DataStoreValue::Boolean(false)
    }
}

impl DataStoreValue {
    /// Get the type ID for serialization
    pub fn type_id(&self) -> u32 {
        match self {
            DataStoreValue::Double(_) => 0,
            DataStoreValue::Boolean(_) => 1,
            DataStoreValue::String(_) => 2,
        }
    }

    /// Write the value to a buffer
    pub fn write_to(&self, buf: &mut BytesMut) {
        buf.write_unsigned_var_int(self.type_id());
        match self {
            DataStoreValue::Double(v) => buf.put_f64_le(*v),
            DataStoreValue::Boolean(v) => buf.put_u8(if *v { 1 } else { 0 }),
            DataStoreValue::String(v) => buf.write_string(v),
        }
    }

    /// Read a value from a buffer
    pub fn read_from(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let type_id = buf.read_unsigned_var_int()?;
        match type_id {
            0 => {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(DataStoreValue::Double(buf.get_f64_le()))
            }
            1 => {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(DataStoreValue::Boolean(buf.get_u8() != 0))
            }
            2 => {
                let s = buf.read_string()?;
                Ok(DataStoreValue::String(s))
            }
            _ => Err(ProtocolError::DeserializeError(format!(
                "Invalid data store data type: {}",
                type_id
            ))),
        }
    }
}

/// The recursive "dynamic value" type used for `DataStoreChange.newValue`.
///
/// Ported from `writeDataStoreChange`/`readDataStoreChange` in
/// `org/cloudburstmc/protocol/bedrock/codec/v898/serializer/ClientboundDataStoreSerializer_v898.java`.
/// This is a `cereal::DynamicValue` variant; the wire type tag is a 4-byte little-endian
/// `int` (NOT a VarInt, unlike `DataStoreValue`'s type tag), and the alternative index is:
/// 0 null, 1 bool, 2 int64, 3 double, 4 string, 5 list, 6 map.
#[derive(Debug, Clone, PartialEq)]
pub enum DataStoreDynamicValue {
    Null,
    Bool(bool),
    Int64(i64),
    Double(f64),
    String(String),
    List(Vec<DataStoreDynamicValue>),
    /// Ordered key/value pairs - Java uses a `LinkedHashMap` here, so insertion order is
    /// significant and must round-trip; a `Vec` of pairs preserves that without pulling in
    /// an ordered-map dependency.
    Map(Vec<(String, DataStoreDynamicValue)>),
}

impl Default for DataStoreDynamicValue {
    fn default() -> Self {
        DataStoreDynamicValue::Null
    }
}

impl DataStoreDynamicValue {
    /// Get the type tag for serialization
    pub fn type_id(&self) -> i32 {
        match self {
            DataStoreDynamicValue::Null => 0,
            DataStoreDynamicValue::Bool(_) => 1,
            DataStoreDynamicValue::Int64(_) => 2,
            DataStoreDynamicValue::Double(_) => 3,
            DataStoreDynamicValue::String(_) => 4,
            DataStoreDynamicValue::List(_) => 5,
            DataStoreDynamicValue::Map(_) => 6,
        }
    }

    /// Write the value to a buffer
    pub fn write_to(&self, buf: &mut BytesMut) {
        buf.put_i32_le(self.type_id());
        match self {
            DataStoreDynamicValue::Null => {}
            DataStoreDynamicValue::Bool(v) => buf.put_u8(if *v { 1 } else { 0 }),
            DataStoreDynamicValue::Int64(v) => buf.put_i64_le(*v),
            DataStoreDynamicValue::Double(v) => buf.put_f64_le(*v),
            DataStoreDynamicValue::String(v) => buf.write_string(v),
            DataStoreDynamicValue::List(items) => {
                buf.write_unsigned_var_int(items.len() as u32);
                for item in items {
                    item.write_to(buf);
                }
            }
            DataStoreDynamicValue::Map(entries) => {
                buf.write_unsigned_var_int(entries.len() as u32);
                for (key, value) in entries {
                    buf.write_string(key);
                    value.write_to(buf);
                }
            }
        }
    }

    /// Read a value from a buffer
    pub fn read_from(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let type_id = buf.get_i32_le();
        match type_id {
            0 => Ok(DataStoreDynamicValue::Null),
            1 => {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(DataStoreDynamicValue::Bool(buf.get_u8() != 0))
            }
            2 => {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(DataStoreDynamicValue::Int64(buf.get_i64_le()))
            }
            3 => {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(DataStoreDynamicValue::Double(buf.get_f64_le()))
            }
            4 => Ok(DataStoreDynamicValue::String(buf.read_string()?)),
            5 => {
                let len = buf.read_unsigned_var_int()? as usize;
                // Each list entry carries at least a 4-byte type tag, so cap the
                // pre-sizing by what the buffer can actually hold instead of trusting
                // the length prefix with an allocation (matches the defensive cap
                // used by the Java deserializer's ArrayList sizing).
                let mut items = Vec::with_capacity(len.min(buf.remaining() / 4));
                for _ in 0..len {
                    items.push(DataStoreDynamicValue::read_from(buf)?);
                }
                Ok(DataStoreDynamicValue::List(items))
            }
            6 => {
                let len = buf.read_unsigned_var_int()? as usize;
                let mut entries = Vec::with_capacity(len.min(buf.remaining() / 4));
                for _ in 0..len {
                    let key = buf.read_string()?;
                    let value = DataStoreDynamicValue::read_from(buf)?;
                    entries.push((key, value));
                }
                Ok(DataStoreDynamicValue::Map(entries))
            }
            _ => Err(ProtocolError::DeserializeError(format!(
                "Invalid data store change data type: {}",
                type_id
            ))),
        }
    }
}

/// Trait for data store actions
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/datastore/DataStoreAction.java
pub trait DataStoreAction {
    /// Get the action type ID
    fn action_type(&self) -> u32;
}

/// Data store update action (type = 0)
///
/// Sets or updates a property in the data store.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/datastore/DataStoreUpdate.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataStoreUpdate {
    /// Name of the data store
    pub data_store_name: String,
    /// Property name
    pub property: String,
    /// Path within the property
    pub path: String,
    /// The data value
    pub data: DataStoreValue,
    /// Update counter
    pub update_count: i32,
    /// Path update counter. Added in v924 -
    /// see `ClientboundDataStoreSerializer_v924`/`ServerboundDataStoreSerializer_v924`,
    /// which write this immediately after `update_count`.
    pub path_update_count: i32,
}

impl DataStoreAction for DataStoreUpdate {
    /// Matches Java: `DataStoreUpdate.getType()` always returns 0 - this is a fixed
    /// per-class discriminant, not a computed/defaulted value.
    fn action_type(&self) -> u32 {
        0
    }
}

/// Data store change action (type = 1)
///
/// Notifies of a change to a property value.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/datastore/DataStoreChange.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataStoreChange {
    /// Name of the data store
    pub data_store_name: String,
    /// Property name
    pub property: String,
    /// The new value. Unlike `DataStoreUpdate.data`, this is a `cereal::DynamicValue`
    /// (see `writeDataStoreChange`/`readDataStoreChange` in
    /// `ClientboundDataStoreSerializer_v898`) - a richer, recursive value type, not the
    /// simple 3-variant `DataStoreValue`.
    pub new_value: DataStoreDynamicValue,
    /// Update counter
    pub update_count: i32,
}

impl DataStoreAction for DataStoreChange {
    /// Matches Java: `DataStoreChange.getType()` always returns 1 - a fixed
    /// per-class discriminant, not a computed/defaulted value.
    fn action_type(&self) -> u32 {
        1
    }
}

/// Data store removal action (type = 2)
///
/// Removes a data store entirely.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/datastore/DataStoreRemoval.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataStoreRemoval {
    /// Name of the data store to remove
    pub data_store_name: String,
}

impl DataStoreAction for DataStoreRemoval {
    fn action_type(&self) -> u32 {
        2
    }
}

/// Enum containing all possible data store actions
///
/// Used in ClientboundDataStorePacket for polymorphic serialization.
#[derive(Debug, Clone, PartialEq)]
pub enum DataStoreActionType {
    Update(DataStoreUpdate),
    Change(DataStoreChange),
    Removal(DataStoreRemoval),
}

impl Default for DataStoreActionType {
    fn default() -> Self {
        DataStoreActionType::Update(DataStoreUpdate::default())
    }
}

impl DataStoreActionType {
    /// Get the action type ID
    pub fn action_type(&self) -> u32 {
        match self {
            DataStoreActionType::Update(_) => 0,
            DataStoreActionType::Change(_) => 1,
            DataStoreActionType::Removal(_) => 2,
        }
    }

    /// Write to a buffer
    pub fn write_to(&self, buf: &mut BytesMut) {
        buf.write_unsigned_var_int(self.action_type());

        match self {
            DataStoreActionType::Update(update) => {
                buf.write_string(&update.data_store_name);
                buf.write_string(&update.property);
                buf.write_string(&update.path);
                update.data.write_to(buf);
                buf.put_i32_le(update.update_count);
                buf.put_i32_le(update.path_update_count);
            }
            DataStoreActionType::Change(change) => {
                buf.write_string(&change.data_store_name);
                buf.write_string(&change.property);
                buf.put_i32_le(change.update_count);
                change.new_value.write_to(buf);
            }
            DataStoreActionType::Removal(removal) => {
                buf.write_string(&removal.data_store_name);
            }
        }
    }

    /// Read from a buffer
    pub fn read_from(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let action_type = buf.read_unsigned_var_int()?;

        match action_type {
            0 => {
                let data_store_name = buf.read_string()?;
                let property = buf.read_string()?;
                let path = buf.read_string()?;
                let data = DataStoreValue::read_from(buf)?;

                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let update_count = buf.get_i32_le();
                let path_update_count = buf.get_i32_le();

                Ok(DataStoreActionType::Update(DataStoreUpdate {
                    data_store_name,
                    property,
                    path,
                    data,
                    update_count,
                    path_update_count,
                }))
            }
            1 => {
                let data_store_name = buf.read_string()?;
                let property = buf.read_string()?;

                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let update_count = buf.get_i32_le();

                let new_value = DataStoreDynamicValue::read_from(buf)?;

                Ok(DataStoreActionType::Change(DataStoreChange {
                    data_store_name,
                    property,
                    new_value,
                    update_count,
                }))
            }
            2 => {
                let data_store_name = buf.read_string()?;
                Ok(DataStoreActionType::Removal(DataStoreRemoval {
                    data_store_name,
                }))
            }
            _ => Err(ProtocolError::DeserializeError(format!(
                "Unknown data store action type: {}",
                action_type
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_data_store_value_double_roundtrip() {
        let value = DataStoreValue::Double(3.14159);

        let mut buf = BytesMut::new();
        value.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreValue::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, value);
    }

    #[test]
    fn test_data_store_value_boolean_roundtrip() {
        let value = DataStoreValue::Boolean(true);

        let mut buf = BytesMut::new();
        value.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreValue::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, value);
    }

    #[test]
    fn test_data_store_value_string_roundtrip() {
        let value = DataStoreValue::String("test_value".to_string());

        let mut buf = BytesMut::new();
        value.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreValue::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, value);
    }

    #[test]
    fn test_data_store_update_roundtrip() {
        let action = DataStoreActionType::Update(DataStoreUpdate {
            data_store_name: "player_data".to_string(),
            property: "score".to_string(),
            path: "/game/stats".to_string(),
            data: DataStoreValue::Double(100.0),
            update_count: 5,
            path_update_count: 3,
        });

        let mut buf = BytesMut::new();
        action.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreActionType::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, action);
    }

    #[test]
    fn test_data_store_dynamic_value_list_map_roundtrip() {
        let value = DataStoreDynamicValue::Map(vec![
            (
                "scores".to_string(),
                DataStoreDynamicValue::List(vec![
                    DataStoreDynamicValue::Int64(1),
                    DataStoreDynamicValue::Int64(2),
                    DataStoreDynamicValue::Null,
                ]),
            ),
            ("enabled".to_string(), DataStoreDynamicValue::Bool(true)),
        ]);

        let mut buf = BytesMut::new();
        value.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreDynamicValue::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, value);
    }

    #[test]
    fn test_data_store_change_roundtrip() {
        let action = DataStoreActionType::Change(DataStoreChange {
            data_store_name: "settings".to_string(),
            property: "sound_enabled".to_string(),
            new_value: DataStoreDynamicValue::Bool(false),
            update_count: 2,
        });

        let mut buf = BytesMut::new();
        action.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreActionType::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, action);
    }

    #[test]
    fn test_data_store_removal_roundtrip() {
        let action = DataStoreActionType::Removal(DataStoreRemoval {
            data_store_name: "temp_cache".to_string(),
        });

        let mut buf = BytesMut::new();
        action.write_to(&mut buf);

        let mut read_buf = buf.freeze();
        let decoded = DataStoreActionType::read_from(&mut read_buf).unwrap();

        assert_eq!(decoded, action);
    }
}
