//! The keys of an encrypted connection to a Java server
//!
//! Server and client exchange X25519 keys and derive everything else from the shared secret.
//! Peer A is the server, whose name is the server id, and peer B is the client.
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/network/crypt/HKDF.java
//! - org/geysermc/mcprotocollib/network/crypt/IVPair.java
//! - org/geysermc/mcprotocollib/network/crypt/PublicPeerInfo.java
//! - org/geysermc/mcprotocollib/network/crypt/SessionCommonInfo.java
//! - org/geysermc/mcprotocollib/network/crypt/SessionKeyExchange.java
//! - org/geysermc/mcprotocollib/network/crypt/SessionKeys.java

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use rand::{rngs::OsRng, RngCore};
use sha2::Sha256;
use x25519_dalek::{x25519, X25519_BASEPOINT_BYTES};

use crate::error::{JavaProtocolError, Result};
use crate::packets::login::X25519Key;

type HmacSha256 = Hmac<Sha256>;

/// What server and client agree on before they have keys
#[derive(Debug, Clone, Copy)]
pub struct SessionCommonInfo {
    pub protocol_version: i32,
    pub salt: i64,
    pub authentication_requested: bool,
}

#[derive(Debug, Clone)]
pub struct PublicPeerInfo {
    pub public_key: [u8; 32],
    pub name: String,
}

/// The side of the client in the exchange
pub struct SessionKeyExchange {
    common_info: SessionCommonInfo,
    name: String,
    private_key: [u8; 32],
}

impl SessionKeyExchange {
    /// The end of the salt, the one of the server is in front of it
    const SALT: [i64; 3] = [
        3195254534265565831,
        8302438179253405948,
        6794457759077931664,
    ];

    pub fn new(name: String, common_info: SessionCommonInfo) -> Self {
        let mut private_key = [0; 32];
        OsRng.fill_bytes(&mut private_key);
        Self { common_info, name, private_key }
    }

    pub fn create_session_keys(&self, server: PublicPeerInfo) -> Result<SessionKeys> {
        let client = PublicPeerInfo {
            public_key: x25519(self.private_key, X25519_BASEPOINT_BYTES),
            name: self.name.clone(),
        };
        let shared_secret = x25519(self.private_key, server.public_key);
        if shared_secret == [0; 32] {
            return Err(JavaProtocolError::Encryption("The server key has a small order".to_string()));
        }
        Ok(SessionKeys::new(self.common_info, server, client, &shared_secret))
    }
}

pub struct SessionKeys {
    common_info: SessionCommonInfo,
    server: PublicPeerInfo,
    client: PublicPeerInfo,
    server_to_client: [u8; 16],
    client_to_server: [u8; 16],
    auth_signature: [u8; 32],
    integrity_signature: [u8; 32],
}

impl SessionKeys {
    fn new(
        common_info: SessionCommonInfo,
        server: PublicPeerInfo,
        client: PublicPeerInfo,
        shared_secret: &[u8; 32],
    ) -> Self {
        let mut salt = common_info.salt.to_be_bytes().to_vec();
        salt.extend(SessionKeyExchange::SALT.iter().flat_map(|part| part.to_be_bytes()));
        let hkdf = Hkdf::<Sha256>::new(Some(&salt), shared_secret);

        let peers = format!("a={};b={}", server.name, client.name);
        let connection = format!("{peers};protocol={}", common_info.protocol_version);
        fn key<const LENGTH: usize>(hkdf: &Hkdf<Sha256>, info: String) -> [u8; LENGTH] {
            let mut key = [0; LENGTH];
            hkdf.expand(info.as_bytes(), &mut key).expect("the length of a key is allowed");
            key
        }
        Self {
            server_to_client: key(&hkdf, format!("a_to_b;{connection}")),
            client_to_server: key(&hkdf, format!("b_to_a;{connection}")),
            auth_signature: key(&hkdf, format!("authenticate;{peers}")),
            integrity_signature: key(&hkdf, format!("verify;{peers}")),
            common_info,
            server,
            client,
        }
    }

