//! Floodgate hostname authentication payloads for Java backends.
//!
//! Ported from: org/geysermc/geyser/session/GeyserSessionAdapter.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSessionAdapter.java
//! Cipher/data references: common/src/main/java/org/geysermc/floodgate/{crypto,util}/

use aes::{Aes192, Aes256};
use aes_gcm::{
    aead::{consts::U12, Aead},
    Aes128Gcm, AesGcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rand::{rngs::OsRng, RngCore};
use std::net::IpAddr;

/// `FloodgateCipher.HEADER`: identifier + (version 0 + magic 0x3e).
const HEADER: &str = "^Floodgate^>";

/// Maximum byte length accepted by the Java handshake hostname field.
pub const MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES: usize = 255;
const MAX_FLOODGATE_FIELD_BYTES: usize = 64;
const MAX_FLOODGATE_PLAINTEXT_BYTES: usize = 512;

/// Gate accepts the same AES key sizes as the JCE `SecretKeySpec` used by Floodgate.
#[derive(Clone)]
enum FloodgateKey {
    Aes128([u8; 16]),
    Aes192([u8; 24]),
    Aes256([u8; 32]),
}

#[derive(Debug, thiserror::Error)]
pub enum FloodgateError {
    #[error("Floodgate key must be 16, 24, or 32 bytes")]
    InvalidKey,
    #[error("Floodgate hostname or field contains NUL")]
    NulInjection,
    #[error("Floodgate hostname or field contains a control character")]
    ControlCharacter,
    #[error("Floodgate data is missing required identity fields")]
    MissingFields,
    #[error("Floodgate handshake data exceeds its size limit")]
    PayloadTooLarge,
    #[error("Floodgate encryption failed")]
    Encryption,
}

/// A raw Floodgate AES key. It is intentionally opaque and has no `Debug` implementation.
#[derive(Clone)]
pub struct FloodgateCipher {
    key: FloodgateKey,
}

impl FloodgateCipher {
    pub fn new(key: &[u8]) -> Result<Self, FloodgateError> {
        let key = match key.len() {
            16 => FloodgateKey::Aes128(key.try_into().map_err(|_| FloodgateError::InvalidKey)?),
            24 => FloodgateKey::Aes192(key.try_into().map_err(|_| FloodgateError::InvalidKey)?),
            32 => FloodgateKey::Aes256(key.try_into().map_err(|_| FloodgateError::InvalidKey)?),
            _ => return Err(FloodgateError::InvalidKey),
        };
        Ok(Self { key })
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> Result<String, FloodgateError> {
        if plaintext.len() > MAX_FLOODGATE_PLAINTEXT_BYTES {
            return Err(FloodgateError::PayloadTooLarge);
        }
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        self.encrypt_with_nonce(plaintext, nonce)
    }

    fn encrypt_with_nonce(
        &self,
        plaintext: &[u8],
        nonce: [u8; 12],
    ) -> Result<String, FloodgateError> {
        if plaintext.len() > MAX_FLOODGATE_PLAINTEXT_BYTES {
            return Err(FloodgateError::PayloadTooLarge);
        }
        let ciphertext = match &self.key {
            FloodgateKey::Aes128(key) => Aes128Gcm::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .encrypt(Nonce::from_slice(&nonce), plaintext),
            FloodgateKey::Aes192(key) => AesGcm::<Aes192, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .encrypt(Nonce::from_slice(&nonce), plaintext),
            FloodgateKey::Aes256(key) => AesGcm::<Aes256, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .encrypt(Nonce::from_slice(&nonce), plaintext),
        }
        .map_err(|_| FloodgateError::Encryption)?;

        Ok(format!(
            "{HEADER}{}!{}",
            STANDARD.encode(nonce),
            STANDARD.encode(ciphertext)
        ))
    }

    pub fn decrypt(&self, payload: &str) -> Result<Vec<u8>, FloodgateError> {
        let data = payload
            .strip_prefix(HEADER)
            .ok_or(FloodgateError::Encryption)?;
        let (nonce, ciphertext) = data.split_once('!').ok_or(FloodgateError::Encryption)?;
        let nonce = STANDARD.decode(nonce).map_err(|_| FloodgateError::Encryption)?;
        let ciphertext = STANDARD
            .decode(ciphertext)
            .map_err(|_| FloodgateError::Encryption)?;
        let nonce: [u8; 12] = nonce.try_into().map_err(|_| FloodgateError::Encryption)?;

        match &self.key {
            FloodgateKey::Aes128(key) => Aes128Gcm::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref()),
            FloodgateKey::Aes192(key) => AesGcm::<Aes192, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref()),
            FloodgateKey::Aes256(key) => AesGcm::<Aes256, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref()),
        }
        .map_err(|_| FloodgateError::Encryption)
    }

    /// Build the exact pinned Java `BedrockData.of(...).toString()` suffix without logging
    /// identity input.
    ///
    /// `GeyserSessionAdapter` supplies these same arguments. The pinned Java
    /// `BedrockData#of` constructor passes `inputMode` to the `uiProfile` field and `uiProfile`
    /// to the `inputMode` field; `toString()` then writes those stored fields in that order.
    /// This looks inverted but is the actual Java wire output. Gate's current `ReadBedrockData`
    /// decoder treats fields five and six as UI profile and input mode respectively, so it will
    /// observe the same swapped semantics until Gate changes its decoder.
    /// The last two fields let Floodgate subscribe to the skins we upload, and are `-1` and
    /// `null` without `subscriber`. No linked player is known here, which is `null` and `0`.
    #[allow(clippy::too_many_arguments)]
    pub fn hostname_suffix(
        &self,
        hostname: &str,
        game_version: &str,
        username: &str,
        xuid: &str,
        device_os: i32,
        language: &str,
        ui_profile: i32,
        input_mode: i32,
        ip: IpAddr,
        subscriber: Option<(i64, &str)>,
    ) -> Result<String, FloodgateError> {
        let supplied_fields = [hostname, game_version, username, xuid, language];
        if supplied_fields.iter().any(|field| field.contains('\0')) {
            return Err(FloodgateError::NulInjection);
        }
        if supplied_fields
            .iter()
            .any(|field| field.chars().any(char::is_control))
        {
            return Err(FloodgateError::ControlCharacter);
        }
        if supplied_fields.iter().any(|field| field.is_empty()) || xuid.parse::<i64>().is_err() {
            return Err(FloodgateError::MissingFields);
        }
        if hostname.len() > MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES
            || supplied_fields[1..]
                .iter()
                .any(|field| field.len() > MAX_FLOODGATE_FIELD_BYTES)
        {
            return Err(FloodgateError::PayloadTooLarge);
        }

        let (subscribe_id, verify_code) = subscriber.unwrap_or((-1, "null"));
        let fixed_fields = [
            device_os.to_string(),
            input_mode.to_string(),
            ui_profile.to_string(),
            ip.to_string(),
            "null".to_owned(),
            "0".to_owned(),
            subscribe_id.to_string(),
            verify_code.to_owned(),
        ];
        let plaintext_len = [game_version, username, xuid, language]
            .into_iter()
            .chain(fixed_fields.iter().map(String::as_str))
            .try_fold(11usize, |total, field| total.checked_add(field.len()))
            .ok_or(FloodgateError::PayloadTooLarge)?;
        if plaintext_len > MAX_FLOODGATE_PLAINTEXT_BYTES {
            return Err(FloodgateError::PayloadTooLarge);
        }
        // Bound the final Java hostname before creating plaintext or ciphertext buffers.
        let ciphertext_len = plaintext_len
            .checked_add(16)
            .ok_or(FloodgateError::PayloadTooLarge)?;
        let encoded_ciphertext_len = base64_len(ciphertext_len)?;
        let encrypted_len = HEADER
            .len()
            .checked_add(base64_len(12)?)
            .and_then(|len| len.checked_add(1))
            .and_then(|len| len.checked_add(encoded_ciphertext_len))
            .ok_or(FloodgateError::PayloadTooLarge)?;
        let hostname_len = hostname
            .len()
            .checked_add(1)
            .and_then(|len| len.checked_add(encrypted_len))
            .ok_or(FloodgateError::PayloadTooLarge)?;
        if hostname_len > MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES {
            return Err(FloodgateError::PayloadTooLarge);
        }
        let fields = [
            game_version,
            username,
            xuid,
            &fixed_fields[0],
            language,
            &fixed_fields[1],
            &fixed_fields[2],
            &fixed_fields[3],
            &fixed_fields[4],
            &fixed_fields[5],
            &fixed_fields[6],
            &fixed_fields[7],
        ];
        let mut plaintext = String::with_capacity(plaintext_len);
        for (index, field) in fields.iter().enumerate() {
            if index != 0 {
                plaintext.push('\0');
            }
            plaintext.push_str(field);
        }
        Ok(format!("{hostname}\0{}", self.encrypt(plaintext.as_bytes())?))
    }
}

