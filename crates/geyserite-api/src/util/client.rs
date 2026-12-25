//! What a Bedrock client says about itself
//!
//! Ported from: org/geysermc/api/util/BedrockPlatform.java
//! Ported from: org/geysermc/api/util/InputMode.java
//! Ported from: org/geysermc/api/util/UiProfile.java

use std::fmt;

/// The device or system the client runs on
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BedrockPlatform {
    #[default]
    Unknown,
    Google,
    Ios,
    Osx,
    Amazon,
    GearVr,
    Hololens,
    Uwp,
    Win32,
    Dedicated,
    TvOs,
    Ps4,
    Nx,
    Xbox,
    WindowsPhone,
    Linux,
}

impl BedrockPlatform {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Google => "Android",
            Self::Ios => "iOS",
            Self::Osx => "macOS",
            Self::Amazon => "Amazon",
            Self::GearVr => "Gear VR",
            Self::Hololens => "Hololens",
            Self::Uwp => "Windows",
            Self::Win32 => "Windows x86",
            Self::Dedicated => "Dedicated",
            Self::TvOs => "Apple TV",
            Self::Ps4 => "PlayStation",
            Self::Nx => "Switch",
            Self::Xbox => "Xbox",
            Self::WindowsPhone => "Windows Phone",
            Self::Linux => "Linux",
        }
    }
}

impl fmt::Display for BedrockPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// What the player plays with right now
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum InputMode {
    #[default]
    Unknown,
    KeyboardMouse,
    Touch,
    Controller,
    Vr,
}

/// The look of the menus
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiProfile {
    /// Like on Java
    #[default]
    Classic,
    /// For small screens
    Pocket,
}
