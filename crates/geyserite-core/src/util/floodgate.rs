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
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        self.encrypt_with_nonce(plaintext, nonce)
    }

    fn encrypt_with_nonce(
        &self,
        plaintext: &[u8],
        nonce: [u8; 12],
    ) -> Result<String, FloodgateError> {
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

        let (subscribe_id, verify_code) = subscriber.unwrap_or((-1, "null"));
        let plaintext = [
            game_version,
            username,
            xuid,
            &device_os.to_string(),
            language,
            &input_mode.to_string(),
            &ui_profile.to_string(),
            &ip.to_string(),
            "null",
            "0",
            &subscribe_id.to_string(),
            verify_code,
        ]
        .join("\0");
        Ok(format!("{hostname}\0{}", self.encrypt(plaintext.as_bytes())?))
    }
}

/// Makes sure that a forwarded hostname has nothing in it that means something to the server
pub fn validate_java_handshake_hostname(hostname: &str) -> Result<(), FloodgateError> {
    if hostname.contains('\0') {
        return Err(FloodgateError::NulInjection);
    }
    if hostname.chars().any(char::is_control) {
        return Err(FloodgateError::ControlCharacter);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_long_name_or_a_missing_xuid_is_no_reason_to_refuse_a_player() {
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        let host = "h".repeat(300);
        let ip = "198.51.100.9".parse().unwrap();
        let hostname = cipher
            .hostname_suffix(&host, "1.21.10", "Flood gate", "", 1, "en_US", 1, 2, ip, Some((7, "code")))
            .unwrap();
        let (original, encrypted) = hostname.split_once('\0').unwrap();
        assert_eq!(original, host);
        assert_eq!(
            String::from_utf8(cipher.decrypt(encrypted).unwrap()).unwrap(),
            "1.21.10\0Flood gate\0\01\0en_US\02\01\0198.51.100.9\0null\00\07\0code",
        );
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
        for bad_len in [0, 15, 17, 23, 25, 31, 33] {
            assert!(FloodgateCipher::new(&vec![0; bad_len]).is_err());
        }
    }

    #[test]
    fn a_hostname_can_not_carry_somebody_elses_identity() {
        let check = validate_java_handshake_hostname;
        assert!(matches!(check("host\0^Floodgate^"), Err(FloodgateError::NulInjection)));
        assert!(matches!(check("bad\nhost"), Err(FloodgateError::ControlCharacter)));
        assert!(check(&"x".repeat(300)).is_ok());
    }
}