/// Validate a forwarded hostname before writing Java's signed string length field.
pub fn validate_java_handshake_hostname(hostname: &str) -> Result<(), FloodgateError> {
    if hostname.contains('\0') {
        return Err(FloodgateError::NulInjection);
    }
    if hostname.chars().any(char::is_control) {
        return Err(FloodgateError::ControlCharacter);
    }
    if hostname.len() > MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES
        || i32::try_from(hostname.len()).is_err()
    {
        return Err(FloodgateError::PayloadTooLarge);
    }
    Ok(())
}

/// Validate the complete Floodgate Java handshake hostname. Floodgate's wire
/// format deliberately contains one separator between the ordinary forwarded
/// hostname and an encrypted suffix; generic Java hostnames must never contain
/// that separator.
pub fn validate_floodgate_java_handshake_hostname(hostname: &str) -> Result<(), FloodgateError> {
    let (forwarded, encrypted) = hostname.split_once('\0').ok_or(FloodgateError::NulInjection)?;
    if forwarded.is_empty() || encrypted.is_empty() || encrypted.contains('\0') {
        return Err(FloodgateError::NulInjection);
    }
    if forwarded.chars().any(char::is_control) || encrypted.chars().any(char::is_control) {
        return Err(FloodgateError::ControlCharacter);
    }
    if hostname.len() > MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES
        || i32::try_from(hostname.len()).is_err()
    {
        return Err(FloodgateError::PayloadTooLarge);
    }
    Ok(())
}

