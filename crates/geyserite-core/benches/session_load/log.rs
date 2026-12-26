//! What Geyser logs. Nobody reads it, but it must not tell that packets were lost, or the numbers
//! would be those of a player to whom less happens.

use std::fs::File;
use std::io::{self, Write};
use std::sync::Mutex;

/// Who reads and translates the packets
const SOURCES: [&str; 4] =
    ["::network::java_", "::network::unhandled_packets", "::translator::", "::session::event_loop"];

static PROBLEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub struct Log(File);

impl Log {
    /// Goes to the file in `SESSION_LOAD_LOG`, or nowhere
    pub fn create() -> Self {
        let path = std::env::var_os("SESSION_LOAD_LOG").unwrap_or_else(|| "/dev/null".into());
        Self(File::create(path).expect("a file for the log"))
    }
}

impl Write for Log {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(line);
        // Not being able to reach the internet is no problem
        let is_about_packets = SOURCES.iter().any(|source| text.contains(source));
        if is_about_packets && (text.contains("ERROR") || text.contains("WARN")) {
            PROBLEMS.lock().unwrap().push(text.into_owned());
        }
        self.0.write_all(line)?;
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

pub fn assert_no_problems() {
    let problems = PROBLEMS.lock().unwrap();
    if !problems.is_empty() {
        let first: String = problems.iter().take(5).map(String::as_str).collect();
        eprintln!("The numbers are worthless, as {} errors were logged:\n{first}", problems.len());
        std::process::exit(1);
    }
}
