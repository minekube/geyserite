//! The textures a game profile names
//!
//! Ported from: org/geysermc/mcprotocollib/auth/GameProfile.java
//! Ported from: org/geysermc/mcprotocollib/auth/texture/Texture.java

use std::collections::HashMap;

use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine;
use serde::Deserialize;

use super::texture_url_checker::is_allowed_texture_domain;

/// Mojang signs the textures of real accounts with it.
static SESSION_KEY: &[u8] = include_bytes!("../../resources/yggdrasil_session_pubkey.der");

/// The key file says what kind of key it is before the RSA key itself starts.
const KEY_KIND_LENGTH: usize = 24;

/// Like Java's decoder, which takes base64 with and without padding.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "NamedTexture")]
pub struct Texture {
    pub url: String,
    is_slim: bool,
}

/// As Mojang writes it
#[derive(Deserialize)]
struct NamedTexture {
    url: String,
    #[serde(default)]
    metadata: Option<HashMap<String, serde_json::Value>>,
}

impl From<NamedTexture> for Texture {
    fn from(texture: NamedTexture) -> Self {
        let model = texture.metadata.as_ref().and_then(|metadata| metadata.get("model"));
        Self { is_slim: model.is_some_and(|model| model == "slim"), url: texture.url }
    }
}

impl Texture {
    pub fn is_slim(&self) -> bool {
        self.is_slim
    }

