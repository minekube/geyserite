//! Packet codec for encoding and decoding Java protocol packets
//!
//! Based on MCProtocolLib's codec system.
//! Handles packet framing, compression, and encryption.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use flate2::read::{ZlibDecoder, ZlibEncoder};
use flate2::Compression;
use std::io::Read;

use crate::error::{JavaProtocolError, Result};
use crate::packet::{read_varint, write_varint, varint_size, RawPacket};

/// Minimum packet size to compress (default: 256 bytes)
pub const DEFAULT_COMPRESSION_THRESHOLD: i32 = 256;

/// Maximum packet size (2MB)
pub const MAX_PACKET_SIZE: usize = 2 * 1024 * 1024;

/// Codec for encoding/decoding Java protocol packets
///
/// Handles:
/// - Packet framing (length prefix)
/// - Optional compression (zlib)
/// - Optional encryption (AES/CFB8)
pub struct PacketCodec {
    /// Compression threshold (-1 = disabled)
    compression_threshold: i32,
    /// Whether encryption is enabled
    encryption_enabled: bool,
    // TODO: Add encryption state (AES cipher)
}

impl PacketCodec {
    /// Create a new codec with default settings
    pub fn new() -> Self {
        Self {
            compression_threshold: -1,
            encryption_enabled: false,
        }
    }

    /// Enable compression with the given threshold
    pub fn enable_compression(&mut self, threshold: i32) {
        self.compression_threshold = threshold;
    }

    /// Check if compression is enabled
    pub fn is_compression_enabled(&self) -> bool {
        self.compression_threshold >= 0
    }

    /// Enable encryption
    ///
    /// TODO: Take encryption key and initialize cipher
    pub fn enable_encryption(&mut self, _shared_secret: &[u8]) {
        self.encryption_enabled = true;
        // TODO: Initialize AES/CFB8 cipher
    }

    /// Check if encryption is enabled
    pub fn is_encryption_enabled(&self) -> bool {
        self.encryption_enabled
    }

    /// Encode a raw packet to bytes
    ///
    /// Format without compression:
    /// - Length (VarInt): packet ID length + data length
    /// - Packet ID (VarInt)
    /// - Data
    ///
    /// Format with compression:
    /// - Packet Length (VarInt): length of (Data Length + compressed data)
    /// - Data Length (VarInt): uncompressed length (0 if not compressed)
    /// - Data: compressed or uncompressed packet data
    pub fn encode(&self, packet: &RawPacket) -> Result<Bytes> {
        let mut buf = BytesMut::new();

        if self.is_compression_enabled() {
            self.encode_compressed(packet, &mut buf)?;
        } else {
            self.encode_uncompressed(packet, &mut buf)?;
        }

        // TODO: Encrypt if enabled

        Ok(buf.freeze())
    }

    /// Encode without compression
    fn encode_uncompressed(&self, packet: &RawPacket, buf: &mut BytesMut) -> Result<()> {
        let packet_id_size = varint_size(packet.id);
        let total_size = packet_id_size + packet.data.len();

        // Write length prefix
        write_varint(buf, total_size as i32);
        // Write packet ID
        write_varint(buf, packet.id);
        // Write data
        buf.put_slice(&packet.data);

        Ok(())
    }

    /// Encode with compression
    fn encode_compressed(&self, packet: &RawPacket, buf: &mut BytesMut) -> Result<()> {
        let packet_id_size = varint_size(packet.id);
        let uncompressed_size = packet_id_size + packet.data.len();

        if (uncompressed_size as i32) < self.compression_threshold {
            // Don't compress - send with data length = 0
            let packet_length = 1 + packet_id_size + packet.data.len(); // 1 for data_length varint (0)
            write_varint(buf, packet_length as i32);
            write_varint(buf, 0); // Uncompressed
            write_varint(buf, packet.id);
            buf.put_slice(&packet.data);
        } else {
            // Compress the packet
            let mut uncompressed = BytesMut::new();
            write_varint(&mut uncompressed, packet.id);
            uncompressed.put_slice(&packet.data);

            // Compress with zlib
            let mut encoder = ZlibEncoder::new(uncompressed.as_ref(), Compression::default());
            let mut compressed = Vec::new();
            encoder.read_to_end(&mut compressed).map_err(|e| {
                JavaProtocolError::Encoding(format!("Failed to compress packet: {}", e))
            })?;

            let data_length_size = varint_size(uncompressed_size as i32);
            let packet_length = data_length_size + compressed.len();

            write_varint(buf, packet_length as i32);
            write_varint(buf, uncompressed_size as i32);
            buf.put_slice(&compressed);
        }

        Ok(())
    }

