//! Packet codec for encoding/decoding Bedrock packets over the network
//!
//! Bedrock packets are sent in batches with compression:
//! 1. Multiple packets are concatenated (each prefixed with varint length)
//! 2. The batch is compressed (zlib/snappy/none based on settings)
//! 3. A header byte is prepended indicating compression type
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchDecoder.java
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/batch/BedrockBatchEncoder.java
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/compression/CompressionCodec.java
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/compression/ZlibCompression.java
//! Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/compression/SnappyCompression.java

use bytes::{Buf, Bytes, BytesMut};

use super::deflate::deflate;
use super::encryption::CHECKSUM_SIZE;
use super::inflate::inflate;
use crate::types::{VarIntRead, VarIntWrite};

/// `BedrockBatchDecoder.DEFAULT_MAX_PACKETS`: the most packets a client may put into one batch
const MAX_PACKETS_PER_BATCH: usize = 1024;
/// `BedrockBatchDecoder.DEFAULT_MAX_SERVER_PACKETS`: servers batch far more
#[cfg(feature = "test-utils")]
const MAX_PACKETS_PER_SERVER_BATCH: usize = 65536;
/// `bedrock.maxDecompressedBytes`
const MAX_DECOMPRESSED_BYTES: usize = 10 * 1024 * 1024;

fn invalid_data(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.into())
}


/// Compression algorithm used for packet batches
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressionAlgorithm {
    /// No compression (header byte 0xFF)
    None,
    /// Zlib/Deflate compression (header byte 0x00)
    #[default]
    Zlib,
    /// Snappy compression (header byte 0x01)
    Snappy,
}

impl CompressionAlgorithm {
    /// Get the header byte for this compression type
    pub fn header_byte(&self) -> u8 {
        match self {
            CompressionAlgorithm::None => 0xFF,
            CompressionAlgorithm::Zlib => 0x00,
            CompressionAlgorithm::Snappy => 0x01,
        }
    }

    /// Parse compression type from header byte
    pub fn from_header_byte(byte: u8) -> Option<Self> {
        match byte {
            0xFF => Some(CompressionAlgorithm::None),
            0x00 => Some(CompressionAlgorithm::Zlib),
            0x01 => Some(CompressionAlgorithm::Snappy),
            _ => None,
        }
    }
}

/// How many bytes a packet takes up in a batch, with its length ahead of it
pub fn size_in_batch(packet: &[u8]) -> usize {
    let bits = usize::BITS - (packet.len() | 1).leading_zeros();
    bits.div_ceil(7) as usize + packet.len()
}

/// Packet codec for encoding/decoding Bedrock packet batches
#[derive(Debug, Clone, Copy)]
pub struct PacketCodec {
    /// Compression algorithm to use
    pub compression: CompressionAlgorithm,
    /// Compression threshold (packets smaller than this are not compressed)
    pub compression_threshold: usize,
    /// Compression level (0-9, higher = better compression but slower)
    pub compression_level: u32,
    /// Whether compression header prefix is used
    /// Before NetworkSettings negotiation, packets are sent without prefix
    pub prefixed: bool,
    /// The most packets a received batch may hold
    max_packets: usize,
}

impl Default for PacketCodec {
    fn default() -> Self {
        Self {
            compression: CompressionAlgorithm::Zlib,
            compression_threshold: 256,
            compression_level: 7,
            prefixed: true,
            max_packets: MAX_PACKETS_PER_BATCH,
        }
    }
}

impl PacketCodec {
    /// Create a new packet codec with default settings
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a codec with no compression and no prefix (for initial login handshake)
    /// Before NetworkSettings is negotiated, packets are sent without compression header
    pub fn uncompressed() -> Self {
        Self {
            compression: CompressionAlgorithm::None,
            compression_threshold: 0,
            compression_level: 0,
            prefixed: false, // No prefix before NetworkSettings negotiation
            max_packets: MAX_PACKETS_PER_BATCH,
        }
    }

    /// The other side is a server
    #[cfg(feature = "test-utils")]
    pub fn expect_server_batches(&mut self) {
        self.max_packets = MAX_PACKETS_PER_SERVER_BATCH;
    }

