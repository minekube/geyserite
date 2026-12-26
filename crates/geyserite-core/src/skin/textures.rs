//! The textures a game profile names
//!
//! Ported from: org/geysermc/mcprotocollib/auth/GameProfile.java
//! Ported from: org/geysermc/mcprotocollib/auth/texture/Texture.java

use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::Engine;
use serde_json::{Map, Value};

use super::texture_url_checker::is_allowed_texture_domain;
use crate::util::lenient_json;

/// Mojang signs the textures of real accounts with it.
static SESSION_KEY: &[u8] = include_bytes!("../../resources/yggdrasil_session_pubkey.der");

/// The key file says what kind of key it is before the RSA key itself starts.
const KEY_KIND_LENGTH: usize = 24;

/// Like Java's decoder, which takes base64 with and without padding, and doesn't look at what is left over
/// in the last character.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Texture {
    pub url: String,
    is_slim: bool,
}

impl Texture {
    /// One without a URL is as good as none, but may be next to others
    fn read(texture: &Value) -> Result<Option<Self>, String> {
        let Some(texture) = object(texture)? else { return Ok(None) };
        let url = text(texture.get("url"))?;
        let mut is_slim = false;
        if let Some(metadata) = object(texture.get("metadata").unwrap_or(&Value::Null))? {
            for (key, value) in metadata {
                is_slim |= text(Some(value))?.as_deref() == Some("slim") && key == "model";
            }
        }
        Ok(url.map(|url| Self { url, is_slim }))
    }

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

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Textures {
    pub skin: Option<Texture>,
    pub cape: Option<Texture>,
    pub elytra: Option<Texture>,
}

/// An object or null. PHP writes an empty one as an empty list, and Java takes that as well.
fn object(value: &Value) -> Result<Option<&Map<String, Value>>, String> {
    match value {
        Value::Object(object) => Ok(Some(object)),
        Value::Null => Ok(None),
        Value::Array(array) if array.is_empty() => Ok(None),
        other => Err(format!("{other} is no object")),
    }
}

/// Java also takes numbers and booleans as texts
fn text(value: Option<&Value>) -> Result<Option<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(value @ (Value::Number(_) | Value::Bool(_))) => Ok(Some(value.to_string())),
        Some(other) => Err(format!("{other} is no text")),
    }
}

/// Java reads the rest as well, and refuses all textures if something else is wrong
///
/// Ported from: `GameProfile.MinecraftTexturesPayload`
fn check_payload(payload: &Map<String, Value>) -> Result<(), String> {
    if let Some(id) = payload.get("profileId") {
        // It has no dashes, and nobody looks at what comes after it
        let id = text(Some(id))?.ok_or("the id of the profile is null")?;
        if id.len() < 32 || !id.bytes().take(32).all(|it| it.is_ascii_hexdigit()) {
            return Err(format!("{id} is no id of a profile"));
        }
    }
    if let Some(time) = text(payload.get("timestamp"))? {
        let is_whole = |time: &f64| *time as i64 as f64 == *time;
        time.trim().parse().ok().filter(is_whole).ok_or_else(|| format!("{time} is no time"))?;
    }
    text(payload.get("profileName"))?;
    match payload.get("isPublic") {
        Some(is_public @ (Value::Number(_) | Value::Object(_) | Value::Array(_))) => {
            Err(format!("{is_public} is neither true nor false"))
        }
        _ => Ok(()),
    }
}

impl Textures {
    /// Reads the value of a `textures` property.
    pub fn parse(value: &str) -> Result<Self, String> {
        let json = BASE64.decode(value).map_err(|error| error.to_string())?;
        let json = lenient_json::parse(&String::from_utf8_lossy(&json))?;
        let Some(payload) = object(&json)? else { return Ok(Self::default()) };
        check_payload(payload)?;
        let Some(textures) = object(payload.get("textures").unwrap_or(&Value::Null))? else {
            return Ok(Self::default());
        };
        let mut all = Self::default();
        let mut has_unknown = false;
        for (kind, texture) in textures {
            let texture = Texture::read(texture)?;
            match kind.as_str() {
                "SKIN" => all.skin = texture,
                "CAPE" => all.cape = texture,
                "ELYTRA" => all.elytra = texture,
                // They are all the same to Java, and it doesn't take the same one twice
                _ if has_unknown => return Err(format!("{kind} is the second unknown kind of texture")),
                _ => has_unknown = true,
            }
        }
        Ok(all)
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

    /// Heads out of give commands are often written by hand
    #[test]
    fn textures_are_read_as_leniently_as_in_java() {
        let skin = |json: &str| {
            let value = base64::engine::general_purpose::STANDARD.encode(json);
            Textures::parse(&value).map(|textures| textures.skin.map(|skin| skin.hash().to_string()))
        };
        for json in [
            r#"{textures:{SKIN:{url:"http://textures.minecraft.net/texture/ab12"}}}"#,
            "{'textures':{'SKIN':{'url':'http://textures.minecraft.net/texture/ab12'}}}",
            r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/ab12"},"CAPE":{}}}"#,
            r#"{"timestamp":1,"profileId":"8667ba71b85a4004af54457a9734eed7","textures":{"SKIN":{"url":"http://a/ab12"}}}"#,
            r#"{"textures":{"SKIN":{"url":"http://a/ab12","metadata":[]},"HAT":{}}}"#,
        ] {
            assert_eq!(skin(json), Ok(Some("ab12".to_string())), "{json}");
        }
        for json in ["", "{}", "null", r#"{"textures":null}"#, r#"{"textures":{"SKIN":{}}}"#, r#"{"textures":{"SKIN":null}}"#] {
            assert_eq!(skin(json), Ok(None), "{json}");
        }
        for json in [
            r#"{"textures":{"SKIN":{"url":"http://a/ab12",}}}"#,
            r#"{"textures":{"SKIN":{"url":"http://a/ab12"}}} text"#,
            r#"{"profileId":"Steve","textures":{"SKIN":{"url":"http://a/ab12"}}}"#,
            r#"{"timestamp":"now","textures":{"SKIN":{"url":"http://a/ab12"}}}"#,
            r#"{"textures":{"SKIN":{"url":"http://a/ab12","metadata":"slim"}}}"#,
            r#"{"textures":{"SKIN":{"url":"http://a/ab12"},"CAPE":1}}"#,
            r#"{"textures":{"SKIN":{"url":"http://a/ab12"},"HAT":1}}"#,
            r#"{"textures":{"SKIN":{"url":"http://a/ab12"},"HAT":{},"SHOE":{}}}"#,
            "1",
        ] {
            assert!(skin(json).is_err(), "{json}");
        }
    }

    #[test]
    fn the_last_character_may_have_bits_left_over() {
        // The last four bits of `A` are zero, `B` has a one
        let value = base64::engine::general_purpose::STANDARD.encode(r#"{"textures":{"SKIN":{"url":"http://a/b"}}} "#);
        assert!(value.ends_with("IA=="), "{value}");
        let loose = value.replace("IA==", "IB==");
        assert_eq!(Textures::parse(&loose), Textures::parse(&value));
        assert!(Textures::parse(&loose).unwrap().skin.is_some());
        assert!(Textures::parse(&(value + "\n")).is_err());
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
