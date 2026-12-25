//! Standalone logger implementation
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java
//!
//! This logger uses the `tracing` crate for output and implements both
//! GeyserLogger and GeyserCommandSource traits.
//!
//! Java also completes commands with the tab key, through SimpleTerminalConsole.

use geyserite_core::command::{CommandRegistry, CommandSource, GeyserCommandSource};
use geyserite_core::GeyserLogger;
use geyserite_core::session::GeyserSession;
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::{debug, error, info, warn};

/// Logger implementation for standalone Geyser
///
/// Provides logging functionality using the `tracing` crate and implements
/// the GeyserLogger and GeyserCommandSource traits for integration with
/// the Geyser command system.
///
/// # Usage
///
/// The logger is created during bootstrap initialization:
///
/// ```ignore
/// let logger = GeyserStandaloneLogger::new(config.debug_mode);
/// ```
///
/// Log level changes via `set_debug()` update the internal flag. The actual
/// tracing subscriber filter level is controlled by the subscriber configuration
/// in main.rs. For dynamic log level changes at runtime, the subscriber would
/// need to be configured with `tracing_subscriber::reload`.
pub struct GeyserStandaloneLogger {
    /// Tracks whether debug mode is enabled
    ///
    /// This flag is used by `is_debug()` to report the current debug state.
    /// The actual log filtering is handled by the tracing subscriber.
    debug_enabled: AtomicBool,
}

impl GeyserStandaloneLogger {
    /// Creates a new standalone logger
    ///
    /// # Arguments
    ///
    /// * `debug_enabled` - Whether debug logging should be enabled initially
    ///
    /// # Returns
    ///
    /// A new `GeyserStandaloneLogger` instance
    pub fn new(debug_enabled: bool) -> Self {
        Self {
            debug_enabled: AtomicBool::new(debug_enabled),
        }
    }

    /// Runs the commands that are typed into the console, on a thread of its own because reading
    /// from it blocks. Without a console, such as in a container, the thread ends at once.
    pub fn start(self, commands: CommandRegistry) -> std::io::Result<()> {
        std::thread::Builder::new().name("Console".to_string()).spawn(move || {
            self.run_commands(std::io::stdin().lock(), &commands);
        })?;
        Ok(())
    }

    fn run_commands(&self, input: impl BufRead, commands: &CommandRegistry) {
        // Input that isn't text ends it as well
        for line in input.lines().map_while(Result::ok) {
            commands.run_command(self, line.trim());
        }
    }
}

impl GeyserLogger for GeyserStandaloneLogger {
    fn severe(&self, message: &str) {
        error!("SEVERE: {}", message);
    }

    fn severe_with_error(&self, message: &str, error: &dyn std::error::Error) {
        error!("SEVERE: {} - {:?}", message, error);
    }

    fn error(&self, message: &str) {
        error!("{}", message);
    }

    fn error_with_error(&self, message: &str, error: &dyn std::error::Error) {
        error!("{} - {:?}", message, error);
    }

    fn warning(&self, message: &str) {
        warn!("{}", message);
    }

    fn info(&self, message: &str) {
        info!("{}", message);
    }

    fn debug(&self, message: &str) {
        debug!("{}", message);
    }

    fn set_debug(&mut self, debug: bool) {
        self.debug_enabled.store(debug, Ordering::SeqCst);
        // The Java implementation uses Log4j's Configurator.setLevel() to change
        // the log level at runtime. With tracing, runtime log level changes require
        // the subscriber to be configured with tracing_subscriber::reload::Layer.
        //
        // The current main.rs setup uses a static FmtSubscriber. To enable dynamic
        // log level changes, it would need to be refactored to use:
        //
        //   let (filter, reload_handle) = reload::Layer::new(LevelFilter::INFO);
        //   let subscriber = tracing_subscriber::registry().with(filter).with(fmt_layer);
        //   tracing::subscriber::set_global_default(subscriber);
        //
        // Then set_debug could call: reload_handle.modify(|f| *f = new_level)
        //
        // For now, the debug flag tracks the intended state. Debug messages are
        // still logged via tracing::debug!() and will appear if the subscriber
        // was initialized with DEBUG level (--debug flag).
        if debug {
            info!("Debug logging enabled");
        } else {
            info!("Debug logging disabled");
        }
    }

    fn is_debug(&self) -> bool {
        self.debug_enabled.load(Ordering::SeqCst)
    }
}

impl CommandSource for GeyserStandaloneLogger {
    fn name(&self) -> String {
        "CONSOLE".to_string()
    }

    fn send_message(&self, message: &str) {
        info!("{}", message);
    }

    fn is_console(&self) -> bool {
        true
    }

    fn locale(&self) -> String {
        // Console uses default locale (en_us)
        "en_us".to_string()
    }

    fn has_permission(&self, _: &str) -> bool {
        // Matches Java: GeyserLogger.hasPermission() default always returns true -
        // console has all permissions
        true
    }
}

impl GeyserCommandSource for GeyserStandaloneLogger {
    fn connection(&self) -> Option<Arc<GeyserSession>> {
        // Console has no connection
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logger_creation() {
        let logger = GeyserStandaloneLogger::new(false);
        assert!(!logger.is_debug());
        assert!(logger.is_console());
        assert_eq!(logger.name(), "CONSOLE");
    }

    #[test]
    fn typed_commands_are_run() {
        struct Count(Arc<std::sync::Mutex<Vec<String>>>);
        impl geyserite_core::command::GeyserCommand for Count {
            fn name(&self) -> &str {
                "count"
            }
            fn description(&self) -> &str {
                ""
            }
            fn permission(&self) -> &str {
                "geyser.command.count"
            }
            fn execute(&self, source: &dyn GeyserCommandSource, args: &[&str]) {
                assert!(source.is_console());
                self.0.lock().unwrap().push(args.join("+"));
            }
        }
        let runs = Arc::default();
        let commands = CommandRegistry::new();
        commands.register(Arc::new(Count(Arc::clone(&runs))));
        let input = "geyser count a b\n\nsomething else\n  geyser count  \n";
        GeyserStandaloneLogger::new(false).run_commands(input.as_bytes(), &commands);
        assert_eq!(*runs.lock().unwrap(), ["a+b", ""]);
    }

    #[test]
    fn test_debug_toggle() {
        let mut logger = GeyserStandaloneLogger::new(false);
        assert!(!logger.is_debug());

        logger.set_debug(true);
        assert!(logger.is_debug());

        logger.set_debug(false);
        assert!(!logger.is_debug());
    }

    #[test]
    fn test_console_permissions() {
        let logger = GeyserStandaloneLogger::new(false);
        assert!(logger.has_permission("any.permission"));
        assert!(logger.has_permission("geyser.command.help"));
    }
}
