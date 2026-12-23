//! Bit array implementations for chunk storage
//!
//! Ported from: org/geysermc/geyser/level/chunk/bitarray/BitArray.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/chunk/bitarray
//!
//! These bit arrays store block palette indices packed into 32-bit words.
//! Different versions support different bits per block (1-16).

mod pow2;
mod padded;
mod singleton;
mod version;

pub use pow2::Pow2BitArray;
pub use padded::PaddedBitArray;
pub use singleton::SingletonBitArray;
pub use version::BitArrayVersion;

use bedrock_protocol_rs::types::VarIntWrite;
use bytes::BytesMut;

/// Enum-based bit array that can hold any variant
#[derive(Debug, Clone)]
pub enum BitArray {
    Pow2(Pow2BitArray),
    Padded(PaddedBitArray),
    Singleton(SingletonBitArray),
}

impl BitArray {
    /// Set the value at the given index
    pub fn set(&mut self, index: usize, value: u32) {
        match self {
            Self::Pow2(arr) => arr.set(index, value),
            Self::Padded(arr) => arr.set(index, value),
            Self::Singleton(arr) => arr.set(index, value),
        }
    }

    /// Get the value at the given index
    pub fn get(&self, index: usize) -> u32 {
        match self {
            Self::Pow2(arr) => arr.get(index),
            Self::Padded(arr) => arr.get(index),
            Self::Singleton(arr) => arr.get(index),
        }
    }

    /// Get the number of entries
    pub fn size(&self) -> usize {
        match self {
            Self::Pow2(arr) => arr.size(),
            Self::Padded(arr) => arr.size(),
            Self::Singleton(arr) => arr.size(),
        }
    }

    /// Get the underlying word array
    pub fn words(&self) -> &[u32] {
        match self {
            Self::Pow2(arr) => arr.words(),
            Self::Padded(arr) => arr.words(),
            Self::Singleton(arr) => arr.words(),
        }
    }

    /// Get the bit array version
    pub fn version(&self) -> BitArrayVersion {
        match self {
            Self::Pow2(arr) => arr.version(),
            Self::Padded(arr) => arr.version(),
            Self::Singleton(arr) => arr.version(),
        }
    }

    /// Write the palette size to the network buffer
    pub fn write_size_to_network(&self, buffer: &mut BytesMut, size: usize) {
        match self {
            Self::Singleton(_) => {
                // Singleton doesn't write size
            }
            _ => {
                buffer.write_var_int(size as i32);
            }
        }
    }
}
