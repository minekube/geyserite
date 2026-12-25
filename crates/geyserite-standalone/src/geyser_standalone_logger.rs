//! Writes the log to the terminal and to `logs/latest.log`.
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java
//! The formats and when a new file begins are in `bootstrap/standalone/src/main/resources/log4j2.xml`.

use std::fmt::{Debug, Write as _};
use std::io::{IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local};
use geyserite_core::text::{strip_color, to_ansi};
use parking_lot::Mutex;
use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{reload, EnvFilter, Registry};

use crate::log_file::LogFile;
use crate::printing::{Printer, Printing};

/// How much of NetherNet to log, whatever the config says. Java reads it from the system property
/// `geyserNetherNetLogLevel`.
const NETHERNET_LOG_LEVEL: &str = "GEYSER_NETHERNET_LOG_LEVEL";
/// What the level is for: NetherNet's own logs and the library that does WebRTC.
const NETHERNET_MODULES: [&str; 3] =
    ["bedrock_protocol_rs::network::nethernet", "bedrock_protocol_rs::network::external_signaling", "str0m"];

/// The longest message, in bytes. A Java server can make some as large as its packets, and programs that
/// read our output line by line give up at a line that is too long for them.
const MESSAGE_LIMIT: usize = 16 * 1024;
/// How long the end of the program waits for whoever reads the last lines.
const LAST_LINES: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub struct GeyserStandaloneLogger {
    filter: reload::Handle<EnvFilter, Registry>,
    printing: Printing,
    log_file: Option<PathBuf>,
}

struct Output {
    printing: Printing,
    colored: bool,
    file: Option<LogFile>,
}

struct LogLayer(Arc<Mutex<Output>>);

impl GeyserStandaloneLogger {
    /// Everything that is logged from now on goes through this.
    pub fn install(folder: &Path) -> std::io::Result<Self> {
        let file = LogFile::open(&folder.join("logs"), Local::now());
        let failed = file.as_ref().err().map(ToString::to_string);
        let file = file.ok();
        let log_file = file.as_ref().map(|file| file.path().to_owned());
        let printing = Printing::start(Box::new(|line| {
            // Nobody is there to read it if this fails
            let _ = writeln!(std::io::stdout(), "{line}");
        }))?;
        let output = Arc::new(Mutex::new(Output {
            printing: printing.clone(),
            colored: std::io::stdout().is_terminal(),
            file,
        }));
        let (filter, handle) = reload::Layer::new(filter(false, false, None));
        tracing_subscriber::registry().with(filter).with(LogLayer(output)).init();
        if let Some(error) = failed {
            tracing::warn!("There will be no log file: {error}");
        }
        Ok(Self { filter: handle, printing, log_file })
    }

    pub fn set_debug(&self, debug: bool, nethernet: bool) {
        let given = std::env::var(NETHERNET_LOG_LEVEL).ok();
        let level = given.as_deref().and_then(nethernet_level);
        // It only fails after the end of the subscriber, which is never dropped
        let _ = self.filter.reload(filter(debug, nethernet, level));
        match (given, level) {
            (Some(_), Some(level)) => tracing::info!("NetherNet log level set from {NETHERNET_LOG_LEVEL}: {level}"),
            (Some(given), None) => tracing::warn!(
                "Invalid {NETHERNET_LOG_LEVEL} \"{given}\", expected OFF, ERROR, WARN, INFO, DEBUG or TRACE"
            ),
            (None, _) => {}
        }
    }

    pub fn log_file(&self) -> Option<PathBuf> {
        self.log_file.clone()
    }

    pub fn print_with(&self, print: Printer) {
        self.printing.print_with(print);
    }

    /// Prints what is left, before the program ends.
    pub fn finish(&self) {
        self.printing.finish(LAST_LINES);
    }
}

/// `RUST_LOG` goes before the config. Libraries log too much for the debug mode.
fn filter(debug: bool, nethernet: bool, level: Option<LevelFilter>) -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(directives(debug, nethernet, level)))
}