    /// The last part of the URL, which is what Mojang calls a texture.
    pub fn hash(&self) -> &str {
        let url = self.url.strip_suffix('/').unwrap_or(&self.url);
        let name = url.rsplit('/').next().unwrap_or(url);
        name.rfind('.').map_or(name, |dot| &name[..dot])
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub struct Textures {
    pub skin: Option<Texture>,
    pub cape: Option<Texture>,
    pub elytra: Option<Texture>,
}

#[derive(Deserialize)]
struct Payload {
    textures: Option<Textures>,
}

impl Textures {
    /// Reads the value of a `textures` property.
    pub fn parse(value: &str) -> Result<Self, String> {
        let json = BASE64.decode(value).map_err(|error| error.to_string())?;
        let payload: Option<Payload> =
            serde_json::from_slice(&json).map_err(|error| error.to_string())?;
        Ok(payload.and_then(|payload| payload.textures).unwrap_or_default())
    }

    /// Reads the value of a `textures` property, but only if it comes from Mojang.
    pub fn parse_signed(value: &str, signature: Option<&str>) -> Result<Self, String> {
        let signature = signature.ok_or("signature is missing")?;
        let signature = BASE64.decode(signature).map_err(|error| error.to_string())?;
        ring::signature::UnparsedPublicKey::new(
            &ring::signature::RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY,
            &SESSION_KEY[KEY_KIND_LENGTH..],
        )
        .verify(value.as_bytes(), &signature)
        .map_err(|_| "signature is invalid")?;

        Self::parse(value)?.only_from_mojang()
    }

    /// An error if a texture is somewhere else than where Mojang has them
    pub fn only_from_mojang(self) -> Result<Self, String> {
        let all = [&self.skin, &self.cape, &self.elytra];
        if all.into_iter().flatten().any(|texture| !is_allowed_texture_domain(&texture.url)) {
            return Err("a texture is not on a domain of Mojang".to_string());
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(url: &str) -> Texture {
        Texture { url: url.to_string(), is_slim: false }
    }

    #[test]
    fn reads_model_and_cape_with_or_without_padding() {
        let json = r#"{"textures":{"SKIN":{"url":"http://a/b","metadata":{"model":"slim"}},"CAPE":{"url":"http://a/c"}}}"#;
        let padded = base64::engine::general_purpose::STANDARD.encode(json);
        for value in [padded.as_str(), padded.trim_end_matches('=')] {
            let textures = Textures::parse(value).unwrap();
            assert!(textures.skin.unwrap().is_slim());
            assert_eq!(textures.cape, Some(texture("http://a/c")));
        }
    }

    #[test]
    fn only_the_slim_model_is_slim() {
        let json = r#"{"textures":{"SKIN":{"url":"http://a/b","metadata":{"model":"default"}}}}"#;
        let value = base64::engine::general_purpose::STANDARD.encode(json);
        assert!(!Textures::parse(&value).unwrap().skin.unwrap().is_slim());
    }

    #[test]
    fn the_hash_is_the_last_part_of_the_url() {
        for url in ["http://a.b/texture/123", "http://a.b/texture/123/", "http://a.b/texture/123.png"] {
            assert_eq!(texture(url).hash(), "123", "{url}");
        }
    }

    /// The property is the one of `profile.json` in the game tests of Geyser.
    #[test]
    fn takes_textures_that_mojang_signed() {
        let value = "ewogICJ0aW1lc3RhbXAiIDogMTc3NTcyODM5MzA2NSwKICAicHJvZmlsZUlkIiA6ICI4NjY3YmE3MWI4NWE0MDA0YWY1NDQ1N2E5NzM0ZWVkNyIsCiAgInByb2ZpbGVOYW1lIiA6ICJTdGV2ZSIsCiAgInNpZ25hdHVyZVJlcXVpcmVkIiA6IHRydWUsCiAgInRleHR1cmVzIiA6IHsKICAgICJTS0lOIiA6IHsKICAgICAgInVybCIgOiAiaHR0cDovL3RleHR1cmVzLm1pbmVjcmFmdC5uZXQvdGV4dHVyZS82MGE1YmQwMTZiM2M5YTFiOTI3MmU0OTI5ZTMwODI3YTY3YmU0ZWJiMjE5MDE3YWRiYmM0YTRkMjJlYmQ1YjEiCiAgICB9LAogICAgIkNBUEUiIDogewogICAgICAidXJsIiA6ICJodHRwOi8vdGV4dHVyZXMubWluZWNyYWZ0Lm5ldC90ZXh0dXJlLzk1M2NhYzhiNzc5ZmU0MTM4M2U2NzVlZTJiODYwNzFhNzE2NThmMjE4MGY1NmZiY2U4YWEzMTVlYTcwZTJlZDYiCiAgICB9CiAgfQp9";
        let signature = "HVy+JIP7zEQcDw7+hOnEwh/TvGFm4s5KdpaXDnqqiD1lxKfVekxSzgScTV/R+udNN5NtciN9dUYDbY3YG8etv/upcz0QiSyZ0dY1+4Fpv9z1qiAnK1YG+1aLZrSASGUiB/OI2aDS7yG9ZFkNMH2U2fBglQgd7uOi2WDpCvAn1gWequRoUwbNGgTWWrZDIIacZDla+DtbzGFOZgNc6basafK4wQ06/vzIlRMcRDoz5Ueax4n7Lm6Al7rK/UBY+J0Dwf+Px9FR4bFyXXeRIWdN1pBVHCPyksDszkyBdvrAKLwrZqSKcdtqUiQ6KhmVqVJetlbbK++exWlB4quBner57b5Laj4xge6lwKvFhkROqVx7uuePv9jJiBCFaZDMBsbJjG6Ew2PbYTJ3Ioo6j98uJZlu9Y5GpTUYhYGE3TxudQvUpYbDWyZKXhiCO/95VylDHI6TeeXoBZ4R1KM0y2sn7XGX77z/BJaVXI2SqkpGqRphBmxTiWKXu0YWdKfQpF4ZuU8IOtkKnSD8rBwpR7THE48DsP/2PIl3JtxVmqIF9HASmK4sjv+WEWJ4O7Xe4RLN9wqQiITuD+1lIiDtZadTkYBU/iZ0fbjO22u7g8GQpuz8HcGtdSGxDqtE24HvTX+5fCQenafyr8iYvvJypszSqtCcqve72uGO33ivxsK2gpI=";
        let textures = Textures::parse_signed(value, Some(signature)).unwrap();
        assert_eq!(textures.skin.unwrap().hash(), "60a5bd016b3c9a1b9272e4929e30827a67be4ebb219017adbbc4a4d22ebd5b1");
        assert!(textures.cape.is_some());
        assert!(Textures::parse_signed(&value[4..], Some(signature)).is_err());
    }

    #[test]
    fn made_up_textures_are_refused_where_a_signature_is_needed() {
        let value = base64::engine::general_purpose::STANDARD.encode(r#"{"textures":{}}"#);
        assert_eq!(Textures::parse(&value), Ok(Textures::default()));
        assert!(Textures::parse_signed(&value, None).unwrap_err().contains("missing"));
        assert!(Textures::parse_signed(&value, Some("AAAA")).unwrap_err().contains("invalid"));
    }
}
