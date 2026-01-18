//! Scoreboard data types
//!
//! Ported from:
//! - org/geysermc/mcprotocollib/protocol/data/game/scoreboard/ScoreboardPosition.java
//! - org/geysermc/mcprotocollib/protocol/data/game/chat/numbers/NumberFormat.java
//! - org/geysermc/mcprotocollib/protocol/data/game/chat/numbers/BlankFormat.java
//! - org/geysermc/mcprotocollib/protocol/data/game/chat/numbers/FixedFormat.java
//! - org/geysermc/mcprotocollib/protocol/data/game/chat/numbers/StyledFormat.java
//!
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game

use nbtx::Value as NbtValue;

/// Scoreboard display position
///
/// Indicates where a scoreboard should be displayed on the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum ScoreboardPosition {
    /// In the player list (tab menu)
    #[default]
    PlayerList = 0,
    /// Sidebar display
    Sidebar = 1,
    /// Below player names
    BelowName = 2,
    /// Team-specific sidebar colors
    SidebarTeamBlack = 3,
    SidebarTeamDarkBlue = 4,
    SidebarTeamDarkGreen = 5,
    SidebarTeamDarkAqua = 6,
    SidebarTeamDarkRed = 7,
    SidebarTeamDarkPurple = 8,
    SidebarTeamGold = 9,
    SidebarTeamGray = 10,
    SidebarTeamDarkGray = 11,
    SidebarTeamBlue = 12,
    SidebarTeamGreen = 13,
    SidebarTeamAqua = 14,
    SidebarTeamRed = 15,
    SidebarTeamLightPurple = 16,
    SidebarTeamYellow = 17,
    SidebarTeamWhite = 18,
}

impl ScoreboardPosition {
    /// All scoreboard positions in order
    pub const VALUES: [ScoreboardPosition; 19] = [
        ScoreboardPosition::PlayerList,
        ScoreboardPosition::Sidebar,
        ScoreboardPosition::BelowName,
        ScoreboardPosition::SidebarTeamBlack,
        ScoreboardPosition::SidebarTeamDarkBlue,
        ScoreboardPosition::SidebarTeamDarkGreen,
        ScoreboardPosition::SidebarTeamDarkAqua,
        ScoreboardPosition::SidebarTeamDarkRed,
        ScoreboardPosition::SidebarTeamDarkPurple,
        ScoreboardPosition::SidebarTeamGold,
        ScoreboardPosition::SidebarTeamGray,
        ScoreboardPosition::SidebarTeamDarkGray,
        ScoreboardPosition::SidebarTeamBlue,
        ScoreboardPosition::SidebarTeamGreen,
        ScoreboardPosition::SidebarTeamAqua,
        ScoreboardPosition::SidebarTeamRed,
        ScoreboardPosition::SidebarTeamLightPurple,
        ScoreboardPosition::SidebarTeamYellow,
        ScoreboardPosition::SidebarTeamWhite,
    ];

    /// Create from numeric ID
    pub fn from_id(id: u8) -> Option<Self> {
        Self::VALUES.get(id as usize).copied()
    }

    /// Get the numeric ID
    pub fn id(&self) -> u8 {
        *self as u8
    }
}

impl TryFrom<u8> for ScoreboardPosition {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_id(value).ok_or(())
    }
}

impl From<ScoreboardPosition> for u8 {
    fn from(value: ScoreboardPosition) -> Self {
        value.id()
    }
}

/// Number format type for scoreboard scores
///
/// Determines how a score value is displayed to players.
#[derive(Debug, Clone, PartialEq)]
pub enum NumberFormat {
    /// Show nothing (blank)
    Blank,
    /// Show a fixed text component instead of the number
    Fixed {
        /// The text component to display (JSON serialized)
        value: String,
    },
    /// Style the number with NBT styling data
    Styled {
        /// NBT map containing style information
        style: NbtValue,
    },
}

impl Default for NumberFormat {
    fn default() -> Self {
        NumberFormat::Blank
    }
}

impl NumberFormat {
    /// Create a blank format (show nothing)
    pub fn blank() -> Self {
        NumberFormat::Blank
    }

    /// Create a fixed format with the given component
    pub fn fixed(value: impl Into<String>) -> Self {
        NumberFormat::Fixed { value: value.into() }
    }

    /// Create a styled format with the given NBT style
    pub fn styled(style: NbtValue) -> Self {
        NumberFormat::Styled { style }
    }

    /// Check if this is a blank format
    pub fn is_blank(&self) -> bool {
        matches!(self, NumberFormat::Blank)
    }

    /// Check if this is a fixed format
    pub fn is_fixed(&self) -> bool {
        matches!(self, NumberFormat::Fixed { .. })
    }

    /// Check if this is a styled format
    pub fn is_styled(&self) -> bool {
        matches!(self, NumberFormat::Styled { .. })
    }

    /// Get the format type ID for serialization
    pub fn type_id(&self) -> u8 {
        match self {
            NumberFormat::Blank => 0,
            NumberFormat::Styled { .. } => 1,
            NumberFormat::Fixed { .. } => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scoreboard_position_from_id() {
        assert_eq!(ScoreboardPosition::from_id(0), Some(ScoreboardPosition::PlayerList));
        assert_eq!(ScoreboardPosition::from_id(1), Some(ScoreboardPosition::Sidebar));
        assert_eq!(ScoreboardPosition::from_id(2), Some(ScoreboardPosition::BelowName));
        assert_eq!(ScoreboardPosition::from_id(18), Some(ScoreboardPosition::SidebarTeamWhite));
        assert_eq!(ScoreboardPosition::from_id(19), None);
    }

    #[test]
    fn test_scoreboard_position_id() {
        assert_eq!(ScoreboardPosition::PlayerList.id(), 0);
        assert_eq!(ScoreboardPosition::Sidebar.id(), 1);
        assert_eq!(ScoreboardPosition::BelowName.id(), 2);
        assert_eq!(ScoreboardPosition::SidebarTeamWhite.id(), 18);
    }

    #[test]
    fn test_number_format_variants() {
        let blank = NumberFormat::blank();
        assert!(blank.is_blank());
        assert_eq!(blank.type_id(), 0);

        let fixed = NumberFormat::fixed("test");
        assert!(fixed.is_fixed());
        assert_eq!(fixed.type_id(), 2);

        let styled = NumberFormat::styled(NbtValue::Compound(Default::default()));
        assert!(styled.is_styled());
        assert_eq!(styled.type_id(), 1);
    }
}
