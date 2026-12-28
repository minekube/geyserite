//! The window that Geyserite was started in.
//!
//! No Java counterpart: `TerminalConsoleAppender` has a library for it.

use std::io;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Console::{
    GenerateConsoleCtrlEvent, GetConsoleMode, GetStdHandle, SetConsoleMode, CONSOLE_MODE, CTRL_BREAK_EVENT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};

use crate::check;

/// How it reads and shows text. Whoever uses the window next would get what we leave behind.
#[derive(Debug, Clone, Copy)]
pub struct Modes {
    input: Option<CONSOLE_MODE>,
    output: Option<CONSOLE_MODE>,
}

impl Modes {
    pub fn now() -> Self {
        Self { input: mode(STD_INPUT_HANDLE), output: mode(STD_OUTPUT_HANDLE) }
    }

    pub fn restore(self) {
        for (stream, mode) in [(STD_INPUT_HANDLE, self.input), (STD_OUTPUT_HANDLE, self.output)] {
            if let Some(mode) = mode {
                set_mode(stream, mode);
            }
        }
    }
}

/// Lets the window show colors, which most only do once a program asks for it. Without it they show the codes.
/// `false` before Windows 10, and if the output is no window.
pub fn show_colors() -> bool {
    mode(STD_OUTPUT_HANDLE).is_some_and(|mode| set_mode(STD_OUTPUT_HANDLE, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING))
}

/// Presses Ctrl+Break for a program that was started in a process group of its own, in the same window. Ctrl+C only works
/// for all programs of a window at once. For tests
pub fn interrupt(process: u32) -> io::Result<()> {
    // SAFETY: it only takes numbers
    check(unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, process) })
}

fn handle(stream: STD_HANDLE) -> HANDLE {
    // SAFETY: it only reads a value of this process. The functions here refuse one that is no window
    unsafe { GetStdHandle(stream) }
}

fn mode(stream: STD_HANDLE) -> Option<CONSOLE_MODE> {
    let mut mode = 0;
    // SAFETY: it only writes to `mode`
    (unsafe { GetConsoleMode(handle(stream), &mut mode) } != 0).then_some(mode)
}

fn set_mode(stream: STD_HANDLE, mode: CONSOLE_MODE) -> bool {
    // SAFETY: it takes no memory
    unsafe { SetConsoleMode(handle(stream), mode) != 0 }
}
