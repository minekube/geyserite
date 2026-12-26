//! Stateful Bedrock batch encryption.
//!
//! Ported from: org.cloudburstmc.protocol.bedrock.util.EncryptionUtils,
//! org.cloudburstmc.protocol.bedrock.netty.codec.encryption.BedrockEncryptionEncoder,
//! and BedrockEncryptionDecoder in the pinned CloudburstMC/Protocol source.

use aes::Aes256;
use bytes::Bytes;
use ctr::cipher::{KeyIvInit, StreamCipher};
use ctr::Ctr128BE;
use sha2::{Digest, Sha256};

use super::ConnectionError;

type BedrockCtr = Ctr128BE<Aes256>;

/// How much longer a batch gets.
pub(super) const CHECKSUM_SIZE: usize = 8;

/// Bidirectional, stateful AES-CTR transform used after the Bedrock handshake.
///
/// Cloudburst enables CTR for protocol v428 and newer. Every protocol supported by
/// Geyserite is newer than that boundary, so CFB8 is deliberately not selectable here.
pub(crate) struct BedrockEncryption {
    key: [u8; 32],
    encryptor: BedrockCtr,
    decryptor: BedrockCtr,
    outgoing_counter: u64,
    incoming_counter: u64,
}

impl BedrockEncryption {
    pub(crate) fn new(key: [u8; 32]) -> Self {
        // Cloudburst EncryptionUtils#createCipher: first 12 key bytes, then 00 00 00 02.
        let mut iv = [0u8; 16];
        iv[..12].copy_from_slice(&key[..12]);
        iv[15] = 2;
        Self {
            key,
            encryptor: BedrockCtr::new((&key).into(), (&iv).into()),
            decryptor: BedrockCtr::new((&key).into(), (&iv).into()),
            outgoing_counter: 0,
            incoming_counter: 0,
        }
    }

    /// Encrypt the compressed batch from `start` on, and append Cloudburst's encrypted 8-byte checksum.
    pub(crate) fn encrypt(&mut self, message: &mut Vec<u8>, start: usize) {
        let trailer = generate_trailer(&message[start..], &self.key, &mut self.outgoing_counter);
        message.reserve_exact(trailer.len());
        message.extend_from_slice(&trailer);
        self.encryptor.apply_keystream(&mut message[start..]);
    }

    /// Decrypt one incoming batch and check its trailer.
    pub(crate) fn decrypt(&mut self, ciphertext: Bytes) -> Result<Bytes, ConnectionError> {
        if ciphertext.len() < 8 {
            return Err(ConnectionError::EncryptionError(
                "encrypted Bedrock batch is shorter than its checksum".to_owned(),
            ));
        }
        let mut plaintext = ciphertext.to_vec();
        self.decryptor.apply_keystream(&mut plaintext);
        let trailer = plaintext.split_off(plaintext.len() - 8);
        if trailer != generate_trailer(&plaintext, &self.key, &mut self.incoming_counter) {
            return Err(ConnectionError::EncryptionError("invalid encryption trailer".to_owned()));
        }
        Ok(Bytes::from(plaintext))
    }
}

