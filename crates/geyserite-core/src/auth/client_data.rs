//! Client data parsing from Bedrock login
//!
//! Ported from: org/geysermc/geyser/session/auth/BedrockClientData.java
//! Ported from: org/geysermc/floodgate/util/DeviceOs.java
//! Ported from: org/geysermc/floodgate/util/InputMode.java
//! Ported from: org/geysermc/floodgate/util/UiProfile.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/BedrockClientData.java
//!
//! The client data JWT contains device info, skin data, and player preferences.

use std::borrow::Cow;

use base64::alphabet;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE_NO_PAD};
use base64::engine::DecodePaddingMode;
use base64::Engine;
use serde::Deserialize;

/// Takes images with and without padding, as `Base64.getDecoder()` does in Java.
const IMAGE_BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Client data extracted from the login packet
#[derive(Debug, Clone, Default)]
pub struct ClientData {
    /// Device operating system
    pub device_os: DeviceOS,
    /// Device model name
    pub device_model: String,
    /// Device ID (unique per device)
    pub device_id: String,
    /// Game version string
    pub game_version: String,
    /// The language, always in the form `en_US`
    pub language_code: String,
    /// Input mode (touch, keyboard, controller)
    pub current_input_mode: InputMode,
    /// Default input mode
    pub default_input_mode: InputMode,
    /// UI profile (classic, pocket)
    pub ui_profile: UIProfile,
    /// Whether GUI scale is set
    pub gui_scale: i32,
    /// Skin data
    pub skin: SkinData,
    /// Server address player connected to
    pub server_address: String,
    /// Self-signed ID for the client
    pub self_signed_id: String,
    /// Whether the client is on a compatible platform
    pub compatible_with_client_side_chunk_gen: bool,
    /// Who the player is, if they come through WaterdogPE
    pub waterdog: Option<WaterdogIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaterdogIdentity {
    pub ip: std::net::IpAddr,
    pub xuid: String,
}

/// Operating system of the client device
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
#[expect(non_camel_case_types, reason = "the names are those of Java")]
pub enum DeviceOS {
    #[default]
    Unknown = 0,
    Android = 1,
    iOS = 2,
    OSX = 3,
    FireOS = 4,
    GearVR = 5,
    Hololens = 6,
    Win10 = 7,
    Win32 = 8,
    Dedicated = 9,
    TVOS = 10,
    PlayStation = 11,
    NintendoSwitch = 12,
    Xbox = 13,
    WindowsPhone = 14,
    Linux = 15,
}

impl DeviceOS {
    pub fn from_i32(value: i32) -> Self {
        match value {
            1 => DeviceOS::Android,
            2 => DeviceOS::iOS,
            3 => DeviceOS::OSX,
            4 => DeviceOS::FireOS,
            5 => DeviceOS::GearVR,
            6 => DeviceOS::Hololens,
            7 => DeviceOS::Win10,
            8 => DeviceOS::Win32,
            9 => DeviceOS::Dedicated,
            10 => DeviceOS::TVOS,
            11 => DeviceOS::PlayStation,
            12 => DeviceOS::NintendoSwitch,
            13 => DeviceOS::Xbox,
            14 => DeviceOS::WindowsPhone,
            15 => DeviceOS::Linux,
            _ => DeviceOS::Unknown,
        }
    }

    /// The name for statistics and dumps, `toString` in Java
    pub fn display_name(&self) -> &'static str {
        match self {
            DeviceOS::Unknown => "Unknown",
            DeviceOS::Android => "Android",
            DeviceOS::iOS => "iOS",
            DeviceOS::OSX => "macOS",
            DeviceOS::FireOS => "Amazon",
            DeviceOS::GearVR => "Gear VR",
            DeviceOS::Hololens => "Hololens",
            DeviceOS::Win10 => "Windows",
            DeviceOS::Win32 => "Windows x86",
            DeviceOS::Dedicated => "Dedicated",
            DeviceOS::TVOS => "Apple TV",
            DeviceOS::PlayStation => "PlayStation",
            DeviceOS::NintendoSwitch => "Switch",
            DeviceOS::Xbox => "Xbox",
            DeviceOS::WindowsPhone => "Windows Phone",
            DeviceOS::Linux => "Linux",
        }
    }
}

/// Input mode used by the client
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum InputMode {
    #[default]
    Unknown = 0,
    Keyboard = 1,
    Touch = 2,
    Controller = 3,
    MotionController = 4,
}