    /// Decode a packet from bytes
    ///
    /// Returns the decoded packet and remaining bytes, or None if incomplete.
    pub fn decode(&self, buf: &mut BytesMut) -> Result<Option<RawPacket>> {
        // TODO: Decrypt if enabled

        if self.is_compression_enabled() {
            self.decode_compressed(buf)
        } else {
            self.decode_uncompressed(buf)
        }
    }

    /// Decode without compression
    fn decode_uncompressed(&self, buf: &mut BytesMut) -> Result<Option<RawPacket>> {
        if buf.is_empty() {
            return Ok(None);
        }

        // Try to read length
        let mut peek = buf.as_ref();
        let length = match try_read_varint(&mut peek) {
            Some(len) => len as usize,
            None => return Ok(None), // Incomplete varint
        };

        let length_size = buf.len() - peek.len();

        if length > MAX_PACKET_SIZE {
            return Err(JavaProtocolError::Decoding(format!(
                "Packet too large: {} bytes",
                length
            )));
        }

        // Check if we have the full packet
        if buf.len() < length_size + length {
            return Ok(None);
        }

        // Consume the length
        buf.advance(length_size);

        // Read packet data
        let mut packet_data = buf.split_to(length);

        // Read packet ID
        let packet_id = read_varint(&mut packet_data)?;

        Ok(Some(RawPacket::new(packet_id, packet_data.freeze())))
    }

    /// Decode with compression
    fn decode_compressed(&self, buf: &mut BytesMut) -> Result<Option<RawPacket>> {
        if buf.is_empty() {
            return Ok(None);
        }

        // Try to read packet length
        let mut peek = buf.as_ref();
        let packet_length = match try_read_varint(&mut peek) {
            Some(len) => len as usize,
            None => return Ok(None),
        };

        let length_size = buf.len() - peek.len();

        if packet_length > MAX_PACKET_SIZE {
            return Err(JavaProtocolError::Decoding(format!(
                "Packet too large: {} bytes",
                packet_length
            )));
        }

        // Check if we have the full packet
        if buf.len() < length_size + packet_length {
            return Ok(None);
        }

        // Consume the length
        buf.advance(length_size);

        // Read the packet data
        let mut packet_data = buf.split_to(packet_length);

        // Read data length (uncompressed size)
        let data_length = read_varint(&mut packet_data)?;

        let final_data = if data_length == 0 {
            // Not compressed
            packet_data
        } else {
            // Compressed - decompress with zlib
            let mut decoder = ZlibDecoder::new(packet_data.as_ref());
            let mut decompressed = Vec::with_capacity(data_length as usize);
            decoder.read_to_end(&mut decompressed).map_err(|e| {
                JavaProtocolError::Decoding(format!("Failed to decompress packet: {}", e))
            })?;

            if decompressed.len() != data_length as usize {
                return Err(JavaProtocolError::Decoding(format!(
                    "Decompressed size mismatch: expected {}, got {}",
                    data_length,
                    decompressed.len()
                )));
            }

            BytesMut::from(decompressed.as_slice())
        };

        // Read packet ID from final data
        let mut final_buf = final_data.freeze();
        let packet_id = read_varint(&mut final_buf)?;

        Ok(Some(RawPacket::new(packet_id, final_buf)))
    }
}

impl Default for PacketCodec {
    fn default() -> Self {
        Self::new()
    }
}

/// Try to read a VarInt without consuming from buffer
fn try_read_varint(buf: &mut &[u8]) -> Option<i32> {
    let mut result = 0i32;
    let mut shift = 0;
    let mut consumed = 0;

    for byte in buf.iter() {
        consumed += 1;
        result |= ((byte & 0x7F) as i32) << shift;

        if byte & 0x80 == 0 {
            *buf = &buf[consumed..];
            return Some(result);
        }

        shift += 7;
        if shift >= 32 {
            return None; // Invalid VarInt
        }
    }

    None // Incomplete
}