    pub fn client_key(&self) -> [u8; 32] {
        self.client.public_key
    }

    /// The server id for the session server, which confirms both keys
    pub fn keys_authentication_digest(&self) -> String {
        let digest = hmac(
            &self.auth_signature,
            &[
                &X25519Key::encode(&self.server.public_key),
                b"+",
                &X25519Key::encode(&self.client.public_key),
            ],
        );
        base32(&digest[..25])
    }

    /// The signature that proves the keys to the server
    pub fn integrity_digest(&self) -> [u8; 32] {
        let authentication = if self.common_info.authentication_requested { 1 } else { 2 };
        hmac(
            &self.integrity_signature,
            &[
                // Java writes the protocol version into a buffer that it never flips, so nothing
                // of it gets into the digest
                b"+",
                &self.common_info.salt.to_be_bytes(),
                b"+",
                &[authentication],
                b"+",
                self.server.name.as_bytes(),
                b"+",
                &X25519Key::encode(&self.server.public_key),
                b"+",
                self.client.name.as_bytes(),
                b"+",
                &X25519Key::encode(&self.client.public_key),
            ],
        )
    }

    /// The ciphers of the client, which start with vectors from the signature
    pub fn encryption(&self) -> Encryption {
        let mut random = JavaRandom::new(java_hash_code(&self.integrity_digest()).into());
        let in_iv = random.next_bytes();
        let out_iv = random.next_bytes();
        Encryption {
            in_key: self.server_to_client,
            out_key: self.client_to_server,
            in_iv,
            out_iv,
        }
    }
}

/// AES-128 keys and initialization vectors for both directions
#[derive(Clone, PartialEq, Eq)]
pub struct Encryption {
    pub in_key: [u8; 16],
    pub out_key: [u8; 16],
    pub in_iv: [u8; 16],
    pub out_iv: [u8; 16],
}

impl std::fmt::Debug for Encryption {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Encryption(redacted)")
    }
}

/// What a connection uses after a packet with `ConnectionOptions`
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionSettings {
    pub encryption: Option<Encryption>,
    /// The new threshold, a negative one turns the compression off
    pub compression: Option<i32>,
}

fn hmac(key: &[u8; 32], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC takes keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// Base32 with the alphabet that keeps the order. 25 bytes need no padding.
fn base32(data: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";
    debug_assert_eq!(data.len() % 5, 0);
    data.chunks(5)
        .flat_map(|chunk| {
            let bits = chunk.iter().fold(0u64, |bits, byte| bits << 8 | u64::from(*byte));
            (0..8).rev().map(move |index| char::from(ALPHABET[(bits >> (5 * index) & 31) as usize]))
        })
        .collect()
}

/// `Arrays.hashCode(byte[])`
fn java_hash_code(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1, |hash: i32, byte| {
        hash.wrapping_mul(31).wrapping_add(i32::from(*byte as i8))
    })
}

/// `java.util.Random`
struct JavaRandom(i64);

impl JavaRandom {
    const MULTIPLIER: i64 = 0x5DEECE66D;
    const MASK: i64 = (1 << 48) - 1;

    fn new(seed: i64) -> Self {
        Self((seed ^ Self::MULTIPLIER) & Self::MASK)
    }

    fn next_int(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(0xB) & Self::MASK;
        (self.0 >> 16) as i32
    }

