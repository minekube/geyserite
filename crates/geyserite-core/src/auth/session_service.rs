//! Proves to a Java server in online mode who the player is
//!
//! Ported from: org/geysermc/mcprotocollib/auth/SessionService.java
//! Ported from: org/geysermc/mcprotocollib/protocol/packet/login/serverbound/ServerboundKeyPacket.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/auth/SessionService.java

use std::time::Duration;

use anyhow::Context;
use geyserite_protocol_java::packets::login::{ClientboundLoginHelloPacket, ServerboundKeyPacket};
use rsa::pkcs8::DecodePublicKey;
use rsa::{Pkcs1v15Encrypt, RsaPublicKey};
use sha1::{Digest, Sha1};
use uuid::Uuid;

const JOIN_ENDPOINT: &str = "https://sessionserver.mojang.com/session/minecraft/join";

/// The hash both the server and the player tell Mojang.
///
/// Ported from: `SessionService.getServerId`
pub fn server_id(base: &str, public_key: &[u8], secret: &[u8; 16]) -> String {
    let mut digest = Sha1::new();
    // ISO 8859-1, where a character is its byte
    digest.update(base.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect::<Vec<_>>());
    digest.update(secret);
    digest.update(public_key);
    signed_hex(digest.finalize().into())
}

/// Java prints the hash as a signed number: minus and the two's complement, without leading zeros
fn signed_hex(mut hash: [u8; 20]) -> String {
    let negative = hash[0] >= 0x80;
    if negative {
        let mut carry = true;
        for byte in hash.iter_mut().rev() {
            (*byte, carry) = (!*byte).overflowing_add(u8::from(carry));
        }
    }
    let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    let hex = hex.trim_start_matches('0');
    match (hex.is_empty(), negative) {
        (true, _) => "0".to_owned(),
        (false, true) => format!("-{hex}"),
        (false, false) => hex.to_owned(),
    }
}

/// Tells Mojang that the player joins the server. The server asks for it, so a refusal is noticed
/// there and only an unreachable Mojang is an error.
///
/// Ported from: `SessionService.joinServer`
pub async fn join_server(access_token: &str, profile_id: Uuid, server_id: &str) -> reqwest::Result<()> {
    let body = serde_json::json!({
        "accessToken": access_token,
        "selectedProfile": profile_id.simple().to_string(),
        "serverId": server_id,
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .read_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .post(JOIN_ENDPOINT)
        .header("Accept", "application/json")
        .header("Accept-Language", "en-US,en")
        .json(&body)
        .send()
        .await?;
    Ok(())
}

/// The answer to an encryption request, which only the server can read
pub fn key_packet(request: &ClientboundLoginHelloPacket, secret: &[u8; 16]) -> anyhow::Result<ServerboundKeyPacket> {
    let public_key = RsaPublicKey::from_public_key_der(&request.public_key).context("invalid public key")?;
    let encrypt = |data: &[u8]| public_key.encrypt(&mut rand::thread_rng(), Pkcs1v15Encrypt, data);
    Ok(ServerboundKeyPacket::new(encrypt(secret)?, encrypt(&request.challenge)?))
}

#[cfg(test)]
mod tests {
    use rsa::pkcs8::EncodePublicKey;
    use rsa::RsaPrivateKey;

    use super::*;

    /// The names whose hashes are known from the vanilla protocol
    #[test]
    fn prints_the_hash_like_java() {
        let hash = |name: &str| signed_hex(Sha1::digest(name).into());
        assert_eq!(hash("Notch"), "4ed1f46bbe04bc756bcb17c0c7ce3e4632f06a48");
        assert_eq!(hash("jeb_"), "-7c9d5b0044c130109a5d7b5fb5c317c02b4e28c1");
        assert_eq!(hash("simon"), "88e16a1019277b15d58faf0541e11910eb756f6");
    }

    #[test]
    fn only_the_server_can_read_the_answer() {
        // Java servers use 1024 bits
        let private_key = RsaPrivateKey::new(&mut rand::thread_rng(), 1024).unwrap();
        let public_key = private_key.to_public_key().to_public_key_der().unwrap().into_vec();
        let request = ClientboundLoginHelloPacket::new(String::new(), public_key, vec![1, 2, 3, 4], true);

        let answer = key_packet(&request, &[7; 16]).unwrap();
        assert_eq!(private_key.decrypt(Pkcs1v15Encrypt, &answer.shared_secret).unwrap(), [7; 16]);
        assert_eq!(private_key.decrypt(Pkcs1v15Encrypt, &answer.encrypted_challenge).unwrap(), [1, 2, 3, 4]);
    }

    #[test]
    fn a_broken_key_is_an_error() {
        let request = ClientboundLoginHelloPacket::new(String::new(), vec![1, 2, 3], vec![], true);
        assert!(key_packet(&request, &[7; 16]).is_err());
    }
}