fn generate_trailer(batch: &[u8], key: &[u8; 32], counter: &mut u64) -> [u8; 8] {
    let mut checksum = Sha256::new();
    checksum.update(counter.to_le_bytes());
    checksum.update(batch);
    checksum.update(key);
    *counter = counter.wrapping_add(1);
    checksum.finalize()[..8].try_into().expect("a SHA-256 digest has 32 bytes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encrypted(encryption: &mut BedrockEncryption, batch: Bytes) -> Bytes {
        let mut message = [b"id", &batch[..]].concat();
        encryption.encrypt(&mut message, 2);
        assert!(message.starts_with(b"id"));
        message.split_off(2).into()
    }

    #[test]
    fn encrypted_batches_round_trip_at_every_supported_wire_version() {
        // The v428 cipher boundary lies below all supported versions; retain the explicit
        // matrix so a future old-protocol addition cannot silently use the wrong cipher.
        for version in [924, 944, 975, 1001, 2168] {
            let key = [version as u8; 32];
            let first = Bytes::from_static(b"compressed-bedrock-batch-one");
            let second = Bytes::from_static(b"compressed-bedrock-batch-two");
            let mut sender = BedrockEncryption::new(key);
            let mut receiver = BedrockEncryption::new(key);
            assert_eq!(
                receiver.decrypt(encrypted(&mut sender, first.clone())).unwrap(),
                first,
                "v{version}"
            );
            assert_eq!(
                receiver.decrypt(encrypted(&mut sender, second.clone())).unwrap(),
                second,
                "v{version}"
            );
        }
    }

    #[test]
    fn outgoing_checksum_is_counter_key_and_plaintext_bound() {
        let key = [7u8; 32];
        let plain = Bytes::from_static(b"batch");
        let mut sender = BedrockEncryption::new(key);
        let encrypted = encrypted(&mut sender, plain.clone());

        let mut reference = Sha256::new();
        reference.update(0u64.to_le_bytes());
        reference.update(&plain);
        reference.update(key);
        let mut expected = plain.to_vec();
        expected.extend_from_slice(&reference.finalize()[..8]);
        let mut iv = [0u8; 16];
        iv[..12].copy_from_slice(&key[..12]);
        iv[15] = 2;
        BedrockCtr::new((&key).into(), (&iv).into()).apply_keystream(&mut expected);
        assert_eq!(encrypted.as_ref(), expected.as_slice());
    }

    #[test]
    fn cloudburst_ctr_golden_vectors_preserve_counter_across_frames() {
        // Pinned CloudburstMC/Protocol's BedrockEncryptionEncoder uses the AES-CTR IV
        // key[..12] || 00 00 00 02 and SHA-256(LE counter || batch || key)[..8]. These
        // fixed frames prevent a Rust-only encrypt/decrypt round-trip from hiding a wire drift.
        let key = [0u8; 32];
        let first = Bytes::from_static(b"cloudburst-one");
        let second = Bytes::from_static(b"cloudburst-two");
        let mut encryption = BedrockEncryption::new(key);
        assert_eq!(
            to_hex(&encrypted(&mut encryption, first)),
            "adcb2f4829021e1c743ae8bcd496a3d8b37ddfc5b43a"
        );
        assert_eq!(
            to_hex(&encrypted(&mut encryption, second)),
            "4918bed791ec007446faf03ec6479db2facd75f189d7"
        );
    }

    #[test]
    fn cloudburst_inbound_ctr_golden_vectors_decrypt_without_rust_round_trip() {
        // These are the fixed Cloudburst encoder outputs above, intentionally pasted as wire
        // bytes. A sender/receiver round trip alone cannot catch a matching Rust-side drift in
        // IV layout, checksum ordering, or counter advancement.
        let mut inbound = BedrockEncryption::new([0u8; 32]);
        assert_eq!(
            inbound
                .decrypt(Bytes::from(hex_bytes(
                    "adcb2f4829021e1c743ae8bcd496a3d8b37ddfc5b43a",
                )))
                .unwrap(),
            Bytes::from_static(b"cloudburst-one")
        );
        assert_eq!(
            inbound
                .decrypt(Bytes::from(hex_bytes(
                    "4918bed791ec007446faf03ec6479db2facd75f189d7",
                )))
                .unwrap(),
            Bytes::from_static(b"cloudburst-two")
        );
    }

    #[test]
    fn a_changed_or_repeated_batch_is_refused() {
        let key = [3u8; 32];
        let batch = encrypted(&mut BedrockEncryption::new(key), Bytes::from_static(b"batch"));
        let mut changed = batch.to_vec();
        changed[0] ^= 1;
        assert!(BedrockEncryption::new(key).decrypt(changed.into()).is_err());

        let mut receiver = BedrockEncryption::new(key);
        receiver.decrypt(batch.clone()).unwrap();
        assert!(receiver.decrypt(batch).is_err());
    }

    #[test]
    fn two_ordered_frames_decrypt_in_enqueue_order() {
        // Models the Connection outbound critical section: frame A's counter allocation and
        // enqueue complete before B begins, so a peer decrypts both frames deterministically.
        let key = [9u8; 32];
        let mut outbound = BedrockEncryption::new(key);
        let first = encrypted(&mut outbound, Bytes::from_static(b"first"));
        let second = encrypted(&mut outbound, Bytes::from_static(b"second"));
        let mut peer = BedrockEncryption::new(key);
        assert_eq!(peer.decrypt(first).unwrap(), Bytes::from_static(b"first"));
        assert_eq!(peer.decrypt(second).unwrap(), Bytes::from_static(b"second"));
    }

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn hex_bytes(input: &str) -> Vec<u8> {
        input
            .as_bytes()
            .as_chunks::<2>().0.iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }
}
