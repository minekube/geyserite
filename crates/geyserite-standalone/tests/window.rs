//! The program in a window of Windows, as somebody has it who starts it with a double click: types a command, presses
//! Ctrl+C and closes the window.

#![cfg(windows)]
#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::ffi::OsStr;
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Console::{ClosePseudoConsole, CreatePseudoConsole, COORD, HPCON};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject, EXTENDED_STARTUPINFO_PRESENT,
    PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTF_USESTDHANDLES, STARTUPINFOEXW,
};

const PATIENCE: Duration = Duration::from_secs(60);

struct Window {
    console: HPCON,
    process: OwnedHandle,
    keys: File,
    screen: Arc<Mutex<Vec<u8>>>,
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

impl Window {
    /// Starts the program in the folder.
    fn open(folder: &Path) -> Self {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        std::fs::write(
            folder.join("config.yml"),
            format!(
                "bedrock: {{ address: 127.0.0.1, port: {port}, signaling: {{ stun-discovery: false }} }}\n\
                 java: {{ address: 127.0.0.1, port: 9, auth-type: offline }}\n\
                 notify-on-new-bedrock-update: false\nconfig-version: 12\n"
            ),
        )
        .unwrap();
        let (typed, keys) = std::io::pipe().unwrap();
        let (mut shown, output) = std::io::pipe().unwrap();
        let mut console = 0;
        // SAFETY: both pipes are open, and the result goes to `console`, which gets handles of its own
        let result = unsafe {
            CreatePseudoConsole(COORD { X: 200, Y: 50 }, typed.as_raw_handle(), output.as_raw_handle(), 0, &mut console)
        };
        assert_eq!(result, 0);
        drop((typed, output));
        let screen = Arc::<Mutex<Vec<u8>>>::default();
        let copy = screen.clone();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count @ 1..) = shown.read(&mut buffer) {
                copy.lock().unwrap().extend(&buffer[..count]);
            }
        });
        let process = start(console, folder);
        // SAFETY: the pipe gives its handle away
        let keys = unsafe { File::from_raw_handle(OwnedHandle::from(keys).into_raw_handle()) };
        Self { console, process, keys, screen }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.screen.lock().unwrap()).into_owned()
    }

    fn until_shown(&self, text: &str) {
        let start = Instant::now();
        while !self.text().contains(text) {
            assert!(start.elapsed() < PATIENCE, "{text:?} is not in the window: {:?}", self.text());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn press(&mut self, keys: &str) {
        self.keys.write_all(keys.as_bytes()).unwrap();
    }

    /// Waits until the program ends, and returns its exit code.
    fn end(&self) -> u32 {
        let mut code = 0;
        // SAFETY: the handle is open, and the result goes to `code`
        unsafe {
            let result = WaitForSingleObject(self.process.as_raw_handle(), PATIENCE.as_millis() as u32);
            assert_eq!(result, WAIT_OBJECT_0, "it still runs: {:?}", self.text());
            assert_ne!(GetExitCodeProcess(self.process.as_raw_handle(), &mut code), 0);
        }
        code
    }

    fn close(&mut self) {
        // SAFETY: it is open, as it is zero after this
        unsafe { ClosePseudoConsole(std::mem::take(&mut self.console)) };
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the handle is open. It fails if the program has ended
        unsafe { TerminateProcess(self.process.as_raw_handle(), 1) };
        if self.console != 0 {
            self.close();
        }
    }
}

fn start(console: HPCON, folder: &Path) -> OwnedHandle {
    let mut command = wide(OsStr::new(concat!("\"", env!("CARGO_BIN_EXE_geyserite"), "\"")));
    // In numbers, as it has to be aligned
    let mut attributes = vec![0_usize; 64];
    let list = attributes.as_mut_ptr().cast();
    let mut size = size_of_val(&*attributes);
    // SAFETY: zeroes are valid for a struct of numbers and pointers
    let (mut startup, mut process): (STARTUPINFOEXW, PROCESS_INFORMATION) = unsafe { std::mem::zeroed() };
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    // Without handles, or it would get the output of the test instead of the window
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.lpAttributeList = list;
    // SAFETY: every buffer lives until the end of the function, and the handles of the result belong to nobody else
    unsafe {
        assert_ne!(InitializeProcThreadAttributeList(list, 1, 0, &mut size), 0);
        let attribute = PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize;
        let updated =
            UpdateProcThreadAttribute(list, 0, attribute, console as *const _, size_of::<HPCON>(), null_mut(), null());
        assert_ne!(updated, 0);
        let created = CreateProcessW(
            null(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            EXTENDED_STARTUPINFO_PRESENT,
            null(),
            wide(folder.as_os_str()).as_ptr(),
            (&raw const startup).cast(),
            &mut process,
        );
        assert_ne!(created, 0, "{}", std::io::Error::last_os_error());
        DeleteProcThreadAttributeList(list);
        drop(OwnedHandle::from_raw_handle(process.hThread));
        OwnedHandle::from_raw_handle(process.hProcess)
    }
}

fn log(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("logs/latest.log")).unwrap()
}

#[test]
fn takes_commands_and_stops_with_ctrl_c() {
    let folder = tempfile::tempdir().unwrap();
    let mut window = Window::open(folder.path());
    window.until_shown("Done (");
    window.press("geyser version\r");
    window.until_shown("running Geyserite version");
    let text = window.text();
    // Without support for colors, the window would show the character that starts their codes as an arrow
    assert!(text.contains("INFO") && !text.contains("\u{2190}["), "{text:?}");
    window.press("\u{3}");
    assert_eq!(window.end(), 0, "{}", window.text());
    assert!(log(folder.path()).contains("Geyser shutdown successfully"), "{}", log(folder.path()));
}

#[test]
fn stops_when_somebody_closes_the_window() {
    let folder = tempfile::tempdir().unwrap();
    let mut window = Window::open(folder.path());
    window.until_shown("Done (");
    window.close();
    window.end();
    assert!(log(folder.path()).contains("Geyser shutdown successfully"), "{}", log(folder.path()));
}
