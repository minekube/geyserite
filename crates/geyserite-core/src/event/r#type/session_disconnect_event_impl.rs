//! Session disconnect event implementation
//!
//! Ported from: org/geysermc/geyser/event/type/SessionDisconnectEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/SessionDisconnectEventImpl.java

/// Implementation of the SessionDisconnectEvent
///
/// Stores both the structured disconnect reason and the translated string reason.
///
/// Ported from: org/geysermc/geyser/event/type/SessionDisconnectEventImpl.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/SessionDisconnectEventImpl.java
#[derive(Debug, Clone)]
pub struct SessionDisconnectEventImpl {
    /// The disconnect reason (as a formatted string)
    reason: String,
    /// Whether the disconnect is from the Java server side
    java_disconnect: bool,
}

impl SessionDisconnectEventImpl {
    /// Create a new session disconnect event
    pub fn new(reason: String, java_disconnect: bool) -> Self {
        Self {
            reason: crate::translator::text::convert_to_plain_text(&reason),
            java_disconnect,
        }
    }

    /// Get the disconnect reason
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Check if the disconnect originated from the Java server
    pub fn is_java_disconnect(&self) -> bool {
        self.java_disconnect
    }
}

#[cfg(test)]
mod tests {
    use super::SessionDisconnectEventImpl;

    #[test]
    fn disconnect_event_reason_is_plain_text() {
        let event = SessionDisconnectEventImpl::new("§cDisconnected §lnow".to_string(), true);
        assert_eq!(event.reason(), "Disconnected now");
    }
}