impl InputMode {
    pub fn from_i32(value: i32) -> Self {
        match value {
            1 => InputMode::Keyboard,
            2 => InputMode::Touch,
            3 => InputMode::Controller,
            4 => InputMode::MotionController,
            _ => InputMode::Unknown,
        }
    }
}

/// UI profile for the client
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum UIProfile {
    #[default]
    Classic = 0,
    Pocket = 1,
}

impl UIProfile {
    pub fn from_i32(value: i32) -> Self {
        match value {
            1 => UIProfile::Pocket,
            _ => UIProfile::Classic,
        }
    }
}

/// Skin data from client
#[derive(Debug, Clone, Default)]
pub struct SkinData {
    /// Skin ID
    pub skin_id: String,
    /// Play Fab ID for the skin
    pub play_fab_id: String,
    /// Skin resource pack identifier
    pub skin_resource_patch: String,
    /// Raw skin image data (base64)
    pub skin_data: Vec<u8>,
    /// Skin image width
    pub skin_image_width: u32,
    /// Skin image height
    pub skin_image_height: u32,
    /// Cape data
    pub cape_data: Vec<u8>,
    /// Cape image width
    pub cape_image_width: u32,
    /// Cape image height
    pub cape_image_height: u32,
    /// Cape ID
    pub cape_id: String,
    /// Skin geometry data (JSON)
    pub geometry_data: String,
    /// Geometry data version
    pub geometry_data_engine_version: String,
    /// Animation data (JSON)
    pub animation_data: String,
    /// Skin animations
    pub animations: Vec<SkinAnimation>,
    /// Whether this is a premium skin
    pub premium_skin: bool,
    /// Whether this is a persona skin
    pub persona_skin: bool,
    /// Whether cape is on classic skin
    pub cape_on_classic_skin: bool,
    /// Skin color (ARGB hex)
    pub skin_color: String,
    /// Arm size ("wide" or "slim")
    pub arm_size: String,
    /// Persona pieces
    pub persona_pieces: Vec<PersonaPiece>,
    /// Piece tint colors
    pub piece_tint_colors: Vec<PieceTintColor>,
    /// Whether skin is trusted (from marketplace)
    pub trusted_skin: bool,
    /// Override wallet
    pub override_skin: bool,
}

/// Skin animation frame
#[derive(Debug, Clone, Default)]
pub struct SkinAnimation {
    /// Animation image data
    pub image_data: Vec<u8>,
    /// Image width
    pub image_width: u32,
    /// Image height
    pub image_height: u32,
    /// Animation type
    pub animation_type: i32,
    /// Frames count
    pub frames: f32,
    /// Animation expression
    pub expression_type: i32,
}

/// Persona piece for custom skins
#[derive(Debug, Clone, Default)]
pub struct PersonaPiece {
    /// Piece ID
    pub piece_id: String,
    /// Piece type
    pub piece_type: String,
    /// Pack ID containing piece
    pub pack_id: String,
    /// Whether this is default piece
    pub is_default: bool,
    /// Product ID
    pub product_id: String,
}

/// Tint color for persona pieces
#[derive(Debug, Clone, Default)]
pub struct PieceTintColor {
    /// Piece type this applies to
    pub piece_type: String,
    /// Colors (ARGB hex strings)
    pub colors: Vec<String>,
}

/// A text that is as large as a picture, so it stays where it was read from if it can
#[derive(Debug, Deserialize)]
#[serde(transparent)]
struct LargeText<'a>(#[serde(borrow)] Cow<'a, str>);

