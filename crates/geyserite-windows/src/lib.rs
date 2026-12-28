//! What Geyserite asks Windows for, where the standard library has nothing for it.
//!
//! The other crates only have a line with `#[cfg(windows)]` where Linux and macOS have one with `#[cfg(unix)]`. This
//! crate is empty there.
//!
//! No Java counterpart: the JVM does this.

#![cfg(windows)]

pub mod console;
pub mod files;
pub mod locale;
pub mod network;
pub mod process;

use std::io;

/// What a function says that returns 0 if it fails.
fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// A text as Windows takes it, with a zero at the end.
fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    std::os::windows::ffi::OsStrExt::encode_wide(text).chain([0]).collect()
}
