//! Packet codec for encoding and decoding Java protocol packets
//!
//! Based on MCProtocolLib's codec system.
//! Handles packet framing, compression, and encryption.

use aes::Aes128;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use cfb8::cipher::KeyIvInit;
use cfb8::{Decryptor, Encryptor};
use flate2::read::ZlibEncoder;
use flate2::Compression;
use std::io::Read;

use crate::crypt::{ConnectionSettings, Encryption};
use crate::error::{JavaProtocolError, Result};
use crate::inflate::inflate;
use crate::packet::{read_varint, write_varint, varint_size, RawPacket};

/// Type aliases for AES-128/CFB8 ciphers
type Aes128Cfb8Enc = Encryptor<Aes128>;
type Aes128Cfb8Dec = Decryptor<Aes128>;

/// Minimum packet size to compress (default: 256 bytes)
pub const DEFAULT_COMPRESSION_THRESHOLD: i32 = 256;

/// The length of a packet on the wire has at most three bytes, which is just below 2 MiB
///
/// Ported from: `MinecraftPacketSerializer.getLengthSize`
const MAX_LENGTH_SIZE: usize = 3;

/// The most a packet may have after it is decompressed
///
/// Ported from: `PacketCompressionCodec.MAX_UNCOMPRESSED_SIZE`
const MAX_UNCOMPRESSED_SIZE: usize = 8 * 1024 * 1024;

/// Codec for encoding/decoding Java protocol packets
///
/// Handles:
/// - Packet framing (length prefix)
/// - Optional compression (zlib)
/// - Optional encryption (AES/CFB8)
///
/// The Java protocol uses AES-128 in CFB8 mode, with a key and an IV for each direction.
pub struct PacketCodec {
    /// Compression threshold (-1 = disabled)
    compression_threshold: i32,
    /// Whether packets have to be at least as big as the threshold to be compressed
    validates_decompression: bool,
    /// Encryption cipher for encoding
    encryptor: Option<Aes128Cfb8Enc>,
    /// Decryption cipher for decoding
    decryptor: Option<Aes128Cfb8Dec>,
}

impl PacketCodec {
    /// Create a new codec with default settings
    pub fn new() -> Self {
        Self {
            compression_threshold: -1,
            validates_decompression: false,
            encryptor: None,
            decryptor: None,
        }
    }

    /// Refuses packets that are compressed although they are smaller than the threshold
    ///
    /// Ported from: `CompressionConfig.validateDecompression`. The upper limit always counts here.
    pub fn validate_decompression(mut self, validate: bool) -> Self {
        self.validates_decompression = validate;
        self
    }

    /// Enable compression with the given threshold
    pub fn enable_compression(&mut self, threshold: i32) {
        self.compression_threshold = threshold;
    }

    /// Get the current compression threshold
    pub fn compression_threshold(&self) -> i32 {
        self.compression_threshold
    }

    /// Check if compression is enabled
    pub fn is_compression_enabled(&self) -> bool {
        self.compression_threshold >= 0
    }

    /// Change what everything from now on uses
    ///
    /// Ported from: org/geysermc/mcprotocollib/network/crypt/AESEncryption.java
    pub fn apply(&mut self, settings: &ConnectionSettings) {
        if let Some(encryption) = &settings.encryption {
            let Encryption { in_key, out_key, in_iv, out_iv } = encryption;
            self.encryptor = Some(Aes128Cfb8Enc::new(out_key.into(), out_iv.into()));
            self.decryptor = Some(Aes128Cfb8Dec::new(in_key.into(), in_iv.into()));
        }
        if let Some(threshold) = settings.compression {
            self.enable_compression(threshold);
        }
    }