    /// Enable compression with prefix (call after NetworkSettings negotiation)
    pub fn enable_compression(&mut self, algorithm: CompressionAlgorithm, threshold: usize, level: u32) {
        self.compression = algorithm;
        self.compression_threshold = threshold;
        self.compression_level = level;
        self.prefixed = true; // Enable prefix after negotiation
    }

    /// Encode a batch of packets into a single network frame
    ///
    /// Each packet in the batch is prefixed with its varint length,
    /// then the batch is optionally compressed.
    pub fn encode_batch(&self, packets: &[Bytes]) -> Result<Bytes, std::io::Error> {
        let mut batch = Vec::new();
        self.append_batch(packets, &mut batch)?;
        Ok(batch.into())
    }

    /// Encode packets that have their lengths in front already. The parts can begin and end anywhere.
    pub fn encode_framed(&self, parts: &[Bytes]) -> Result<Bytes, std::io::Error> {
        let mut batch = Vec::new();
        self.append_framed(parts, &mut batch)?;
        Ok(batch.into())
    }

    /// Like [`Self::encode_batch`], but behind what is in `output` already
    pub(super) fn append_batch(&self, packets: &[Bytes], output: &mut Vec<u8>) -> Result<(), std::io::Error> {
        let size: usize = packets.iter().map(|packet| size_in_batch(packet)).sum();
        let mut lengths = BytesMut::new();
        packets.iter().for_each(|packet| lengths.write_unsigned_var_int(packet.len() as u32));
        let mut lengths = &lengths[..];
        let parts = packets.iter().flat_map(|packet| {
            let (length, others) = lengths.split_at(size_in_batch(packet) - packet.len());
            lengths = others;
            [length, &packet[..]]
        });
        self.append(parts, size, output)
    }

    /// Like [`Self::encode_framed`], but behind what is in `output` already
    pub(super) fn append_framed(&self, parts: &[Bytes], output: &mut Vec<u8>) -> Result<(), std::io::Error> {
        self.append(parts.iter().map(|part| &part[..]), parts.iter().map(Bytes::len).sum(), output)
    }

