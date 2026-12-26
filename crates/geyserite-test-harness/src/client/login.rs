//! What a player without a Microsoft account logs in with

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use bedrock_protocol_rs::network::nethernet::Claims;
use bedrock_protocol_rs::packet::{AuthPayload, AuthType, LoginPacket};
use p384::ecdh::diffie_hellman;
use p384::ecdsa::signature::{Signer, Verifier};
use p384::ecdsa::{Signature, SigningKey, VerifyingKey};
use p384::elliptic_curve::Generate;
use p384::pkcs8::{DecodePublicKey, EncodePublicKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::Version;

pub const SKIN_SIZE: usize = 64 * 64 * 4;

/// The player a client joins as
#[derive(Clone)]
pub struct Player {
    pub name: String,
    pub xuid: String,
    pub key: SigningKey,
    /// Every pixel of the skin has this color, so that nobody can be mistaken for somebody else.
    pub skin_color: [u8; 4],
    /// Something else instead of the color
    pub skin: Option<Skin>,
}

/// As the game makes them, with a shape of its own
#[derive(Clone)]
pub struct Skin {
    pub pixels: Vec<u8>,
    /// Width and height
    pub size: usize,
    pub geometry: String,
    /// Made of parts in the game, instead of chosen as a picture
    pub is_persona: bool,
    /// The pixels of pictures with a width and height of 32, such as eyes that blink
    pub animations: Vec<Vec<u8>>,
}

impl Player {
    /// The same name always gives the same player, apart from the key.
    pub fn new(name: &str) -> Self {
        let hash = Sha256::digest(name);
        let number = u64::from_be_bytes(hash[..8].try_into().expect("8 bytes")) % 1_000_000_000;
        Self {
            name: name.to_owned(),
            xuid: format!("2535{number:012}"),
            key: SigningKey::generate(),
            skin_color: [hash[0], hash[1], hash[2], 255],
            skin: None,
        }
    }

    pub fn skin_pixels(&self) -> Vec<u8> {
        if let Some(skin) = &self.skin {
            return skin.pixels.clone();
        }
        self.skin_color.repeat(SKIN_SIZE / 4)
    }

    pub fn skin_id(&self) -> String {
        format!("skin-of-{}", self.name)
    }

    fn public_key(&self) -> Result<String> {
        Ok(STANDARD.encode(self.key.verifying_key().to_public_key_der()?.as_bytes()))
    }

    /// The token that names the player, here and when NetherNet opens the connection
    pub fn claims(&self) -> Result<Claims> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let claims = json!({
            "xname": self.name,
            "xid": self.xuid,
            "cpk": self.public_key()?,
            "iat": now,
            "exp": now + 24 * 60 * 60,
        });
        claims.as_object().cloned().context("the claims are an object")
    }

    pub fn login_packet(&self, version: Version) -> Result<LoginPacket> {
        Ok(LoginPacket {
            protocol_version: version.protocol,
            auth_payload: AuthPayload::Token {
                token: self.sign(&Value::Object(self.claims()?))?,
                auth_type: AuthType::SelfSigned,
            },
            client_data_jwt: self.sign(&self.client_data(version))?,
        })
    }

    fn client_data(&self, version: Version) -> Value {
        let patch = json!({ "geometry": { "default": "geometry.humanoid.custom" } });
        let size = self.skin.as_ref().map_or(64, |skin| skin.size);
        let geometry = self.skin.as_ref().map_or("null", |skin| &skin.geometry);
        let pictures = self.skin.iter().flat_map(|skin| &skin.animations);
        let animations: Vec<Value> = pictures
            .map(|pixels| {
                json!({ "Image": STANDARD.encode(pixels), "ImageWidth": 32, "ImageHeight": 32, "Type": 1, "Frames": 1.0, "AnimationExpression": 0 })
            })
            .collect();
        json!({
            "AnimatedImageData": animations,
            "ArmSize": "wide",
            "CapeData": "",
            "CapeId": "",
            "CapeImageHeight": 0,
            "CapeImageWidth": 0,
            "CapeOnClassicSkin": false,
            "ClientRandomId": 1,
            "CompatibleWithClientSideChunkGen": false,
            "CurrentInputMode": 1,
            "DefaultInputMode": 1,
            "DeviceId": format!("device-of-{}", self.name),
            "DeviceModel": "geyserite-test-harness",
            "DeviceOS": 1,
            "GameVersion": format!("1.{}", version.name),
            "GuiScale": 0,
            "LanguageCode": "en_US",
            "MaxViewDistance": 16,
            "MemoryTier": 4,
            "OverrideSkin": false,
            "PersonaPieces": [],
            "PersonaSkin": self.skin.as_ref().is_some_and(|skin| skin.is_persona),
            "PieceTintColors": [],
            "PlatformOfflineId": "",
            "PlatformOnlineId": "",
            "PremiumSkin": false,
            "SelfSignedId": uuid::Uuid::new_v4().to_string(),
            "ServerAddress": "127.0.0.1",
            "SkinAnimationData": "",
            "SkinColor": "#0",
            "SkinData": STANDARD.encode(self.skin_pixels()),
            "SkinGeometryData": STANDARD.encode(geometry),
            "SkinGeometryDataEngineVersion": STANDARD.encode("0.0.0"),
            "SkinId": self.skin_id(),
            "SkinImageHeight": size,
            "SkinImageWidth": size,
            "SkinResourcePatch": STANDARD.encode(patch.to_string()),
            "ThirdPartyName": self.name,
            "TrustedSkin": false,
            "UIProfile": 0,
        })
    }

    fn sign(&self, claims: &Value) -> Result<String> {
        let header = json!({ "alg": "ES384", "x5u": self.public_key()? });
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let signed = format!("{}.{}", part(&header), part(claims));
        let signature: Signature = self.key.sign(signed.as_bytes());
        Ok(format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes())))
    }

    /// The key of the encryption, from what the server answers to a login
    pub fn encryption_key(&self, handshake: &str) -> Result<[u8; 32]> {
        let parts: Vec<&str> = handshake.split('.').collect();
        let [header, claims, signature] = parts[..] else {
            return Err(anyhow!("the handshake is not a JWT"));
        };
        let json = |part: &str| anyhow::Ok(serde_json::from_slice::<Value>(&URL_SAFE_NO_PAD.decode(part)?)?);
        let field = |value: Value, name: &str| {
            let text = value[name].as_str().with_context(|| format!("the handshake has no {name}"))?;
            anyhow::Ok(STANDARD.decode(text)?)
        };
        let server = field(json(header)?, "x5u")?;
        let salt = field(json(claims)?, "salt")?;
        VerifyingKey::from_public_key_der(&server)?
            .verify(
                format!("{header}.{claims}").as_bytes(),
                &Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature)?)?,
            )
            .context("the server did not sign the handshake")?;
        let server = p384::PublicKey::from_public_key_der(&server)?;
        let shared = diffie_hellman(self.key.as_nonzero_scalar(), server.as_affine());
        Ok(Sha256::new().chain_update(salt).chain_update(shared.raw_secret_bytes()).finalize().into())
    }
}