/// Ported from: org/cloudburstmc/netty/util/nethernet/NetherNetLogging.java
fn nethernet_level(name: &str) -> Option<LevelFilter> {
    Some(match name.trim().to_ascii_uppercase().as_str() {
        "OFF" => LevelFilter::OFF,
        "ERROR" => LevelFilter::ERROR,
        "WARN" => LevelFilter::WARN,
        "INFO" => LevelFilter::INFO,
        "DEBUG" => LevelFilter::DEBUG,
        "TRACE" | "ALL" => LevelFilter::TRACE,
        _ => return None,
    })
}

/// `level` goes before the config for everything about NetherNet.
fn directives(debug: bool, nethernet: bool, level: Option<LevelFilter>) -> String {
    let mut directives = "info".to_string();
    if debug {
        directives += ",geyserite=debug,geyserite_api=debug,geyserite_core=debug,geyserite_protocol_java=debug,\
             bedrock_protocol_rs=debug";
    }
    if nethernet {
        directives += ",geyserite_core::network=debug";
    }
    match level.or(nethernet.then_some(LevelFilter::DEBUG)) {
        Some(level) => directives.extend(NETHERNET_MODULES.map(|module| format!(",{module}={level}"))),
        // The library stays out of the way
        None => directives += ",str0m=warn",
    }
    directives
}

impl<S: Subscriber> Layer<S> for LogLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut message = Message::default();
        event.record(&mut message);
        self.0.lock().write(*event.metadata().level(), &message.finish(), Local::now());
    }
}

impl Output {
    fn write(&mut self, level: Level, message: &str, now: DateTime<Local>) {
        let time = now.format("%H:%M:%S");
        self.printing.print(if self.colored {
            format!("[{time} {}] {}\x1b[0m", colored(level), to_ansi(message))
        } else {
            format!("[{time} {level}] {}", strip_color(message))
        });
        if let Some(file) = &mut self.file {
            let thread = std::thread::current();
            let thread = thread.name().unwrap_or("unnamed");
            let line = format!("[{} {thread}/{level}] {}\n", now.format("%H:%M:%S%.3f"), strip_color(message));
            if let Err(error) = file.write(&line, now) {
                self.file = None;
                self.printing.print(format!("[{time} {}] The log file ends here: {error}", Level::ERROR));
            }
        }
    }
}

fn colored(level: Level) -> String {
    let color = match level {
        Level::ERROR => "31",
        Level::WARN => "1;33",
        Level::INFO => "1;36",
        Level::DEBUG => "32",
        Level::TRACE => "37",
    };
    format!("\x1b[{color}m{level}\x1b[0m")
}

/// The text of an event, followed by its fields.
#[derive(Default)]
struct Message {
    text: Limited,
    fields: Limited,
}

/// The beginning of a text. The rest is never in memory.
#[derive(Default)]
struct Limited {
    text: String,
    /// How many bytes are not in it
    missing: usize,
}

impl std::fmt::Write for Limited {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let mut end = if self.missing > 0 { 0 } else { text.len().min(MESSAGE_LIMIT - self.text.len()) };
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.text.push_str(&text[..end]);
        self.missing += text.len() - end;
        Ok(())
    }
}