    /// Check if encryption is enabled
    pub fn is_encryption_enabled(&self) -> bool {
        self.encryptor.is_some()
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
    pub fn encode(&mut self, packet: &RawPacket) -> Result<Bytes> {
        let mut buf = BytesMut::new();
        self.encode_to(packet, &mut buf)?;
        Ok(buf.freeze())
    }

    /// Like [`Self::encode`], but behind what is in the buffer. An error leaves the buffer as it was.
    pub fn encode_to(&mut self, packet: &RawPacket, buf: &mut BytesMut) -> Result<()> {
        let start = buf.len();
        if self.is_compression_enabled() {
            self.encode_compressed(packet, buf)?;
        } else {
            self.encode_uncompressed(packet, buf)?;
        }

        if let Some(encryptor) = &mut self.encryptor {
            encryptor.encrypt(&mut buf[start..]);
        }

        if let Some(settings) = packet.settings_after() {
            self.apply(settings);
        }
        Ok(())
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
                JavaProtocolError::Encoding(format!("Failed to compress packet: {e}"))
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
    ///
    /// Note: Decryption is applied to the input buffer in-place. For streaming
    /// decryption, the caller should provide already-decrypted data or call
    /// `decrypt_in_place` on incoming bytes before calling decode.
    pub fn decode(&self, buf: &mut BytesMut) -> Result<Option<RawPacket>> {
        self.decode_unless(buf, |_, _| false)?.map(ReceivedPacket::decompress).transpose()
    }

    /// Like [`Self::decode`], but a packet stays compressed if `waits` says so. It gets the size after decompression,
    /// and what tells the id, as that has to be decompressed first.
    pub fn decode_unless(
        &self,
        buf: &mut BytesMut,
        waits: impl Fn(usize, &dyn Fn() -> Option<i32>) -> bool,
    ) -> Result<Option<ReceivedPacket>> {
        while let Some(frame) = next_frame(buf)? {
            let mut frame = frame.freeze();
            let size = if self.is_compression_enabled() { self.decompressed_size(&mut frame)? } else { 0 };
            if size > 0 && waits(size, &|| packet_id(&frame)) {
                return Ok(Some(ReceivedPacket::Compressed(CompressedPacket { data: copy(&frame), size })));
            }
            let data = if size > 0 { decompress(&frame, size)? } else { copy(&frame) };
            // Java skips empty packets
            if !data.is_empty() {
                return Ok(Some(ReceivedPacket::Whole(with_id(data)?)));
            }
        }
        Ok(None)
    }

    /// Reads how large the data behind it gets, 0 if that is not compressed
    ///
    /// Ported from: org/geysermc/mcprotocollib/network/netty/PacketCompressionCodec.java
    fn decompressed_size(&self, frame: &mut Bytes) -> Result<usize> {
        if frame.is_empty() {
            return Ok(0);
        }
        let claimed = read_varint(frame)?;
        if claimed == 0 {
            return Ok(0);
        }
        if self.validates_decompression && claimed < self.compression_threshold {
            return Err(JavaProtocolError::Decoding(format!(
                "Badly compressed packet - size of {claimed} is below server threshold of {}",
                self.compression_threshold
            )));
        }
        usize::try_from(claimed)
            .ok()
            .filter(|size| *size <= MAX_UNCOMPRESSED_SIZE)
            .ok_or_else(|| JavaProtocolError::Decoding(format!("Compressed packet claims {claimed} bytes")))
    }

    /// How many bytes the next packet has once it is decompressed, as far as it says so. `None` if a part of it is
    /// still to come. Whatever is wrong with it is an error in [`Self::decode`].
    pub fn next_packet_size(&self, buf: &[u8]) -> Option<usize> {
        let mut rest = buf;
        loop {
            let length = usize::try_from(read_varint(&mut rest).ok()?).ok()?;
            let mut frame = rest.get(..length)?;
            rest = &rest[length..];
            let decompressed = if self.is_compression_enabled() { read_varint(&mut frame).unwrap_or(0) } else { 0 };
            // Empty packets are skipped, so they must not hide what comes behind them
            if decompressed != 0 || !frame.is_empty() {
                return Some(length.max(usize::try_from(decompressed).unwrap_or(0)));
            }
        }
    }

    /// Decrypt incoming data in-place
    ///
    /// Call this on raw bytes received from the network before passing to decode.
    /// The cipher maintains state across calls for streaming decryption.
    pub fn decrypt_in_place(&mut self, data: &mut [u8]) {
        if let Some(decryptor) = &mut self.decryptor {
            decryptor.decrypt(data);
        }
    }
}

impl Default for PacketCodec {
    fn default() -> Self {
        Self::new()
    }
}

/// How many bytes the next packet takes with its length in front, once that is there
pub fn frame_size(buf: &[u8]) -> Result<Option<usize>> {
    Ok(frame_length(buf)?.map(|(prefix, length)| prefix + length))
}

/// How many packets are in the buffer as a whole, at most `most`, and no more once they have so many bytes
pub fn count_frames(mut buf: &[u8], most: usize, bytes: usize) -> usize {
    let (mut count, mut size) = (0, 0);
    while count < most && size < bytes {
        let Ok(Some((prefix, length))) = frame_length(buf) else { break };
        let Some(rest) = buf.get(prefix + length..) else { break };
        buf = rest;
        size += length;
        count += 1;
    }
    count
}

/// Take the next packet from the buffer, or nothing if a part of it is still to come
fn next_frame(buf: &mut BytesMut) -> Result<Option<BytesMut>> {
    let Some((prefix, length)) = frame_length(buf)?.filter(|(prefix, length)| buf.len() >= prefix + length) else {
        return Ok(None);
    };
    buf.advance(prefix);
    Ok(Some(buf.split_to(length)))
}

/// How many bytes the length takes, and the length
///
/// Ported from: org/geysermc/mcprotocollib/network/netty/PacketSizerCodec.java
fn frame_length(buf: &[u8]) -> Result<Option<(usize, usize)>> {
    let mut length = 0;
    for index in 0..MAX_LENGTH_SIZE {
        let Some(byte) = buf.get(index).copied() else {
            return Ok(None);
        };
        length |= usize::from(byte & 0x7F) << (7 * index);
        if byte & 0x80 == 0 {
            return Ok(Some((index + 1, length)));
        }
    }
    Err(JavaProtocolError::Decoding("The length of a packet is too long".to_string()))
}

/// A part of the buffer would keep all of it as long as the packet waits, so what isn't decompressed is copied, as
/// in Java
fn copy(data: &[u8]) -> Bytes {
    Bytes::copy_from_slice(data)
}

/// A packet as it came from the server. While it waits for its turn it can stay compressed, as a chunk needs several
/// times as much memory after that.
#[derive(Debug, Clone)]
pub enum ReceivedPacket {
    Whole(RawPacket),
    Compressed(CompressedPacket),
}

#[derive(Debug, Clone)]
pub struct CompressedPacket {
    data: Bytes,
    /// After decompression
    size: usize,
}

impl ReceivedPacket {
    /// How many bytes it has while it waits
    pub fn waiting_size(&self) -> usize {
        match self {
            Self::Whole(packet) => packet.data.len(),
            Self::Compressed(packet) => packet.data.len(),
        }
    }

    /// How many bytes it has once it is its turn
    pub fn decompressed_size(&self) -> usize {
        match self {
            Self::Whole(packet) => packet.data.len(),
            Self::Compressed(packet) => packet.size,
        }
    }

    pub fn decompress(self) -> Result<RawPacket> {
        match self {
            Self::Whole(packet) => Ok(packet),
            Self::Compressed(packet) => with_id(decompress(&packet.data, packet.size)?),
        }
    }
}

impl From<RawPacket> for ReceivedPacket {
    fn from(packet: RawPacket) -> Self {
        Self::Whole(packet)
    }
}

fn with_id(mut data: Bytes) -> Result<RawPacket> {
    let id = read_varint(&mut data)?;
    Ok(RawPacket::new(id, data))
}

/// The id of a compressed packet, or nothing if something is wrong with it
fn packet_id(compressed: &[u8]) -> Option<i32> {
    let start = inflate(compressed, varint_size(-1)).ok()?;
    read_varint(&mut start.as_slice()).ok()
}

/// Ported from: org/geysermc/mcprotocollib/network/compression/ZlibCompression.java
fn decompress(data: &[u8], size: usize) -> Result<Bytes> {
    // Never more than it claims, no matter how much is in it
    let data = inflate(data, size)
        .map_err(|e| JavaProtocolError::Decoding(format!("Failed to decompress packet: {e}")))?;
    if data.len() != size {
        return Err(JavaProtocolError::Decoding(format!(
            "Compressed packet claims {size} bytes, but has {}",
            data.len()
        )));
    }
    Ok(data.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packet_tells_its_size_before_it_is_decompressed() {
        let mut codec = PacketCodec::new();
        for (threshold, sizes) in [(-1, [10, 100_000]), (256, [10, 5_000_000])] {
            codec.enable_compression(threshold);
            for size in sizes {
                let frame = codec.encode(&RawPacket::new(1, vec![0; size].into())).unwrap();
                assert_eq!(codec.next_packet_size(&frame[..frame.len() - 1]), None);
                let told = codec.next_packet_size(&frame).unwrap();
                assert!((size + 1..size + 3).contains(&told), "{told} of {size}");
            }
        }
        assert_eq!(codec.next_packet_size(&[]), None);
        // An empty packet, one that is empty after decompression, and a large one behind them
        let large = codec.encode(&RawPacket::new(1, vec![0; 5_000_000].into())).unwrap();
        let hidden = [&[0, 1, 0][..], &large].concat();
        assert!(codec.next_packet_size(&hidden).unwrap() > 5_000_000);
        assert_eq!(codec.next_packet_size(&hidden[..3]), None);
        assert_eq!(codec.decode(&mut BytesMut::from(&hidden[..])).unwrap().unwrap().data.len(), 5_000_000);
    }

    #[test]
    fn whole_packets_are_counted_without_reading_them() {
        let buffer = [2, 5, 9, 1, 6, 3, 7, 8, 9, 4, 1];
        assert_eq!(count_frames(&buffer, 256, 1000), 3, "the last one isn't complete");
        assert_eq!(count_frames(&buffer, 2, 1000), 2);
        assert_eq!(count_frames(&buffer, 256, 3), 2, "the second one is the last below the limit");
        assert_eq!(count_frames(&buffer, 256, 0), 0, "the packet before them was large enough");
        assert_eq!(count_frames(&[], 256, 1000), 0);
        assert_eq!(count_frames(&[0x80], 256, 1000), 0);
        assert_eq!(count_frames(&[1, 6, 0xFF, 0xFF, 0xFF, 1], 256, 1000), 1, "what is broken is an error later");
    }

    #[test]
    fn a_packet_that_waits_compressed_is_the_same_later() {
        let mut codec = PacketCodec::new();
        codec.enable_compression(256);
        let text: Vec<u8> = (0..50_000u32).map(|at| (at / 7 % 251) as u8).collect();
        for (id, size, waits) in [(45, 50_000, true), (300, 50_000, true), (44, 50_000, false), (45, 300, false), (45, 10, false)] {
            let sent = RawPacket::new(id, text[..size].to_vec().into());
            // Another one comes behind it
            let mut buffer = BytesMut::from(&codec.encode(&sent).unwrap()[..]);
            buffer.extend_from_slice(&codec.encode(&RawPacket::new(1, Bytes::from_static(b"next"))).unwrap());
            let rule = |size: usize, id: &dyn Fn() -> Option<i32>| size > 4096 && matches!(id(), Some(45 | 300));
            let packet = codec.decode_unless(&mut buffer, rule).unwrap().unwrap();
            assert_eq!(matches!(packet, ReceivedPacket::Compressed(_)), waits, "{id} with {size}");
            assert!(packet.decompressed_size() >= size);
            assert!(!waits || packet.waiting_size() < size / 2);
            let read = packet.decompress().unwrap();
            assert_eq!((read.id, &read.data), (id, &sent.data));
            assert_eq!(codec.decode(&mut buffer).unwrap().unwrap().data, b"next"[..]);
        }
    }

    #[test]
    fn a_broken_packet_that_waits_is_an_error_later() {
        let mut codec = PacketCodec::new();
        codec.enable_compression(256);
        let good = codec.encode(&RawPacket::new(45, vec![7; 50_000].into())).unwrap();
        let mut broken = BytesMut::from(&good[..]);
        let last = broken.len() - 1;
        // The checksum
        broken[last] ^= 1;
        let packet = codec.decode_unless(&mut broken, |_, id| id() == Some(45)).unwrap().unwrap();
        assert!(matches!(packet, ReceivedPacket::Compressed(_)));
        assert!(packet.decompress().is_err());
        // Nobody can read the id of this one
        let mut broken = BytesMut::from(&good[..]);
        broken[6..12].fill(0xFF);
        assert!(codec.decode_unless(&mut broken, |_, id| id().is_some()).is_err());
    }

    #[test]
    fn a_waiting_packet_does_not_keep_the_buffer() {
        for (threshold, frame) in [(-1, &[2, 5, 9][..]), (256, &[3, 0, 5, 9])] {
            let mut codec = PacketCodec::new();
            codec.enable_compression(threshold);
            let mut buf = BytesMut::with_capacity(1024 * 1024);
            buf.put_slice(frame);
            buf.put_slice(frame);
            let first = codec.decode(&mut buf).unwrap().unwrap();
            assert_eq!((first.id, &first.data[..]), (5, &[9][..]));
            codec.decode(&mut buf).unwrap().unwrap();
            // Only whoever has all of it gets the place of the packets back
            assert!(buf.try_reclaim(1024 * 1024), "{first:?} still has a part of the buffer");
        }
    }

    #[test]
    fn frames_are_split_like_in_java() {
        let mut codec = PacketCodec::new();
        // An incomplete length, an incomplete packet, then an empty one that is skipped
        let mut buf = BytesMut::from(&[0x80][..]);
        assert!(codec.decode(&mut buf).unwrap().is_none());
        assert_eq!(frame_size(&buf).unwrap(), None);
        assert_eq!(frame_size(&[0x81, 1, 5]).unwrap(), Some(131));
        buf = BytesMut::from(&[0, 2, 5][..]);
        assert!(codec.decode(&mut buf).unwrap().is_none());
        buf.put_slice(&[9, 1, 6]);
        let packet = codec.decode(&mut buf).unwrap().unwrap();
        assert_eq!((packet.id, packet.data.as_ref()), (5, &[9][..]));
        assert_eq!(codec.decode(&mut buf).unwrap().unwrap().id, 6);
        assert!(codec.decode(&mut buf).unwrap().is_none());

        // A length of more than three bytes
        assert!(codec.decode(&mut BytesMut::from(&[0xFF, 0xFF, 0xFF, 1][..])).is_err());

        codec.enable_compression(256);
        // Negative and huge sizes are refused before memory is reserved for them
        for claimed in [-1, i32::MAX, MAX_UNCOMPRESSED_SIZE as i32 + 1] {
            let mut frame = BytesMut::new();
            write_varint(&mut frame, varint_size(claimed) as i32);
            write_varint(&mut frame, claimed);
            assert!(codec.decode(&mut frame).is_err());
        }
        let packet = codec.decode(&mut BytesMut::from(&[2, 0, 7][..])).unwrap().unwrap();
        assert_eq!((packet.id, packet.data.len()), (7, 0));
    }

    #[test]
    fn small_compressed_packets_are_only_refused_on_request() {
        let mut sender = PacketCodec::new();
        sender.enable_compression(4);
        let sent = sender.encode(&RawPacket::new(1, Bytes::from_static(b"1234"))).unwrap();
        for (threshold, validate, accepted) in [(6, false, true), (6, true, false), (5, true, true)] {
            let mut codec = PacketCodec::new().validate_decompression(validate);
            codec.enable_compression(threshold);
            let received = codec.decode(&mut BytesMut::from(&sent[..]));
            assert_eq!(received.is_ok(), accepted, "{threshold} {validate}");
        }
    }

    /// What `openssl enc -aes-128-cfb8` makes of it, with the secret as every key and IV
    #[test]
    fn encrypts_like_openssl() {
        const ENCRYPTED: [u8; 41] = [
            0x5a, 0xcb, 0x0b, 0x60, 0x9f, 0xbb, 0x5a, 0x0a, 0xa6, 0x98, 0xfe, 0xad, 0x89, 0x66,
            0x2c, 0xc2, 0x17, 0xd6, 0x84, 0xff, 0xac, 0x9c, 0xfd, 0x83, 0x93, 0x89, 0x67, 0x61,
            0x58, 0xea, 0xba, 0xee, 0xe3, 0x5b, 0x70, 0xa2, 0x4f, 0xaf, 0x0d, 0x45, 0x99,
        ];
        let packet = RawPacket::new(0, Bytes::from_iter(1..40));
        let mut codec = PacketCodec::new();
        let secret = *b"0123456789abcdef";
        let encryption = Encryption { in_key: secret, out_key: secret, in_iv: secret, out_iv: secret };
        codec.apply(&ConnectionSettings { encryption: Some(encryption), compression: None });
        let (first, second) = ENCRYPTED.split_at(17);
        assert_eq!(codec.encode(&packet).unwrap(), &ENCRYPTED[..]);

        // The state goes on from one read to the next, wherever that ends
        let mut data = BytesMut::new();
        for part in [first, second] {
            let start = data.len();
            data.put_slice(part);
            codec.decrypt_in_place(&mut data[start..]);
        }
        let decoded = codec.decode(&mut data).unwrap().unwrap();
        assert_eq!((decoded.id, decoded.data), (packet.id, packet.data));
    }

    /// The same with openssl again, but every direction has its own key and IV
    #[test]
    fn directions_have_their_own_keys() {
        const SENT: [u8; 41] = [
            0x2f, 0x4b, 0x3c, 0x38, 0xab, 0x06, 0x67, 0xbf, 0xba, 0x27, 0x8a, 0x05, 0x05, 0xc4,
            0xe8, 0x51, 0x81, 0x4e, 0xef, 0xc1, 0x13, 0x28, 0x1e, 0x45, 0xc7, 0x58, 0xa9, 0x1b,
            0x12, 0x61, 0x7d, 0x67, 0x37, 0x1e, 0x10, 0x6f, 0xe2, 0xf2, 0xb0, 0x57, 0xfb,
        ];
        const RECEIVED: [u8; 41] = [
            0x6e, 0xe7, 0x24, 0x53, 0x5b, 0xa2, 0x32, 0x7f, 0xd7, 0x14, 0x50, 0x2d, 0xfc, 0x46,
            0x51, 0x7c, 0x8a, 0x05, 0x76, 0xa6, 0xb2, 0xd8, 0xb7, 0xaf, 0xdc, 0xed, 0xbf, 0xe8,
            0xde, 0xc7, 0x03, 0xe3, 0x40, 0xe0, 0x18, 0x55, 0xde, 0xbc, 0x00, 0xe6, 0x70,
        ];
        let packet = RawPacket::new(0, Bytes::from_iter(1..40));
        let encryption = Encryption {
            in_key: *b"in key, 16 bytes",
            out_key: *b"out key of 16 by",
            in_iv: *b"in iv,  16 bytes",
            out_iv: *b"out iv, 16 bytes",
        };
        let mut codec = PacketCodec::new();
        codec.apply(&ConnectionSettings { encryption: Some(encryption), compression: None });
        assert_eq!(codec.encode(&packet).unwrap(), &SENT[..]);
        let mut data = BytesMut::from(&RECEIVED[..]);
        codec.decrypt_in_place(&mut data);
        let decoded = codec.decode(&mut data).unwrap().unwrap();
        assert_eq!((decoded.id, decoded.data), (packet.id, packet.data));
    }

    #[test]
    fn compression_round_trips_a_packet() {
        let mut codec = PacketCodec::new();
        codec.enable_compression(DEFAULT_COMPRESSION_THRESHOLD);

        let payload = vec![0xABu8; 1000]; // above the compression threshold
        let packet = RawPacket::new(7, Bytes::from(payload.clone()))
            .with_java_chat_command_diagnostic();

        let mut encoded = BytesMut::from(codec.encode(&packet).unwrap().as_ref());
        let decoded = codec.decode(&mut encoded).unwrap().expect("full packet available");

        assert_eq!(decoded.id, 7);
        assert_eq!(decoded.data.as_ref(), payload.as_slice());
        assert_eq!(
            decoded.diagnostic_kind(),
            crate::packet::OutboundDiagnosticKind::None,
            "local-only diagnostic metadata must not be encoded on the Java wire"
        );
    }

    #[test]
    fn compressed_decode_rejects_truncated_stream() {
        // A corrupted/truncated deflate stream that produces fewer bytes than the
        // declared uncompressed length must still be rejected (regression check -
        // capping the read at data_length must not weaken this existing check).
        let mut codec = PacketCodec::new();
        codec.enable_compression(0);

        let packet_id = 1i32; // single-byte varint
        let real_payload = vec![0x11u8; 50];
        let mut uncompressed = BytesMut::new();
        write_varint(&mut uncompressed, packet_id);
        uncompressed.put_slice(&real_payload);
        let data_length = uncompressed.len() as i32;

        let mut compressed = Vec::new();
        {
            let mut encoder =
                flate2::write::ZlibEncoder::new(&mut compressed, Compression::default());
            std::io::Write::write_all(&mut encoder, &uncompressed).unwrap();
            encoder.finish().unwrap();
        }
        // Truncate the compressed bytes so the stream can't actually produce data_length bytes.
        compressed.truncate(compressed.len() / 2);

        let mut frame = BytesMut::new();
        let inner_len = varint_size(data_length) + compressed.len();
        write_varint(&mut frame, inner_len as i32);
        write_varint(&mut frame, data_length);
        frame.extend_from_slice(&compressed);

        let err = codec.decode(&mut frame).unwrap_err();
        assert!(matches!(err, JavaProtocolError::Decoding(_)));
    }

    #[test]
    fn compressed_decode_caps_read_at_declared_length() {
        // Ported from: MCProtocolLib's ZlibCompression.inflate, commit 2d7dd648
        // ("Update decompression to match vanilla") - inflate must not read past the
        // declared uncompressed size, even if the compressed stream actually holds
        // more data than that. Without the .take(data_length) cap this session added,
        // decode_compressed would read the FULL 1000-byte payload via read_to_end()
        // before ever checking it against a smaller declared length - unbounded
        // allocation driven entirely by attacker-controlled compressed input.
        let mut codec = PacketCodec::new();
        codec.enable_compression(0);

        let packet_id = 1i32; // single-byte varint
        let real_payload = vec![0x22u8; 1000];
        let mut uncompressed = BytesMut::new();
        write_varint(&mut uncompressed, packet_id);
        uncompressed.put_slice(&real_payload);
        let real_uncompressed_len = uncompressed.len() as i32;

        let mut compressed = Vec::new();
        {
            let mut encoder =
                flate2::write::ZlibEncoder::new(&mut compressed, Compression::default());
            std::io::Write::write_all(&mut encoder, &uncompressed).unwrap();
            encoder.finish().unwrap();
        }

        // Declare a much smaller uncompressed size than the stream actually holds.
        let declared_data_length = 10i32;
        assert!(declared_data_length < real_uncompressed_len);

        let mut frame = BytesMut::new();
        let inner_len = varint_size(declared_data_length) + compressed.len();
        write_varint(&mut frame, inner_len as i32);
        write_varint(&mut frame, declared_data_length);
        frame.extend_from_slice(&compressed);

        let decoded = codec
            .decode(&mut frame)
            .unwrap()
            .expect("full packet available");

        // The read was capped at the declared length (packet_id varint + 9 payload
        // bytes = 10), not the real ~1000-byte uncompressed payload.
        assert_eq!(decoded.id, packet_id);
        let expected_payload_len = declared_data_length as usize - varint_size(packet_id);
        assert_eq!(decoded.data.len(), expected_payload_len);
        assert_eq!(decoded.data.as_ref(), &real_payload[..expected_payload_len]);
    }
}
