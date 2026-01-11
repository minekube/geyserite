//! Dialog tag
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogTag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogTag.java

/// Dialog tag for NPC dialogs
///
/// Ported from: org/geysermc/geyser/session/dialog/DialogTag.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogTag.java
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DialogTag {
    Command,
    Url,
}
