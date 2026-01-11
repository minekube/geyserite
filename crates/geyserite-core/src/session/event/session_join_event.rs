//! Session join event
//!
//! Ported from: org/geysermc/geyser/session/event/SessionJoinEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/event/SessionJoinEvent.java

use crate::session::GeyserSession;

/// Session join event
///
/// Ported from: org/geysermc/geyser/session/event/SessionJoinEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/event/SessionJoinEvent.java
#[derive(Debug)]
pub struct SessionJoinEvent<'a> {
    pub session: &'a GeyserSession,
}

impl<'a> SessionJoinEvent<'a> {
    pub fn new(session: &'a GeyserSession) -> Self {
        Self { session }
    }
}
