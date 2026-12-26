//! Floodgate hostname authentication payloads for Java backends.
//!
//! Ported from: org/geysermc/geyser/session/GeyserSessionAdapter.java
//! Ported from: org/geysermc/floodgate/crypto/AesCipher.java
//! Ported from: org/geysermc/floodgate/crypto/AesKeyProducer.java
//! Ported from: org/geysermc/floodgate/crypto/Base64Topping.java
//! Ported from: org/geysermc/floodgate/crypto/FloodgateCipher.java
//! Ported from: org/geysermc/floodgate/util/BedrockData.java
//! Ported from: org/geysermc/floodgate/util/InvalidFormatException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSessionAdapter.java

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
        let iv = Nonce::from(nonce);
        let ciphertext = match &self.key {
            FloodgateKey::Aes128(key) => Aes128Gcm::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .encrypt(&iv, plaintext),
            FloodgateKey::Aes192(key) => AesGcm::<Aes192, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .encrypt(&iv, plaintext),
            FloodgateKey::Aes256(key) => AesGcm::<Aes256, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .encrypt(&iv, plaintext),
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
        let nonce = Nonce::try_from(nonce.as_slice()).map_err(|_| FloodgateError::Encryption)?;

        match &self.key {
            FloodgateKey::Aes128(key) => Aes128Gcm::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .decrypt(&nonce, ciphertext.as_ref()),
            FloodgateKey::Aes192(key) => AesGcm::<Aes192, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .decrypt(&nonce, ciphertext.as_ref()),
            FloodgateKey::Aes256(key) => AesGcm::<Aes256, U12>::new_from_slice(key)
                .map_err(|_| FloodgateError::InvalidKey)?
                .decrypt(&nonce, ciphertext.as_ref()),
        }
        .map_err(|_| FloodgateError::Encryption)
    }

    /// The name of the server with the encrypted `BedrockData` of the player behind it
    ///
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
            &ui_profile.to_string(),
            &input_mode.to_string(),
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

    /// What `BedrockData.toString` writes: the UI profile comes before the input mode
    const DATA: &str = "1.21.10\0Bedrock\x0042\x001\0en_US\x001\x002\x00198.51.100.9\0null\x000\0-1\0null";

    #[test]
    fn floodgate_and_gate_aes_key_sizes_round_trip() {
        // Generated with Gate's AES-GCM implementation and accepted by its ReadHostname() in
        // the overlay-backed cross-implementation test run during this change. Runtime nonces
        // remain OsRng-generated; this fixed nonce is only a wire-contract vector.
        const GATE_AES128_VECTOR: &str = "^Floodgate^>AQEBAQEBAQEBAQEB!3vAoSnJ8p6WElKFFj/Fb9P3jo53Vr1j4BjZFIK4hERrZ39cbSLZ5wN5rw2az2RtQD+/HY0xhrYbFl/PjSmAvSCvYvaJ8P98emo4=";
        // The longer keys as the crypto module of Bun encrypts with them
        for (key, expected) in [
            ([0x24; 24].as_slice(), "^Floodgate^>AQEBAQEBAQEBAQEB!7HENBMZH6oWOainccHHIrPUTbkMmRQwRcnP9AjoOekg1+jwt69JINqi+j89XuRnK2wjhfDtwTkJJAssmC4eYXDK7+E7EXsvRGVI="),
            ([0x24; 32].as_slice(), "^Floodgate^>AQEBAQEBAQEBAQEB!+NfURv/V3nTrKfjjPocHMu65FE7vvdJxYnI6hawsP5rg8mH+mTOX/ABtlXFBoEgvdMEZg8w1WC7dIl6lZTHnQKz2KWSR9fsAqiY="),
        ] {
            let cipher = FloodgateCipher::new(key).unwrap();
            assert_eq!(cipher.encrypt_with_nonce(DATA.as_bytes(), [1; 12]).unwrap(), expected);
            assert_eq!(cipher.decrypt(expected).unwrap(), DATA.as_bytes());
        }
        let cipher = FloodgateCipher::new(&[0x24; 16]).unwrap();
        assert_eq!(cipher.encrypt_with_nonce(DATA.as_bytes(), [1; 12]).unwrap(), GATE_AES128_VECTOR);
        assert_eq!(cipher.decrypt(GATE_AES128_VECTOR).unwrap(), DATA.as_bytes());
    }

    #[test]
    fn hostname_suffix_has_the_order_and_the_defaults_of_java() {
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
            "1.21.10\0Flood gate\0\x001\0en_US\x001\x002\x00198.51.100.9\0null\x000\x007\0code",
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
