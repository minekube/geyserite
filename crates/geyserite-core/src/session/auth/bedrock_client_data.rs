//! Bedrock client data from login
//!
//! Ported from: org/geysermc/geyser/session/auth/BedrockClientData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/auth/BedrockClientData.java
//!
//! Contains client information sent during Bedrock login, including
//! device info, skin data, and player preferences.

use uuid::Uuid;

/// Device operating system types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum DeviceOs {
    #[default]
    Unknown = 0,
    Android = 1,
    Ios = 2,
    Osx = 3,
    Amazon = 4,
    GearVr = 5,
    Hololens = 6,
    Win10 = 7,
    Win32 = 8,
    Dedicated = 9,
    Tvos = 10,
    Orbis = 11,  // PlayStation
    Nx = 12,     // Nintendo Switch
    Xbox = 13,
    WindowsPhone = 14,
    Linux = 15,
}

impl DeviceOs {
    /// Get from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            1 => Self::Android,
            2 => Self::Ios,
            3 => Self::Osx,
            4 => Self::Amazon,
            5 => Self::GearVr,
            6 => Self::Hololens,
            7 => Self::Win10,
            8 => Self::Win32,
            9 => Self::Dedicated,
            10 => Self::Tvos,
            11 => Self::Orbis,
            12 => Self::Nx,
            13 => Self::Xbox,
            14 => Self::WindowsPhone,
            15 => Self::Linux,
            _ => Self::Unknown,
        }
    }

    /// Get a friendly name for the OS
    pub fn friendly_name(&self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Android => "Android",
            Self::Ios => "iOS",
            Self::Osx => "macOS",
            Self::Amazon => "Amazon",
            Self::GearVr => "Gear VR",
            Self::Hololens => "HoloLens",
            Self::Win10 => "Windows 10/11",
            Self::Win32 => "Windows",
            Self::Dedicated => "Dedicated Server",
            Self::Tvos => "tvOS",
            Self::Orbis => "PlayStation",
            Self::Nx => "Nintendo Switch",
            Self::Xbox => "Xbox",
            Self::WindowsPhone => "Windows Phone",
            Self::Linux => "Linux",
        }
    }
}

/// Input mode preference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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
    /// Get from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            1 => Self::Keyboard,
            2 => Self::Touch,
            3 => Self::Controller,
            4 => Self::MotionController,
            _ => Self::Unknown,
        }
    }
}

/// UI profile preference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum UiProfile {
    #[default]
    Classic = 0,
    Pocket = 1,
}

impl UiProfile {
    /// Get from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            1 => Self::Pocket,
            _ => Self::Classic,
        }
    }
}

/// Bedrock client data from login JWT
#[derive(Debug, Clone)]
pub struct BedrockClientData {
    /// Game version string
    pub game_version: String,
    /// Server address the client connected to
    pub server_address: String,
    /// Player username
    pub username: String,
    /// Language code (e.g., "en_US")
    pub language_code: String,

    // Skin data
    /// Skin ID
    pub skin_id: String,
    /// Raw skin image data (base64 decoded)
    pub skin_data: Vec<u8>,
    /// Skin image height
    pub skin_image_height: i32,
    /// Skin image width
    pub skin_image_width: i32,
    /// Cape ID
    pub cape_id: String,
    /// Raw cape image data
    pub cape_data: Vec<u8>,
    /// Cape image height
    pub cape_image_height: i32,
    /// Cape image width
    pub cape_image_width: i32,
    /// Whether cape shows on classic skin
    pub cape_on_classic_skin: bool,
    /// Skin geometry name (from SkinResourcePatch)
    pub geometry_name: Vec<u8>,
    /// Skin geometry data
    pub geometry_data: Vec<u8>,
    /// Whether this is a persona skin
    pub persona_skin: bool,
    /// Whether this is a premium skin
    pub premium_skin: bool,

