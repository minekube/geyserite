//! What a host signs and how it is written, byte for byte.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderCrypto.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderCrypto.java

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use p384::ecdsa::signature::Signer;
use p384::ecdsa::{Signature, SigningKey};
use p384::elliptic_curve::Generate;
use p384::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(super) const PROTOCOL: &str = "nethernet-external-signaling-v1";
pub(super) const SIGNATURE: &str = "nxs-es384-v1";
/// The hardest proof of work a host solves.
pub(super) const MAX_DIFFICULTY: u64 = 24;

pub(super) fn digest(data: &str) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn base64_digest(data: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest(data))
}

/// The key a host proves who it is with.
#[derive(Clone)]
pub(super) struct MachineKey(SigningKey);

impl MachineKey {
    pub fn generate() -> Self {
        Self(SigningKey::generate())
    }

    /// Reads what [`Self::to_text`] wrote.
    pub fn from_text(encoded: &str) -> Result<Self, String> {
        let der = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| "Invalid base64url")?;
        let key = p384::SecretKey::from_pkcs8_der(&der).map_err(|_| "The saved machine key is not a P-384 key")?;
        Ok(Self(key.into()))
    }

    /// PKCS#8 in base64url, as Java saves it.
    pub fn to_text(&self) -> String {
        let der = p384::SecretKey::from(&self.0).to_pkcs8_der().expect("a P-384 key always encodes");
        URL_SAFE_NO_PAD.encode(der.as_bytes())
    }

    pub fn public_jwk(&self) -> Value {
        let point = self.0.verifying_key().to_sec1_point(false);
        let (x, y) = point.as_bytes()[1..].split_at(48);
        json!({"crv": "P-384", "kty": "EC", "x": URL_SAFE_NO_PAD.encode(x), "y": URL_SAFE_NO_PAD.encode(y)})
    }

    /// The name of the public key.
    pub fn thumbprint(&self) -> String {
        thumbprint(&self.public_jwk())
    }

    /// The signature in its fixed length form, not DER.
    pub fn sign(&self, payload: &str) -> String {
        let signature: Signature = self.0.sign(payload.as_bytes());
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    }
}

pub(super) fn thumbprint(jwk: &Value) -> String {
    base64_digest(&format!(r#"{{"crv":"P-384","kty":"EC","x":{},"y":{}}}"#, jwk["x"], jwk["y"]))
}

/// Whether the holder of a published key signed the payload.
#[cfg(any(test, feature = "test-utils"))]
#[expect(clippy::unwrap_used, reason = "only for tests")]
pub(super) fn verify(jwk: &Value, signature: &str, payload: &str) -> bool {
    use p384::ecdsa::signature::Verifier;
    use p384::ecdsa::VerifyingKey;

    let mut point = vec![4];
    for coordinate in ["x", "y"] {
        point.extend(URL_SAFE_NO_PAD.decode(jwk[coordinate].as_str().unwrap()).unwrap());
    }
    let key = VerifyingKey::from_sec1_bytes(&point).unwrap();
    let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).unwrap()).unwrap();
    key.verify(payload.as_bytes(), &signature).is_ok()
}

/// The digest of a registration context. What it lacks counts as empty.
pub(super) fn context_digest(context: &Value) -> String {
    let values = ["mode", "label", "authorizationId", "serviceId", "registrationId"]
        .map(|field| context[field].as_str().unwrap_or_default());
    base64_digest(&json!(values).to_string())
}

/// What answers a challenge, once `nonce` meets its difficulty.
pub(super) fn proof(challenge: &Value, nonce: &str, intent: &str) -> String {
    json!([
        PROTOCOL,
        "complete",
        challenge["audience"],
        challenge["challengeId"],
        challenge["nonce"],
        challenge["thumbprint"],
        challenge["contextDigest"],
        challenge["expiresAt"],
        nonce,
        intent
    ])
    .to_string()
}

/// Whether the digest starts with that many zero bits.
pub(super) fn meets_difficulty(digest: &[u8; 32], bits: u64) -> bool {
    let start = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    bits <= MAX_DIFFICULTY && u64::from(start.leading_zeros()) >= bits
}

/// One request, as its signature covers it.
pub(super) struct Request<'a> {
    pub audience: &'a str,
    pub method: &'a str,
    /// With the query.
    pub path: &'a str,
    pub timestamp: u64,
    pub instance: &'a str,
    pub key: &'a str,
    pub intent: &'a str,
    pub generation: u64,
    pub sequence: u64,
    pub body: &'a str,
}

impl Request<'_> {
    pub fn payload(&self) -> String {
        json!([
            PROTOCOL,
            SIGNATURE,
            self.audience,
            self.method,
            self.path,
            self.timestamp,
            self.instance,
            self.key,
            self.intent,
            self.generation,
            self.sequence,
            base64_digest(self.body)
        ])
        .to_string()
    }
}

/// What a replacement key signs to take over from `old_key`.
pub(super) fn rotation(
    audience: &str,
    instance: &str,
    old_key: &str,
    replacement: &MachineKey,
    generation: u64,
    intent: &str,
) -> String {
    json!([PROTOCOL, "rotate", audience, instance, old_key, replacement.thumbprint(), generation, intent]).to_string()
}

