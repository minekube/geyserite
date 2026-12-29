//! Runs the commands that are typed in the terminal.
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneLogger.java
//! The reading itself is as in `net.minecrell.terminalconsole.SimpleTerminalConsole`.

use std::io::{BufRead, IsTerminal};
use std::sync::mpsc;

use geyserite_core::command::console;
use geyserite_core::Geyser;
use rustyline::completion::Completer;
use rustyline::config::{CompletionType, Config};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{Context, Editor, ExternalPrinter, Helper};
use tokio::runtime::Handle;
use tracing::warn;

use crate::geyser_standalone_logger::GeyserStandaloneLogger;

/// Reads on a thread of its own until the program ends. `stop` is called for Ctrl+C, which the terminal
/// doesn't make a signal while a command is being typed, and with `stops_with_input` also when a pipe ends.
pub fn start(
    geyser: &'static Geyser,
    logger: GeyserStandaloneLogger,
    stops_with_input: bool,
    stop: impl Fn() + Send + 'static,
) {
    let run = one_after_another(|line| {
        if let Some(commands) = geyser.command_registry() {
            commands.run_command(&console(), line);
        }
    });
    let reading = std::thread::Builder::new().name("console".to_owned()).spawn(move || {
        if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
            if let Err(error) = read_terminal(geyser, &logger, &run, stop) {
                warn!("The console stopped: {error}");
            }
        } else {
            // Without a terminal, there can still be a pipe. In a container it has no lines at all.
            read_pipe(std::io::stdin().lock(), &run);
            // The system closes the pipe when the program that started this one is gone, however it ended
            if stops_with_input {
                stop();
            }
        }
    });
    if let Err(error) = reading {
        warn!("Commands cannot be typed: {error}");
    }
}

/// Returns when the pipe ends. A line that is no text is only a command that nobody knows.
fn read_pipe(mut input: impl BufRead, run: &impl Fn(&str)) {
    let mut line = Vec::new();
    while input.read_until(b'\n', &mut line).is_ok_and(|length| length > 0) {
        run(&String::from_utf8_lossy(&line));
        line.clear();
    }
}

/// Runs lines in their order, so `stop` waits for a dump. Giving it a line doesn't block the terminal.
fn one_after_another(run: impl Fn(&str) + Send + 'static) -> impl Fn(&str) {
    let (lines, typed) = mpsc::channel::<String>();
    Handle::current().spawn_blocking(move || typed.iter().for_each(|line| run(&line)));
    move |line| {
        let line = line.trim();
        if !line.is_empty() {
            // Only fails while the program ends
            let _ = lines.send(line.to_owned());
        }
    }
}

fn read_terminal(
    geyser: &'static Geyser,
    logger: &GeyserStandaloneLogger,
    run: &impl Fn(&str),
    stop: impl Fn(),
) -> rustyline::Result<()> {
    let config =
        Config::builder().completion_type(CompletionType::List).bracketed_paste(false).auto_add_history(true).build();
    let mut editor = Editor::<Suggestions, DefaultHistory>::with_config(config)?;
    editor.set_helper(Some(Suggestions(geyser)));
    let mut printer = editor.create_external_printer()?;
    logger.print_with(Box::new(move |line| {
        // Nobody is there to read it if this fails
        let _ = printer.print(line + "\n");
    }));
    loop {
        match editor.readline("> ") {
            Ok(line) => run(&line),
            Err(ReadlineError::Interrupted) => {
                stop();
                return Ok(());
            }
            Err(ReadlineError::Eof | ReadlineError::Signal(_)) => {}
            Err(error) => return Err(error),
        }
    }
}

/// Completes commands with the tab key.
struct Suggestions(&'static Geyser);

impl Completer for Suggestions {
    type Candidate = String;

    fn complete(&self, line: &str, position: usize, _: &Context<'_>) -> rustyline::Result<(usize, Vec<String>)> {
        let typed = &line[..position];
        let word = typed.rfind(char::is_whitespace).map_or(0, |space| space + 1);
        let suggestions =
            self.0.command_registry().map_or_else(Vec::new, |commands| commands.suggestions(&*console(), typed));
        Ok((word, suggestions))
    }
}

impl Hinter for Suggestions {
    type Hint = String;
}

impl Highlighter for Suggestions {}
impl Validator for Suggestions {}
impl Helper for Suggestions {}

/// How the terminal was before, as reading commands changes it and the program can end at any time.
pub struct TerminalState(
    #[cfg(unix)] Option<rustix::termios::Termios>,
    #[cfg(windows)] geyserite_windows::console::Modes,
);

impl TerminalState {
    pub fn save() -> Self {
        Self(
            #[cfg(unix)]
            rustix::termios::tcgetattr(std::io::stdin()).ok(),
            #[cfg(windows)]
            geyserite_windows::console::Modes::now(),
        )
    }

    pub fn restore(&self) {
        #[cfg(unix)]
        if let Some(state) = &self.0 {
            // There is nothing to do about it if this fails
            let _ = rustix::termios::tcsetattr(std::io::stdin(), rustix::termios::OptionalActions::Now, state);
        }
        #[cfg(windows)]
        self.0.restore();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_pipe_is_read_to_its_end() {
        let lines = std::cell::RefCell::new(Vec::new());
        read_pipe(&b"geyser list\n\xff\ngeyser stop"[..], &|line| lines.borrow_mut().push(line.trim_end().to_owned()));
        assert_eq!(lines.into_inner(), ["geyser list", "\u{fffd}", "geyser stop"]);
    }

    #[tokio::test]
    async fn a_command_waits_for_the_one_before() {
        #[expect(clippy::disallowed_methods, reason = "only for tests")]
        let (done, mut finished) = tokio::sync::mpsc::unbounded_channel();
        let run = one_after_another(move |line| {
            if line == "geyser dump" {
                std::thread::sleep(Duration::from_millis(50));
            }
            done.send(line.to_owned()).unwrap();
        });
        ["geyser dump", "  ", " geyser stop "].into_iter().for_each(&run);
        assert_eq!(finished.recv().await.unwrap(), "geyser dump");
        assert_eq!(finished.recv().await.unwrap(), "geyser stop");
        drop(run);
        assert_eq!(finished.recv().await, None);
    }
}