    fn next_bytes(&mut self) -> [u8; 16] {
        let mut bytes = [0; 16];
        for part in bytes.chunks_mut(4) {
            part.copy_from_slice(&self.next_int().to_le_bytes());
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::PacketCodec;
    use crate::packet::RawPacket;
    use bytes::{Bytes, BytesMut};

    fn hex<const LENGTH: usize>(text: &str) -> [u8; LENGTH] {
        let byte = |at: usize| u8::from_str_radix(&text[at..at + 2], 16).unwrap();
        assert_eq!(text.len(), 2 * LENGTH);
        std::array::from_fn(|index| byte(2 * index))
    }

    fn exchange(name: &str, version: i32, salt: i64, auth: bool, key: [u8; 32]) -> SessionKeyExchange {
        SessionKeyExchange {
            common_info: SessionCommonInfo {
                protocol_version: version,
                salt,
                authentication_requested: auth,
            },
            name: name.to_string(),
            private_key: key,
        }
    }

    /// `tools/java-wire-vectors/CryptVectors.java` ran the same exchanges with the Java classes
    #[test]
    fn keys_are_those_of_java() {
        for line in include_str!("../tests/data/java_crypt_26.4.1.txt").lines() {
            let fields: Vec<_> = line.split(' ').collect();
            let [server_name, name, version, salt, auth, private_key, server_key, client_key, signature, server_id, in_iv, out_iv, in_key, out_key, sent, received] =
                fields[..]
            else {
                panic!("{line}");
            };
            let exchange = exchange(
                name,
                version.parse().unwrap(),
                salt.parse().unwrap(),
                auth.parse().unwrap(),
                hex(private_key),
            );
            let keys = exchange
                .create_session_keys(PublicPeerInfo {
                    public_key: hex(server_key),
                    name: server_name[1..].to_string(),
                })
                .unwrap();
            assert_eq!(keys.client_key(), hex(client_key));
            assert_eq!(keys.integrity_digest(), hex(signature));
            assert_eq!(keys.keys_authentication_digest(), server_id);
            let encryption = keys.encryption();
            assert_eq!(encryption.in_iv, hex(in_iv));
            assert_eq!(encryption.out_iv, hex(out_iv));
            assert_eq!(encryption.in_key, hex(in_key));
            assert_eq!(encryption.out_key, hex(out_key));

            let text = b"The quick brown fox jumps over 1";
            let settings = ConnectionSettings { encryption: Some(encryption), compression: None };
            let mut codec = PacketCodec::new();
            codec.apply(&settings);
            let mut bytes = *text;
            codec.decrypt_in_place(&mut bytes);
            assert_eq!(bytes, hex(received));
            let expected: [u8; 32] = hex(sent);
            let mut java = PacketCodec::new();
            java.apply(&ConnectionSettings {
                encryption: settings.encryption.map(|keys| keys.of_the_server()),
                compression: None,
            });
            let mut bytes = expected;
            java.decrypt_in_place(&mut bytes);
            assert_eq!(&bytes, text);
        }
    }

    impl Encryption {
        fn of_the_server(self) -> Self {
            Self {
                in_key: self.out_key,
                out_key: self.in_key,
                in_iv: self.out_iv,
                out_iv: self.in_iv,
            }
        }
    }

    #[test]
    fn a_key_without_a_secret_is_refused() {
        let exchange = SessionKeyExchange::new(
            "a".to_string(),
            SessionCommonInfo { protocol_version: 779, salt: 1, authentication_requested: false },
        );
        let server = PublicPeerInfo { public_key: [0; 32], name: String::new() };
        assert!(exchange.create_session_keys(server).is_err());
    }

    /// The answer to the options still goes out as before, the packet after it does not
    #[test]
    fn settings_start_after_the_packet() {
        let key = |byte| [byte; 16];
        let client = Encryption { in_key: key(1), out_key: key(2), in_iv: key(3), out_iv: key(4) };
        let server = ConnectionSettings {
            encryption: Some(client.clone().of_the_server()),
            compression: Some(0),
        };
        let settings = ConnectionSettings { encryption: Some(client), compression: Some(0) };

        let mut sender = PacketCodec::new();
        let answer = RawPacket::new(5, Bytes::new()).with_settings_after(settings);
        assert_eq!(sender.encode(&answer).unwrap(), [1, 5][..]);
        let encrypted = sender.encode(&RawPacket::new(6, Bytes::from_static(&[7; 9]))).unwrap();

        let mut receiver = PacketCodec::new();
        receiver.apply(&server);
        let mut bytes = BytesMut::from(&encrypted[..]);
        receiver.decrypt_in_place(&mut bytes);
        let packet = receiver.decode(&mut bytes).unwrap().unwrap();
        assert_eq!((packet.id, &packet.data[..]), (6, &[7; 9][..]));
    }
}