/// Raw JWT payload structure for client data
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ClientDataPayload<'a> {
    #[serde(default, rename = "DeviceOS")]
    device_os: i32,
    #[serde(default)]
    device_model: Option<String>,
    #[serde(default, rename = "DeviceId")]
    device_id: Option<String>,
    #[serde(default)]
    game_version: Option<String>,
    #[serde(default)]
    language_code: Option<String>,
    #[serde(default)]
    current_input_mode: i32,
    #[serde(default)]
    default_input_mode: i32,
    #[serde(default, rename = "UIProfile")]
    ui_profile: i32,
    #[serde(default, rename = "GuiScale")]
    gui_scale: i32,
    #[serde(default)]
    server_address: Option<String>,
    #[serde(default)]
    self_signed_id: Option<String>,
    #[serde(default)]
    compatible_with_client_side_chunk_gen: bool,
    #[serde(default, rename = "Waterdog_IP")]
    waterdog_ip: Option<String>,
    #[serde(default, rename = "Waterdog_XUID")]
    waterdog_xuid: Option<String>,
    // Skin fields
    #[serde(default, rename = "SkinId")]
    skin_id: Option<String>,
    #[serde(default, rename = "PlayFabId")]
    play_fab_id: Option<String>,
    #[serde(default)]
    skin_resource_patch: Option<String>,
    #[serde(default, borrow)]
    skin_data: Option<LargeText<'a>>,
    #[serde(default)]
    skin_image_width: u32,
    #[serde(default)]
    skin_image_height: u32,
    #[serde(default, borrow)]
    cape_data: Option<LargeText<'a>>,
    #[serde(default)]
    cape_image_width: u32,
    #[serde(default)]
    cape_image_height: u32,
    #[serde(default, rename = "CapeId")]
    cape_id: Option<String>,
    #[serde(default, borrow)]
    skin_geometry_data: Option<LargeText<'a>>,
    #[serde(default)]
    skin_geometry_data_engine_version: Option<String>,
    #[serde(default)]
    skin_animation_data: Option<String>,
    #[serde(default, borrow)]
    animation_image_data: Option<Vec<AnimationPayload<'a>>>,
    #[serde(default)]
    premium_skin: bool,
    #[serde(default)]
    persona_skin: bool,
    #[serde(default)]
    cape_on_classic_skin: bool,
    #[serde(default)]
    skin_color: Option<String>,
    #[serde(default)]
    arm_size: Option<String>,
    #[serde(default)]
    persona_pieces: Option<Vec<PersonaPiecePayload>>,
    #[serde(default)]
    piece_tint_colors: Option<Vec<PieceTintColorPayload>>,
    #[serde(default)]
    trusted_skin: bool,
    #[serde(default)]
    override_skin: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AnimationPayload<'a> {
    #[serde(default, borrow)]
    image: Option<LargeText<'a>>,
    #[serde(default)]
    image_width: u32,
    #[serde(default)]
    image_height: u32,
    #[serde(default, rename = "Type")]
    animation_type: i32,
    #[serde(default)]
    frames: f32,
    #[serde(default)]
    animation_expression: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PersonaPiecePayload {
    #[serde(default, rename = "PieceId")]
    piece_id: Option<String>,
    #[serde(default)]
    piece_type: Option<String>,
    #[serde(default, rename = "PackId")]
    pack_id: Option<String>,
    #[serde(default)]
    is_default: bool,
    #[serde(default, rename = "ProductId")]
    product_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PieceTintColorPayload {
    #[serde(default)]
    piece_type: Option<String>,
    #[serde(default)]
    colors: Option<Vec<String>>,
}

/// Parse client data from the client data JWT
pub fn parse_client_data(jwt: &str) -> Result<ClientData, ClientDataError> {
    let parts: Vec<&str> = jwt.split('.').collect();
    if parts.len() != 3 {
        return Err(ClientDataError::InvalidJwt("JWT must have 3 parts".to_string()));
    }

    // Decode payload (second part)
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|e| ClientDataError::InvalidJwt(format!("Base64 decode failed: {e}")))?;

    let payload_str = String::from_utf8(payload_bytes)
        .map_err(|e| ClientDataError::InvalidJwt(format!("UTF8 decode failed: {e}")))?;

    let payload: ClientDataPayload = serde_json::from_str(&payload_str)
        .map_err(|e| ClientDataError::InvalidJwt(format!("JSON parse failed: {e}")))?;

    // Build skin data
    let skin = SkinData {
        skin_id: payload.skin_id.unwrap_or_default(),
        play_fab_id: payload.play_fab_id.unwrap_or_default(),
        skin_resource_patch: decode_text(payload.skin_resource_patch.map(|patch| LargeText(patch.into()))),
        skin_data: decode_skin_data(payload.skin_data),
        skin_image_width: payload.skin_image_width,
        skin_image_height: payload.skin_image_height,
        cape_data: decode_skin_data(payload.cape_data),
        cape_image_width: payload.cape_image_width,
        cape_image_height: payload.cape_image_height,
        cape_id: payload.cape_id.unwrap_or_default(),
        geometry_data: decode_text(payload.skin_geometry_data),
        geometry_data_engine_version: payload.skin_geometry_data_engine_version.unwrap_or_default(),
        animation_data: payload.skin_animation_data.unwrap_or_default(),
        animations: payload
            .animation_image_data
            .unwrap_or_default()
            .into_iter()
            .map(|a| SkinAnimation {
                image_data: decode_skin_data(a.image),
                image_width: a.image_width,
                image_height: a.image_height,
                animation_type: a.animation_type,
                frames: a.frames,
                expression_type: a.animation_expression,
            })
            .collect(),
        premium_skin: payload.premium_skin,
        persona_skin: payload.persona_skin,
        cape_on_classic_skin: payload.cape_on_classic_skin,
        skin_color: payload.skin_color.unwrap_or_default(),
        arm_size: payload.arm_size.unwrap_or_default(),
        persona_pieces: payload
            .persona_pieces
            .unwrap_or_default()
            .into_iter()
            .map(|p| PersonaPiece {
                piece_id: p.piece_id.unwrap_or_default(),
                piece_type: p.piece_type.unwrap_or_default(),
                pack_id: p.pack_id.unwrap_or_default(),
                is_default: p.is_default,
                product_id: p.product_id.unwrap_or_default(),
            })
            .collect(),
        piece_tint_colors: payload
            .piece_tint_colors
            .unwrap_or_default()
            .into_iter()
            .map(|t| PieceTintColor {
                piece_type: t.piece_type.unwrap_or_default(),
                colors: t.colors.unwrap_or_default(),
            })
            .collect(),
        trusted_skin: payload.trusted_skin,
        override_skin: payload.override_skin,
    };

    Ok(ClientData {
        device_os: DeviceOS::from_i32(payload.device_os),
        device_model: payload.device_model.unwrap_or_default(),
        device_id: payload.device_id.unwrap_or_default(),
        game_version: payload.game_version.unwrap_or_default(),
        language_code: payload
            .language_code
            .filter(|code| is_language_code(code))
            .unwrap_or_else(|| "en_US".to_owned()),
        current_input_mode: InputMode::from_i32(payload.current_input_mode),
        default_input_mode: InputMode::from_i32(payload.default_input_mode),
        ui_profile: UIProfile::from_i32(payload.ui_profile),
        gui_scale: payload.gui_scale,
        skin,
        server_address: payload.server_address.unwrap_or_default(),
        self_signed_id: payload.self_signed_id.unwrap_or_default(),
        compatible_with_client_side_chunk_gen: payload.compatible_with_client_side_chunk_gen,
        waterdog: payload
            .waterdog_ip
            .and_then(|ip| ip.trim().parse().ok())
            .zip(payload.waterdog_xuid.filter(|xuid| !xuid.trim().is_empty()))
            .map(|(ip, xuid)| WaterdogIdentity { ip, xuid }),
    })
}

