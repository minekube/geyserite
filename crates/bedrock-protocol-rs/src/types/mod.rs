//! Common protocol types
//!
//! Ported from: org/cloudburstmc/protocol/common/util/VarInts.java

pub mod enums;
pub mod nbt;
mod container;
mod datastore;
mod entity_data;
pub(crate) mod item;
mod join_info;
mod scoreboard;
mod skin;
mod structure;
mod varint;
mod vector;

pub use container::*;
pub use datastore::*;
pub use entity_data::*;
pub use enums::*;
pub use item::{ItemData, BLOCKING_ITEM_IDENTIFIER};
pub use join_info::*;
pub use scoreboard::{ScoreInfo, ScorerType};
pub use skin::*;
pub use structure::*;
pub use varint::*;
pub use vector::*;
pub use vector::trig_math;
pub use vector::generic_math;

use std::convert::Infallible;
use thiserror::Error;

/// Wrapper type for VarInt (zigzag encoded i32)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VarInt(pub i32);

impl From<i32> for VarInt {
    fn from(v: i32) -> Self {
        VarInt(v)
    }
}

impl From<VarInt> for i32 {
    fn from(v: VarInt) -> Self {
        v.0
    }
}

/// Wrapper type for VarLong (unsigned varint u64)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VarLong(pub u64);

impl From<u64> for VarLong {
    fn from(v: u64) -> Self {
        VarLong(v)
    }
}

impl From<VarLong> for u64 {
    fn from(v: VarLong) -> Self {
        v.0
    }
}

/// Type alias for read extension trait (used by generated code)
pub trait ReadExt: VarIntRead {
    /// Read a signed VarInt (zigzag encoded)
    fn read_var_i32(&mut self) -> ProtocolResult<i32> {
        self.read_var_int()
    }

    /// Read an unsigned VarLong
    fn read_var_u64(&mut self) -> ProtocolResult<u64> {
        self.read_unsigned_var_long()
    }
}

impl<T: VarIntRead> ReadExt for T {}

/// Type alias for write extension trait (used by generated code)
pub trait WriteExt: VarIntWrite {
    /// Write a signed VarInt (zigzag encoded)
    fn write_var_i32(&mut self, value: i32) {
        self.write_var_int(value);
    }

    /// Write an unsigned VarLong
    fn write_var_u64(&mut self, value: u64) {
        self.write_unsigned_var_long(value);
    }
}

impl<T: VarIntWrite> WriteExt for T {}

/// Protocol errors
#[derive(Error, Debug)]
pub enum ProtocolError {
    #[error("Buffer underflow: not enough bytes to read")]
    BufferUnderflow,

    #[error("Buffer overflow: not enough space to write")]
    BufferOverflow,

    #[error("VarInt too large: exceeded maximum bytes")]
    VarIntTooLarge,

    #[error("Invalid enum value: {0}")]
    InvalidEnumValue(i32),

    #[error("Packet serialization error: {0}")]
    SerializeError(String),

    #[error("Packet deserialization error: {0}")]
    DeserializeError(String),

    #[error("Unknown packet ID: {0}")]
    UnknownPacket(u32),

    #[error("NBT error: {0}")]
    NbtError(String),
}

/// Result type for protocol operations
pub type ProtocolResult<T> = Result<T, ProtocolError>;

/// Allow converting from Infallible (used by derive macro for infallible operations)
impl From<Infallible> for ProtocolError {
    fn from(_: Infallible) -> Self {
        // This is unreachable since Infallible has no variants
        unreachable!()
    }
}
