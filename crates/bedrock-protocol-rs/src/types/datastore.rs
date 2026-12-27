//! What the server and the scripts of the client share, for example with custom screens
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/datastore/
//! Link: https://github.com/CloudburstMC/Protocol/tree/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/datastore

use bytes::{Bytes, BytesMut};

use super::{ProtocolError, ProtocolResult};
use crate::wire::prelude::*;
use crate::wire::Codec;

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum DataStoreValue {
    #[id(0)]
    Double(f64),
    #[id(1)]
    Boolean(bool),
    #[id(2)]
    String(String),
}

impl Default for DataStoreValue {
    fn default() -> Self {
        Self::Boolean(false)
    }
}

/// `cereal::DynamicValue`
#[derive(Debug, Clone, Default, PartialEq, Wire)]
#[tag(I32Le)]
pub enum DataStoreDynamicValue {
    #[default]
    #[id(0)]
    Null,
    #[id(1)]
    Bool(bool),
    #[id(2)]
    Int64(i64),
    #[id(3)]
    Double(f64),
    #[id(4)]
    String(String),
    #[id(5)]
    List(Vec<DataStoreDynamicValue>),
    #[id(6)]
    Map(Vec<DataStoreDynamicEntry>),
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DataStoreDynamicEntry {
    pub key: String,
    pub value: DataStoreDynamicValue,
}

/// Since 2259 a change has the same few types as an update
struct ChangedValue;
impl Codec<DataStoreDynamicValue> for ChangedValue {
    fn write(value: &DataStoreDynamicValue, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2259 {
            return value.write(buf, version);
        }
        let value = match value {
            DataStoreDynamicValue::Bool(value) => DataStoreValue::Boolean(*value),
            DataStoreDynamicValue::Int64(value) => DataStoreValue::Double(*value as f64),
            DataStoreDynamicValue::Double(value) => DataStoreValue::Double(*value),
            DataStoreDynamicValue::String(value) => DataStoreValue::String(value.clone()),
            other => {
                return Err(ProtocolError::SerializeError(format!(
                    "version {version} can't change a data store to {other:?}"
                )))
            }
        };
        value.write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<DataStoreDynamicValue> {
        if version < 2259 {
            return Wire::read(buf, version);
        }
        Ok(match DataStoreValue::read(buf, version)? {
            DataStoreValue::Double(value) => DataStoreDynamicValue::Double(value),
            DataStoreValue::Boolean(value) => DataStoreDynamicValue::Bool(value),
            DataStoreValue::String(value) => DataStoreDynamicValue::String(value),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DataStoreUpdate {
    pub data_store_name: String,
    #[until(2259)]
    pub property: String,
    #[until(2259)]
    pub path: String,
    pub data: DataStoreValue,
    #[wire(I32Le)]
    pub update_count: i32,
    #[until(2259)]
    #[wire(I32Le)]
    pub path_update_count: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct DataStoreChange {
    pub data_store_name: String,
    #[until(2259)]
    pub property: String,
    #[wire(I32Le)]
    pub update_count: i32,
    #[wire(ChangedValue)]
    pub new_value: DataStoreDynamicValue,
}

#[derive(Debug, Clone, PartialEq, Wire)]
#[tag(VarUint)]
pub enum DataStoreAction {
    #[id(0)]
    Update(DataStoreUpdate),
    #[id(1)]
    Change(DataStoreChange),
    #[id(2)]
    Removal { data_store_name: String },
}