/// Whether the code looks like the ones Bedrock sends, such as `en_US`
fn is_language_code(code: &str) -> bool {
    let is_part = |part: &str| matches!(part.len(), 2 | 3) && part.bytes().all(|letter| letter.is_ascii_alphabetic());
    code.split_once('_').is_some_and(|(language, country)| is_part(language) && is_part(country))
}

/// Decode base64 skin data
fn decode_skin_data(data: Option<LargeText>) -> Vec<u8> {
    data.and_then(|text| IMAGE_BASE64.decode(&*text.0).ok()).unwrap_or_default()
}

/// The geometry is base64 as well, but text
fn decode_text(data: Option<LargeText>) -> String {
    String::from_utf8(decode_skin_data(data))
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// Client data parsing errors
#[derive(Debug, thiserror::Error)]
pub enum ClientDataError {
    #[error("Invalid JWT: {0}")]
    InvalidJwt(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jwt(payload: &str) -> String {
        format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(payload))
    }

    #[test]
    fn a_picture_is_only_copied_if_it_has_to_be() {
        let read = |json| serde_json::from_str::<ClientDataPayload>(json).unwrap().skin_data.unwrap().0;
        assert!(matches!(read(r#"{"SkinData":"AB+/"}"#), Cow::Borrowed("AB+/")));
        assert!(matches!(read(r#"{"SkinData":"AB+\/"}"#), Cow::Owned(text) if text == "AB+/"));
        assert_eq!(
            parse_client_data(&jwt(r#"{"SkinData":"AB+\/","CapeData":null}"#)).unwrap().skin.skin_data,
            [0, 31, 191]
        );
    }

    #[test]
    fn reads_text_that_needs_the_base64url_digits() {
        let token = jwt(r#"{"DeviceModel":"~~~???ÿÿÿ"}"#);
        assert!(token.contains('-') && token.contains('_'), "{token}");
        assert_eq!(parse_client_data(&token).unwrap().device_model, "~~~???ÿÿÿ");
    }

    #[test]
    fn reads_the_geometry_of_a_skin() {
        let encode = |text| base64::engine::general_purpose::STANDARD.encode(text);
        let token = jwt(&format!(
            r#"{{"SkinResourcePatch":"{}","SkinGeometryData":"{}"}}"#,
            encode("patch"),
            encode("geometry")
        ));
        let skin = parse_client_data(&token).unwrap().skin;
        assert_eq!((skin.skin_resource_patch.as_str(), skin.geometry_data.as_str()), ("patch", "geometry"));
    }

    #[test]
    fn only_the_name_of_a_language_is_one() {
        let language =
            |code: &str| parse_client_data(&jwt(&format!(r#"{{"LanguageCode":"{code}"}}"#))).unwrap().language_code;
        for code in ["de_DE", "nb_NO", "fil_PHL"] {
            assert_eq!(language(code), code);
        }
        for code in ["", "de", "de_", "d_DE", "de_DE_1", "../en_US", "en_US/x", "de-DE", "e1_US"] {
            assert_eq!(language(code), "en_US", "{code}");
        }
        assert_eq!(parse_client_data(&jwt("{}")).unwrap().language_code, "en_US");
    }

    #[test]
    fn waterdog_needs_an_address_and_an_xuid() {
        let waterdog = |fields: &str| parse_client_data(&jwt(fields)).unwrap().waterdog;
        let identity = WaterdogIdentity { ip: [1, 2, 3, 4].into(), xuid: "123".to_string() };
        assert_eq!(waterdog(r#"{"Waterdog_IP":"1.2.3.4","Waterdog_XUID":"123"}"#), Some(identity));
        assert_eq!(waterdog(r#"{"Waterdog_IP":"1.2.3.4","Waterdog_XUID":" "}"#), None);
        assert_eq!(waterdog(r#"{"Waterdog_XUID":"123"}"#), None);
        assert_eq!(waterdog("{}"), None);
    }

    #[test]
    fn reads_a_skin_with_and_without_padding() {
        // The size of a classic skin, whose base64 ends with padding
        let padded = base64::engine::general_purpose::STANDARD.encode(vec![7; 64 * 64 * 4]);
        assert!(padded.ends_with("=="));
        for skin in [padded.as_str(), padded.trim_end_matches('=')] {
            let token = jwt(&format!(r#"{{"SkinData":"{skin}"}}"#));
            assert_eq!(parse_client_data(&token).unwrap().skin.skin_data, vec![7; 64 * 64 * 4]);
        }
    }

    #[test]
    fn test_device_os_from_i32() {
        assert_eq!(DeviceOS::from_i32(1), DeviceOS::Android);
        assert_eq!(DeviceOS::from_i32(7), DeviceOS::Win10);
        assert_eq!(DeviceOS::from_i32(12), DeviceOS::NintendoSwitch);
        assert_eq!(DeviceOS::from_i32(99), DeviceOS::Unknown);
    }

    #[test]
    fn test_input_mode_from_i32() {
        assert_eq!(InputMode::from_i32(1), InputMode::Keyboard);
        assert_eq!(InputMode::from_i32(2), InputMode::Touch);
        assert_eq!(InputMode::from_i32(3), InputMode::Controller);
        assert_eq!(InputMode::from_i32(99), InputMode::Unknown);
    }

    #[test]
    fn test_ui_profile_from_i32() {
        assert_eq!(UIProfile::from_i32(0), UIProfile::Classic);
        assert_eq!(UIProfile::from_i32(1), UIProfile::Pocket);
        assert_eq!(UIProfile::from_i32(99), UIProfile::Classic);
    }

    #[test]
    fn test_device_os_display_name() {
        assert_eq!(DeviceOS::Win10.display_name(), "Windows");
        assert_eq!(DeviceOS::NintendoSwitch.display_name(), "Switch");
        assert_eq!(DeviceOS::PlayStation.display_name(), "PlayStation");
    }
}
