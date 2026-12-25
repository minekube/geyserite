//! Ported from: org/geysermc/geyser/GeyserLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserLogger.java

/// Logs messages that are already text. The program decides where they go.
pub struct GeyserLogger;

impl GeyserLogger {
    pub fn error(&self, message: &str) {
        tracing::error!("{message}");
    }

    pub fn warning(&self, message: &str) {
        tracing::warn!("{message}");
    }

    pub fn info(&self, message: &str) {
        tracing::info!("{message}");
    }

    pub fn debug(&self, message: &str) {
        tracing::debug!("{message}");
    }

    pub fn is_debug(&self) -> bool {
        tracing::enabled!(tracing::Level::DEBUG)
    }
}
