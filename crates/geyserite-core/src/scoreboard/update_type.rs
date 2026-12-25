//! Ported from: org/geysermc/geyser/scoreboard/UpdateType.java

/// What has to be sent for a display slot. A removed slot is dropped, so it has no type here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateType {
    /// Bedrock doesn't know the objective yet
    Add,
    /// The objective changed, so it's sent again with all of its scores
    Update,
    Nothing,
}