/// Match GeyserSession#authenticate: Java usernames cannot contain spaces, but
/// the Floodgate BedrockData payload must keep the original gamertag.
pub fn java_login_username(gamertag: &str) -> String {
    gamertag.replace(' ', "_")
}

fn base64_len(input_len: usize) -> Result<usize, FloodgateError> {
    input_len
        .checked_add(2)
        .and_then(|len| len.checked_div(3))
        .and_then(|groups| groups.checked_mul(4))
        .ok_or(FloodgateError::PayloadTooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::{Bytes, BytesMut};
    use geyserite_protocol_java::packets::login::ServerboundLoginHelloPacket;
    use geyserite_protocol_java::registry::MinecraftPacket;
    use uuid::Uuid;

    // Golden emitted by the pinned Java BedrockData.of(...).toString() path:
    // its constructor swaps UI profile and input mode before toString() serializes fields.
    const DATA: &str = "1.21.10\0Bedrock\042\01\0en_US\02\01\0198.51.100.9\0null\00\0-1\0null";

    #[test]
    fn floodgate_and_gate_aes_key_sizes_round_trip() {
        // Generated with Gate's AES-GCM implementation and accepted by its ReadHostname() in
        // the overlay-backed cross-implementation test run during this change. Runtime nonces
        // remain OsRng-generated; this fixed nonce is only a wire-contract vector.
        const GATE_AES128_VECTOR: &str = "^Floodgate^>AQEBAQEBAQEBAQEB!3vAoSnJ8p6WElKFFj/Fb9P3jo53Vr1j4BjZFIK4hERrZ39cbSLZ5wN5rw2az2RtQD+/HY0xhrYbFl/PjSmAvSCvYvaJ8P98emo4=";
        for key in [[0x24; 16].as_slice(), [0x24; 24].as_slice(), [0x24; 32].as_slice()] {
            let cipher = FloodgateCipher::new(key).unwrap();
            let encrypted = cipher.encrypt_with_nonce(DATA.as_bytes(), [1; 12]).unwrap();
            assert!(encrypted.starts_with(HEADER));
            assert_eq!(cipher.decrypt(&encrypted).unwrap(), DATA.as_bytes());
        }
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        // Gate's pre-existing cipher vector used its old, manually ordered fixture. Keep it as
        // an AES interoperability vector; BedrockData ordering is covered by the Java golden
        // above and must not be "fixed" to fit Gate's decoder.
        const GATE_VECTOR_DATA: &str = "1.21.10\0Bedrock\042\01\0en_US\01\02\0198.51.100.9\0null\00\0-1\0null";
        assert_eq!(cipher.encrypt_with_nonce(GATE_VECTOR_DATA.as_bytes(), [1; 12]).unwrap(), GATE_AES128_VECTOR);
        assert_eq!(cipher.decrypt(GATE_AES128_VECTOR).unwrap(), GATE_VECTOR_DATA.as_bytes());
    }

    #[test]
    fn hostname_suffix_has_pinned_java_bedrock_data_order_and_defaults() {
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        let hostname = cipher
            .hostname_suffix(
                "gate.loopback",
                "1.21.10",
                "Bedrock",
                "42",
                1,
                "en_US",
                1,
                2,
                "198.51.100.9".parse().unwrap(),
                None,
            )
            .unwrap();
        let (original, encrypted) = hostname.split_once('\0').unwrap();
        assert_eq!(original, "gate.loopback");
        assert_eq!(
            String::from_utf8(cipher.decrypt(encrypted).unwrap()).unwrap(),
            DATA,
        );
    }

    #[test]
    fn floodgate_login_hello_sanitizes_spaces_without_changing_encrypted_gamertag() {
        // GeyserSession#authenticate replaces spaces only for MinecraftProtocol's
        // Java LoginHello; GeyserSessionAdapter supplies the original gamertag to
        // BedrockData.of before Floodgate encrypts it.
        let gamertag = "Flood gate";
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        let hostname = cipher
            .hostname_suffix(
                "gate.loopback",
                "1.21.10",
                gamertag,
                "42",
                1,
                "en_US",
                1,
                2,
                "198.51.100.9".parse().unwrap(),
                None,
            )
            .unwrap();
        let (_, encrypted) = hostname.split_once('\0').unwrap();
        assert_eq!(
            String::from_utf8(cipher.decrypt(encrypted).unwrap()).unwrap(),
            "1.21.10\0Flood gate\042\01\0en_US\02\01\0198.51.100.9\0null\00\0-1\0null",
        );

        let mut encoded = BytesMut::new();
        ServerboundLoginHelloPacket::new(java_login_username(gamertag), Uuid::nil())
            .encode(&mut encoded);
        let mut encoded = Bytes::from(encoded.freeze());
        assert_eq!(
            ServerboundLoginHelloPacket::deserialize(&mut encoded)
                .unwrap()
                .username,
            "Flood_gate",
        );
    }

    #[test]
    fn completed_floodgate_hostname_uses_only_the_floodgate_validation_path() {
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        let hostname = cipher
            .hostname_suffix(
                "gate.loopback",
                "1.21.10",
                "Bedrock",
                "42",
                1,
                "en_US",
                1,
                2,
                "198.51.100.9".parse().unwrap(),
                None,
            )
            .unwrap();

        // This is the exact completed value passed to ClientIntentionPacket:
        // generic forwarding rejects its required separator, but Floodgate mode
        // accepts exactly that one separator and the final bounded payload.
        assert!(matches!(
            validate_java_handshake_hostname(&hostname),
            Err(FloodgateError::NulInjection)
        ));
        assert!(validate_floodgate_java_handshake_hostname(&hostname).is_ok());

        let (forwarded, encrypted) = hostname.split_once('\0').unwrap();
        assert!(matches!(
            validate_floodgate_java_handshake_hostname(&format!(
                "{forwarded}\0{encrypted}\0injected"
            )),
            Err(FloodgateError::NulInjection)
        ));
        assert!(matches!(
            validate_floodgate_java_handshake_hostname(&format!("bad\nhost\0{encrypted}")),
            Err(FloodgateError::ControlCharacter)
        ));
    }

    #[test]
    fn rejects_tampering_bad_keys_and_identity_injection_without_echoing_data() {
        let cipher = FloodgateCipher::new(&[1; 16]).unwrap();
        let encrypted = cipher.encrypt(b"payload").unwrap();
        assert!(FloodgateCipher::new(&[2; 16]).unwrap().decrypt(&encrypted).is_err());
        let mut tampered = encrypted.into_bytes();
        let last = tampered.last_mut().unwrap();
        *last = if *last == b'A' { b'B' } else { b'A' };
        assert!(cipher.decrypt(std::str::from_utf8(&tampered).unwrap()).is_err());

        let sentinel = "not-for-logs\0bad";
        let error = cipher
            .hostname_suffix(
                sentinel,
                "v",
                "u",
                "42",
                1,
                "en",
                1,
                1,
                "127.0.0.1".parse().unwrap(),
                None,
            )
            .unwrap_err();
        assert!(matches!(error, FloodgateError::NulInjection));
        assert!(!error.to_string().contains("not-for-logs"));
        for (hostname, version, username, xuid, language) in [
            ("", "v", "u", "42", "en"),
            ("gate", "", "u", "42", "en"),
            ("gate", "v", "", "42", "en"),
            ("gate", "v", "u", "", "en"),
            ("gate", "v", "u", "not-a-number", "en"),
            ("gate", "v", "u", "42", ""),
        ] {
            assert!(matches!(
                cipher.hostname_suffix(
                    hostname,
                    version,
                    username,
                    xuid,
                    1,
                    language,
                    1,
                    1,
                    "127.0.0.1".parse().unwrap(),
                    None,
                ),
                Err(FloodgateError::MissingFields)
            ));
        }
        for bad_len in [0, 15, 17, 23, 25, 31, 33] {
            assert!(FloodgateCipher::new(&vec![0; bad_len]).is_err());
        }
    }

    #[test]
    fn rejects_oversized_fields_plaintext_and_java_hostname_without_echoing_them() {
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        let oversized = "x".repeat(MAX_FLOODGATE_FIELD_BYTES + 1);
        let error = cipher
            .hostname_suffix(
                "gate.loopback",
                &oversized,
                "Bedrock",
                "42",
                1,
                "en_US",
                1,
                2,
                "198.51.100.9".parse().unwrap(),
                None,
            )
            .unwrap_err();
        assert!(matches!(error, FloodgateError::PayloadTooLarge));
        assert!(!error.to_string().contains(&oversized));
        assert!(matches!(
            validate_java_handshake_hostname(&"x".repeat(MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES + 1)),
            Err(FloodgateError::PayloadTooLarge)
        ));
        assert!(matches!(
            cipher.hostname_suffix(
                &"h".repeat(MAX_JAVA_HANDSHAKE_HOSTNAME_BYTES),
                "1.21.10",
                "Bedrock",
                "42",
                1,
                "en_US",
                1,
                2,
                "198.51.100.9".parse().unwrap(),
                None,
            ),
            Err(FloodgateError::PayloadTooLarge)
        ));
        assert!(matches!(
            cipher.encrypt(&vec![0; MAX_FLOODGATE_PLAINTEXT_BYTES + 1]),
            Err(FloodgateError::PayloadTooLarge)
        ));
    }
}