    // Device info
    /// Device unique ID
    pub device_id: String,
    /// Device model name
    pub device_model: String,
    /// Device operating system
    pub device_os: DeviceOs,
    /// UI profile preference
    pub ui_profile: UiProfile,
    /// GUI scale
    pub gui_scale: i32,
    /// Current input mode
    pub current_input_mode: InputMode,
    /// Default input mode
    pub default_input_mode: InputMode,
    /// Platform online ID
    pub platform_online_id: String,
    /// Platform offline ID
    pub platform_offline_id: String,
    /// Self signed ID
    pub self_signed_id: Uuid,
    /// Client random ID
    pub client_random_id: i64,

    // Additional skin info
    /// Arm size ("wide" or "slim")
    pub arm_size: String,
    /// Skin animation data JSON
    pub skin_animation_data: String,
    /// Skin color
    pub skin_color: String,
    /// Whether using third party name only
    pub third_party_name_only: bool,
    /// PlayFab ID
    pub play_fab_id: String,

    /// Original JWT string (for forwarding)
    pub original_string: Option<String>,
}

impl BedrockClientData {
    /// Create a new empty client data
    pub fn new() -> Self {
        Self {
            game_version: String::new(),
            server_address: String::new(),
            username: String::new(),
            language_code: "en_US".to_string(),
            skin_id: String::new(),
            skin_data: Vec::new(),
            skin_image_height: 0,
            skin_image_width: 0,
            cape_id: String::new(),
            cape_data: Vec::new(),
            cape_image_height: 0,
            cape_image_width: 0,
            cape_on_classic_skin: false,
            geometry_name: Vec::new(),
            geometry_data: Vec::new(),
            persona_skin: false,
            premium_skin: false,
            device_id: String::new(),
            device_model: String::new(),
            device_os: DeviceOs::Unknown,
            ui_profile: UiProfile::Classic,
            gui_scale: 0,
            current_input_mode: InputMode::Unknown,
            default_input_mode: InputMode::Unknown,
            platform_online_id: String::new(),
            platform_offline_id: String::new(),
            self_signed_id: Uuid::nil(),
            client_random_id: 0,
            arm_size: String::new(),
            skin_animation_data: String::new(),
            skin_color: String::new(),
            third_party_name_only: false,
            play_fab_id: String::new(),
            original_string: None,
        }
    }

    /// Get device OS with fallback
    pub fn device_os(&self) -> DeviceOs {
        self.device_os
    }

    /// Get current input mode with fallback
    pub fn current_input_mode(&self) -> InputMode {
        self.current_input_mode
    }

    /// Get default input mode with fallback
    pub fn default_input_mode(&self) -> InputMode {
        self.default_input_mode
    }

    /// Get UI profile with fallback
    pub fn ui_profile(&self) -> UiProfile {
        self.ui_profile
    }

    /// Check if skin data is present
    pub fn has_skin(&self) -> bool {
        !self.skin_data.is_empty() && self.skin_image_width > 0 && self.skin_image_height > 0
    }

    /// Check if cape data is present
    pub fn has_cape(&self) -> bool {
        !self.cape_data.is_empty() && self.cape_image_width > 0 && self.cape_image_height > 0
    }
}

impl Default for BedrockClientData {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_os() {
        assert_eq!(DeviceOs::from_ordinal(7), DeviceOs::Win10);
        assert_eq!(DeviceOs::from_ordinal(12), DeviceOs::Nx);
        assert_eq!(DeviceOs::from_ordinal(99), DeviceOs::Unknown);
    }

    #[test]
    fn test_device_os_names() {
        assert_eq!(DeviceOs::Win10.friendly_name(), "Windows 10/11");
        assert_eq!(DeviceOs::Nx.friendly_name(), "Nintendo Switch");
    }

    #[test]
    fn test_input_mode() {
        assert_eq!(InputMode::from_ordinal(1), InputMode::Keyboard);
        assert_eq!(InputMode::from_ordinal(2), InputMode::Touch);
    }

    #[test]
    fn test_ui_profile() {
        assert_eq!(UiProfile::from_ordinal(0), UiProfile::Classic);
        assert_eq!(UiProfile::from_ordinal(1), UiProfile::Pocket);
    }

    #[test]
    fn test_client_data() {
        let data = BedrockClientData::new();
        assert!(!data.has_skin());
        assert!(!data.has_cape());
        assert_eq!(data.device_os(), DeviceOs::Unknown);
    }
}
