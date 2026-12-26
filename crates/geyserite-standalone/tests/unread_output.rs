//! Runs the program with an output that nobody reads.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn goes_on_when_nobody_reads_what_it_prints() {
    let folder = tempfile::tempdir().unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = folder.path().join("config.yml");
    std::fs::write(
        &config,
        format!(
            "bedrock: {{ address: 127.0.0.1, port: {port}, signaling: {{ stun-discovery: false }} }}\n\
             java: {{ address: 127.0.0.1, port: 9, auth-type: offline }}\n\
             notify-on-new-bedrock-update: false\nconfig-version: 12\n"
        ),
    )
    .unwrap();
    let mut program = Command::new(env!("CARGO_BIN_EXE_geyserite"))
        .current_dir(folder.path())
        .arg("--config")
        .arg(&config)
        // Nothing is downloaded
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("HTTP_PROXY", "http://127.0.0.1:9")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Far more than a pipe takes, which is 64 KiB. All of it is in the log file though.
    let mut commands = program.stdin.take().unwrap();
    for _ in 0..500 {
        commands.write_all(b"geyser help\n").unwrap();
    }
    commands.write_all(b"geyser stop\n").unwrap();

    let started = Instant::now();
    let ended = loop {
        if let Some(status) = program.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() > Duration::from_secs(120) {
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if ended.is_none() {
        program.kill().unwrap();
    }
    let log = std::fs::read_to_string(folder.path().join("logs/latest.log")).unwrap();
    let last_lines = log.len().saturating_sub(1000);
    let last_lines = String::from_utf8_lossy(&log.as_bytes()[last_lines..]);
    assert!(ended.is_some_and(|status| status.success()), "{ended:?}, {} bytes: {last_lines}", log.len());
    assert!(log.len() > 200_000, "{}: {last_lines}", log.len());
}