/// Ported from: org/cloudburstmc/netty/signaling/ProviderCryptoTest.java
#[cfg(test)]
mod tests {
    use super::super::testing::fixture;
    use super::*;

    fn key_of(jwk: &Value) -> MachineKey {
        let secret = URL_SAFE_NO_PAD.decode(jwk["d"].as_str().unwrap()).unwrap();
        MachineKey(SigningKey::from_slice(&secret).unwrap())
    }

    #[test]
    fn writes_the_same_challenge_answer_as_the_reference() {
        let fixture = fixture("nxs-v1");
        let challenge = &fixture["challenge"];
        let key = key_of(&fixture["privateKeyJwk"]);
        assert_eq!(key.thumbprint(), challenge["thumbprint"]);
        assert_eq!(context_digest(&challenge["context"]), challenge["contextDigest"]);

        let payload = proof(challenge, "0", fixture["idempotencyKey"].as_str().unwrap());
        assert_eq!(payload, fixture["proof"]["payload"]);
        assert!(verify(&fixture["publicKeyJwk"], fixture["proof"]["signature"].as_str().unwrap(), &payload));
        assert!(verify(&fixture["publicKeyJwk"], &key.sign(&payload), &payload));
        assert!(!verify(&fixture["publicKeyJwk"], &key.sign(&payload), "another payload"));
    }

    #[test]
    fn writes_the_same_request_as_the_reference() {
        let fixture = fixture("nxs-v1");
        let input = &fixture["request"]["input"];
        let text = |field: &str| input[field].as_str().unwrap();
        let payload = Request {
            audience: text("audience"),
            method: text("method"),
            path: text("path"),
            timestamp: input["timestamp"].as_u64().unwrap(),
            instance: text("instanceId"),
            key: text("keyId"),
            intent: text("idempotencyKey"),
            generation: input["generation"].as_u64().unwrap(),
            sequence: input["sequence"].as_u64().unwrap(),
            body: text("body"),
        }
        .payload();
        assert_eq!(payload, fixture["request"]["payload"]);
        assert!(verify(&fixture["publicKeyJwk"], fixture["request"]["signature"].as_str().unwrap(), &payload));
    }

    #[test]
    fn writes_the_same_rotation_as_the_reference() {
        let fixture = &fixture("nxs-v1")["rotation"];
        let input = &fixture["input"];
        let text = |field: &str| input[field].as_str().unwrap();
        let replacement = key_of(&fixture["replacementPrivateKeyJwk"]);
        assert_eq!(replacement.public_jwk(), fixture["replacementPublicKeyJwk"]);
        let payload = rotation(
            text("audience"),
            text("instanceId"),
            text("oldKeyId"),
            &replacement,
            input["generation"].as_u64().unwrap(),
            text("idempotencyKey"),
        );
        assert_eq!(payload, fixture["payload"]);
    }

    #[test]
    fn nothing_in_a_text_can_forge_another_payload() {
        let written = |text: &str| json!([text]).to_string();
        assert_eq!(written("a\"b"), r#"["a\"b"]"#);
        assert_eq!(written("a\\b"), r#"["a\\b"]"#);
        assert_eq!(written("a\nb\tc"), r#"["a\nb\tc"]"#);
        assert_eq!(written("\u{8}\u{c}\r"), r#"["\b\f\r"]"#);
        assert_eq!(written("\0\u{1f}\u{7f}"), "[\"\\u0000\\u001f\u{7f}\"]");
        assert_eq!(written("😀/é"), "[\"😀/é\"]");
    }

    #[test]
    fn a_missing_context_text_counts_as_empty() {
        let full = json!({"mode": "new-service", "label": "Lobby", "authorizationId": "", "serviceId": "",
            "registrationId": "", "profile": "nxs-admission-v1"});
        assert_eq!(context_digest(&full), context_digest(&json!({"mode": "new-service", "label": "Lobby"})));
        assert_ne!(context_digest(&full), context_digest(&json!({"mode": "new-service"})));
    }

    #[test]
    fn counts_the_zero_bits_of_a_proof() {
        let digest = |start: [u8; 3]| {
            let mut digest = [0xff; 32];
            digest[..3].copy_from_slice(&start);
            digest
        };
        assert!(meets_difficulty(&digest([0xff, 0, 0]), 0));
        assert!(meets_difficulty(&digest([0, 0, 0]), 24));
        assert!(!meets_difficulty(&digest([1, 0, 0]), 8));
        assert!(meets_difficulty(&digest([1, 0, 0]), 7));
        assert!(!meets_difficulty(&[0; 32], 25), "a difficulty it does not take");
    }

    #[test]
    fn reads_back_the_key_it_saved() {
        let key = MachineKey::generate();
        let read = MachineKey::from_text(&key.to_text()).unwrap();
        assert_eq!(read.public_jwk(), key.public_jwk());
        assert_eq!(read.thumbprint(), key.thumbprint());
        assert!(MachineKey::from_text("not base64url!").is_err());
        assert!(MachineKey::from_text("AAAA").is_err());
    }
}
