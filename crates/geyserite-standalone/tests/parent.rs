//! A program that starts Geyserite with `--stop-with-input` can end in any way, and Geyserite ends with it.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, UdpSocket};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(60);

/// Free for TCP and for UDP
fn free_port() -> u16 {
    loop {
        let port = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
}

fn start(folder: &Path, port: u16) -> Child {
    Command::new(env!("CARGO_BIN_EXE_geyserite"))
        .args(["--stop-with-input", "--bedrock.address=127.0.0.1", "--bedrock.signaling.stun-discovery=false"])
        // The line that says that players can join is another one then
        .arg("--default-locale=sv_se")
        .arg(format!("--bedrock.port={port}"))
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

/// How it ended, and without being killed
fn code(program: &mut Child) -> Option<i32> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(status) = program.try_wait().unwrap() {
            return status.code();
        }
        if Instant::now() > deadline {
            program.kill().unwrap();
            panic!("it still runs");
        }
        sleep(Duration::from_millis(20));
    }
}

#[test]
fn ends_with_its_input() {
    let (folder, port) = (tempfile::tempdir().unwrap(), free_port());
    let mut program = start(folder.path(), port);
    let mut input = program.stdin.take().unwrap();
    let mut lines = BufReader::new(program.stdout.take().unwrap()).lines().map(Result::unwrap);
    // As `docs/embedding.md` says, in any language
    let ready = lines.by_ref().find(|_| folder.path().join("cache").join("health").exists());
    assert!(ready.is_some(), "it ended before players could join");
    assert!(UdpSocket::bind(("127.0.0.1", port)).is_err(), "the port is in use");

    writeln!(input, "geyser list").unwrap();
    assert!(lines.any(|line| line.contains("(0)")), "commands work");
    drop(input);
    assert_eq!(code(&mut program), Some(0));
    drop(UdpSocket::bind(("127.0.0.1", port)).expect("nobody has the port anymore"));
}

/// Nobody reads what it says then, either.
#[test]
fn ends_if_its_parent_is_gone_before_it_has_started() {
    let folder = tempfile::tempdir().unwrap();
    let mut program = start(folder.path(), free_port());
    drop((program.stdin.take(), program.stdout.take()));
    assert_eq!(code(&mut program), Some(0));
}