impl Message {
    /// Control characters would let players change what the terminal shows.
    fn finish(self) -> String {
        let Self { text: mut message, fields } = self;
        // Writing to a string cannot fail
        let _ = message.write_str(&fields.text);
        let missing = message.missing + fields.missing;
        let mut message = message.text;
        message.retain(|character| !character.is_control() || matches!(character, '\n' | '\t'));
        if missing > 0 {
            let _ = write!(message, "... ({missing} more bytes)");
        }
        message
    }
}

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        // Writing to a string cannot fail
        let _ = match field.name() {
            "message" => write!(self.text, "{value:?}"),
            name => write!(self.fields, " {name}={value:?}"),
        };
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.record_debug(field, &format_args!("{value}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is printed and what is in the file afterwards.
    fn logged(colored: bool, log: impl FnOnce()) -> (Vec<String>, String) {
        let folder = tempfile::tempdir().unwrap();
        let printed = Arc::new(Mutex::new(Vec::new()));
        let lines = printed.clone();
        let printing = Printing::start(Box::new(move |line| lines.lock().push(line))).unwrap();
        let output = Output {
            printing: printing.clone(),
            colored,
            file: Some(LogFile::open(folder.path(), Local::now()).unwrap()),
        };
        let subscriber = tracing_subscriber::registry().with(LogLayer(Arc::new(Mutex::new(output))));
        tracing::subscriber::with_default(subscriber, log);
        printing.finish(Duration::from_secs(10));
        let file = std::fs::read_to_string(folder.path().join("latest.log")).unwrap();
        let printed = printed.lock().clone();
        (printed, file)
    }

    #[test]
    fn nethernet_can_be_debugged_on_its_own() {
        for (debug, nethernet) in [(false, false), (false, true), (true, false), (true, true)] {
            for level in [None, Some(LevelFilter::OFF), Some(LevelFilter::TRACE)] {
                EnvFilter::try_new(directives(debug, nethernet, level)).unwrap();
            }
        }
        assert_eq!(directives(false, false, None), "info,str0m=warn");
        let nethernet = directives(false, true, None);
        assert!(nethernet.contains("str0m=debug") && !nethernet.contains("geyserite_api"));
    }

    #[test]
    fn the_environment_decides_what_nethernet_logs() {
        for (name, level) in [(" debug ", Some(LevelFilter::DEBUG)), ("ALL", Some(LevelFilter::TRACE)), ("loud", None), ("", None)] {
            assert_eq!(nethernet_level(name), level, "{name}");
        }
        // Even if the config wants more of it
        let quiet = directives(true, true, Some(LevelFilter::ERROR));
        for module in NETHERNET_MODULES {
            assert!(quiet.contains(&format!(",{module}=error")) && !quiet.contains(&format!(",{module}=debug")), "{quiet}");
        }
    }

    #[test]
    fn writes_like_java() {
        let (printed, file) = logged(false, || tracing::warn!(port = 19132, "§cIn use"));
        assert_eq!(printed[0].len(), "[12:34:56 WARN] In use port=19132".len());
        assert!(printed[0].ends_with(" WARN] In use port=19132"), "{printed:?}");
        assert_eq!(file.len(), "[12:34:56.789 /WARN] In use port=19132\n".len() + std::thread::current().name().unwrap().len());
        assert!(file.ends_with("/WARN] In use port=19132\n"), "{file}");
    }

    #[test]
    fn only_the_terminal_has_colors() {
        let (printed, file) = logged(true, || tracing::info!("§aDone"));
        assert!(printed[0].contains("\x1b[1;36mINFO\x1b[0m"), "{printed:?}");
        assert!(printed[0].contains("\x1b[") && printed[0].contains("Done") && !printed[0].contains('§'), "{printed:?}");
        assert!(file.ends_with("INFO] Done\n"), "{file}");
    }

    #[test]
    fn long_messages_are_cut() {
        let long = "ä".repeat(1024 * 1024);
        let (printed, file) = logged(true, || tracing::warn!(port = 19132, recipe = ?long, "{long}"));
        for line in [&printed[0], &file] {
            assert!(line.len() < 17 * 1024, "{}", line.len());
            // The recipe is in quotes
            let missing = 2 * long.len() - MESSAGE_LIMIT + " port=19132 recipe=\"\"".len();
            assert!(line.contains(&format!("ä... ({missing} more bytes)")), "{}", &line[line.len() - 50..]);
        }
        let (printed, _) = logged(false, || tracing::warn!(end = 1, "{}", "x".repeat(MESSAGE_LIMIT - " end=1".len())));
        assert!(printed[0].ends_with("x end=1"));
    }

    #[test]
    fn players_cannot_control_the_terminal() {
        let (printed, _) = logged(false, || tracing::info!("{}", "a\x1b[2J\rb"));
        assert!(printed[0].ends_with("] a[2Jb"), "{printed:?}");
    }
}