    fn append<'a>(
        &self,
        parts: impl Iterator<Item = &'a [u8]>,
        size: usize,
        output: &mut Vec<u8>,
    ) -> Result<(), std::io::Error> {
        // Before the negotiation there is neither compression nor a header
        let is_compressed = self.prefixed && size >= self.compression_threshold;
        let algorithm = if is_compressed { self.compression } else { CompressionAlgorithm::None };
        if self.prefixed {
            output.push(algorithm.header_byte());
        }
        match algorithm {
            CompressionAlgorithm::None => {
                // The encryption appends its checksum
                output.reserve_exact(size + CHECKSUM_SIZE);
                parts.for_each(|part| output.extend_from_slice(part));
            }
            // The parts go into the compression one by one, so that they aren't there twice
            CompressionAlgorithm::Zlib => deflate(parts, size, self.compression_level, output)?,
            CompressionAlgorithm::Snappy => {
                let mut batch = Vec::with_capacity(size);
                parts.for_each(|part| batch.extend_from_slice(part));
                let start = output.len();
                output.resize(start + snap::raw::max_compress_len(size), 0);
                let compressed = snap::raw::Encoder::new().compress(&batch, &mut output[start..])?;
                output.truncate(start + compressed);
            }
        }
        Ok(())
    }

    /// Decode a network frame into individual packets
    ///
    /// Returns a vector of raw packet bytes (without length prefixes).
    pub fn decode_batch(&self, mut data: Bytes) -> Result<Vec<Bytes>, std::io::Error> {
        if data.is_empty() {
            return Ok(vec![]);
        }

        // If not prefixed (initial handshake), data is raw without compression header
        let batch_data = if !self.prefixed {
            data
        } else {
            // Read compression header
            let compression_byte = data.get_u8();
            let compression = CompressionAlgorithm::from_header_byte(compression_byte)
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("Unknown compression type: 0x{compression_byte:02X}"),
                    )
                })?;

            // Decompress if needed
            match compression {
                CompressionAlgorithm::None => data,
                CompressionAlgorithm::Zlib => match inflate(&data, MAX_DECOMPRESSED_BYTES)? {
                    Some(decompressed) => Bytes::from(decompressed),
                    None => return Err(invalid_data("Inflated data exceeds maximum size")),
                },
                CompressionAlgorithm::Snappy => {
                    if snap::raw::decompress_len(&data)? > MAX_DECOMPRESSED_BYTES {
                        return Err(invalid_data("Inflated data exceeds maximum size"));
                    }
                    let decompressed = snap::raw::Decoder::new()
                        .decompress_vec(data.as_ref())
                        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                    Bytes::from(decompressed)
                }
            }
        };

        // Parse individual packets
        let mut packets = Vec::new();
        let mut remaining = batch_data;

        while remaining.has_remaining() {
            let length = remaining
                .read_unsigned_var_int()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?
                as usize;

            if length == 0 || length > remaining.remaining() {
                return Err(invalid_data(format!("Invalid packet length {length}")));
            }
            if packets.len() == self.max_packets {
                return Err(invalid_data(format!("Batch holds more than {} packets", self.max_packets)));
            }

            let packet = remaining.copy_to_bytes(length);
            packets.push(packet);
        }

        Ok(packets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_big_and_broken_batches_are_refused() {
        let refused = |codec: &PacketCodec, batch: Bytes, message| {
            let error = codec.decode_batch(batch).unwrap_err().to_string();
            assert!(error.contains(message), "{error}");
        };
        let plain = PacketCodec::uncompressed();
        assert_eq!(plain.decode_batch([1, 5].repeat(1024).into()).unwrap().len(), 1024);
        refused(&plain, [1, 5].repeat(1025).into(), "more than 1024 packets");
        refused(&plain, Bytes::from_static(&[1, 5, 0]), "Invalid packet length 0");
        refused(&plain, Bytes::from_static(&[3, 5]), "Invalid packet length 3");

        for algorithm in [CompressionAlgorithm::Zlib, CompressionAlgorithm::Snappy] {
            let mut codec = PacketCodec::new();
            codec.enable_compression(algorithm, 0, 1);
            let bomb = codec.encode_batch(&[vec![0; MAX_DECOMPRESSED_BYTES].into()]).unwrap();
            assert!(bomb.len() < MAX_DECOMPRESSED_BYTES / 10);
            refused(&codec, bomb, "exceeds maximum size");
        }
    }

    #[test]
    fn the_threshold_counts_the_length_prefixes() {
        let mut codec = PacketCodec::new();
        for length in [1, 127, 128, 16_383, 16_384] {
            let packets = [Bytes::from(vec![7; length]), Bytes::from_static(b"end")];
            let batch = PacketCodec::uncompressed().encode_batch(&packets).unwrap();
            for (threshold, header) in [(batch.len(), 0x00), (batch.len() + 1, 0xFF)] {
                codec.enable_compression(CompressionAlgorithm::Zlib, threshold, 6);
                let encoded = codec.encode_batch(&packets).unwrap();
                assert_eq!(encoded[0], header, "{length}");
                assert_eq!(codec.decode_batch(encoded).unwrap(), packets);
            }
        }
    }

    #[test]
    fn a_deflated_batch_may_end_early() {
        // Flushed, but without the block that ends a stream
        let mut codec = PacketCodec::new();
        let packets = [Bytes::from(vec![7; 300]), Bytes::from_static(&[1, 2, 3])];
        let whole = codec.encode_batch(&packets).unwrap();
        codec.enable_compression(CompressionAlgorithm::Zlib, 0, 6);
        let mut flushed = vec![0];
        let mut deflater = flate2::Compress::new(flate2::Compression::new(6), false);
        let raw = PacketCodec::uncompressed().encode_batch(&packets).unwrap();
        flushed.resize(100, 0);
        deflater.compress(&raw, &mut flushed[1..], flate2::FlushCompress::Sync).unwrap();
        flushed.truncate(1 + deflater.total_out() as usize);
        for batch in [whole, flushed.into()] {
            assert_eq!(codec.decode_batch(batch).unwrap(), packets);
        }

        // Reads what is there, but not what is broken
        let batch = codec.encode_batch(&[Bytes::from((0..=255).collect::<Vec<u8>>())]).unwrap();
        let error = codec.decode_batch(batch.slice(..100)).unwrap_err().to_string();
        assert!(error.contains("Invalid packet length"), "{error}");
        assert!(codec.decode_batch(Bytes::from_static(&[0, 0xff, 0xff])).is_err());
    }

    #[test]
    fn the_size_in_a_batch_is_the_one_that_is_written() {
        let codec = PacketCodec::uncompressed();
        for length in [1, 127, 128, 16_383, 16_384, 2_097_151, 2_097_152] {
            let packet = Bytes::from(vec![5; length]);
            assert_eq!(codec.encode_batch(std::slice::from_ref(&packet)).unwrap().len(), size_in_batch(&packet), "{length}");
        }
    }

    #[test]
    fn test_encode_decode_uncompressed() {
        let codec = PacketCodec::uncompressed();
        let packets = vec![
            Bytes::from_static(&[0x01, 0x02, 0x03]),
            Bytes::from_static(&[0x04, 0x05]),
        ];

        let encoded = codec.encode_batch(&packets).unwrap();
        let decoded = codec.decode_batch(encoded).unwrap();

        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].as_ref(), &[0x01, 0x02, 0x03]);
        assert_eq!(decoded[1].as_ref(), &[0x04, 0x05]);
    }

    #[test]
    fn test_encode_decode_compressed_zlib() {
        let codec = PacketCodec {
            compression: CompressionAlgorithm::Zlib,
            compression_threshold: 0, // Always compress
            compression_level: 6,
            prefixed: true,
            ..PacketCodec::new()
        };

        // Create a larger packet to test compression
        let packet_data: Vec<u8> = (0..256).map(|i| (i % 256) as u8).collect();
        let packets = vec![Bytes::from(packet_data.clone())];

        let encoded = codec.encode_batch(&packets).unwrap();
        let decoded = codec.decode_batch(encoded).unwrap();

        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].as_ref(), packet_data.as_slice());
    }

    #[test]
    fn test_encode_decode_compressed_snappy() {
        let codec = PacketCodec {
            compression: CompressionAlgorithm::Snappy,
            compression_threshold: 0, // Always compress
            compression_level: 0, // Not used for Snappy
            prefixed: true,
            ..PacketCodec::new()
        };

        // Create a larger packet to test compression
        let packet_data: Vec<u8> = (0..256).map(|i| (i % 256) as u8).collect();
        let packets = vec![Bytes::from(packet_data.clone())];

        let encoded = codec.encode_batch(&packets).unwrap();

        // Verify it has the Snappy header byte
        assert_eq!(encoded[0], 0x01);

        let decoded = codec.decode_batch(encoded).unwrap();

        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].as_ref(), packet_data.as_slice());
    }

    #[test]
    fn test_snappy_multiple_packets() {
        let codec = PacketCodec {
            compression: CompressionAlgorithm::Snappy,
            compression_threshold: 0,
            compression_level: 0,
            prefixed: true,
            ..PacketCodec::new()
        };

        let packets = vec![
            Bytes::from_static(&[0x01, 0x02, 0x03, 0x04, 0x05]),
            Bytes::from_static(&[0x10, 0x20, 0x30]),
            Bytes::from_static(&[0xAA, 0xBB, 0xCC, 0xDD]),
        ];

        let encoded = codec.encode_batch(&packets).unwrap();
        let decoded = codec.decode_batch(encoded).unwrap();

        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded[0].as_ref(), &[0x01, 0x02, 0x03, 0x04, 0x05]);
        assert_eq!(decoded[1].as_ref(), &[0x10, 0x20, 0x30]);
        assert_eq!(decoded[2].as_ref(), &[0xAA, 0xBB, 0xCC, 0xDD]);
    }
}
