//! Files that others can't read, and how much room there is for more.
//!
//! A new file can be read by whoever can read the folder. In `C:\geyserite` that is everybody who has an account.
//!
//! No Java counterpart: Geyser leaves such files open to others.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SetSecurityInfo, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetFinalPathNameByHandleW, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, READ_CONTROL, WRITE_DAC,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::{check, wide};

/// Opens a file that only the user who runs Geyserite may read, besides administrators and Windows itself. If the disk
/// can't keep others out, the file is used all the same, and a warning says so.
pub fn open_private(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    hold_if_new(options, path);
    let file = options.open(path)?;
    restrict_or_warn(path);
    Ok(file)
}

/// Whoever opens a new file before [`restrict`] could read it for as long as they like, so nobody can as long as it
/// is open here. It can still get another name.
pub fn hold_if_new(options: &mut OpenOptions, path: &Path) {
    if !path.exists() {
        options.share_mode(FILE_SHARE_DELETE);
    }
}

/// [`restrict`], with a warning if that doesn't work.
pub fn restrict_or_warn(path: &Path) {
    if let Err(error) = restrict(path) {
        tracing::warn!("Other users of this machine may be able to read {}: {error}", path.display());
    }
}

/// Takes a file or folder from everybody but the user who runs this, administrators and Windows itself, whatever the
/// folder around it allows. What is in the folder follows.
pub fn restrict(path: &Path) -> io::Result<()> {
    let file = OpenOptions::new()
        .access_mode(READ_CONTROL | WRITE_DAC)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        // Folders need it
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let inherited = if file.metadata()?.is_dir() { "OICI" } else { "" };
    let user = user()?;
    let allowed: String = [&*user, "SY", "BA"].iter().map(|who| format!("(A;{inherited};FA;;;{who})")).collect();
    let description = Description::parse(&format!("D:P{allowed}"))?;
    // SAFETY: the handle is open, and the list lives as long as the description
    let error = unsafe {
        SetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            description.list()?,
            null(),
        )
    };
    if error == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(error.cast_signed()))
    }
}

/// Memory that the system gave, and wants back.
struct Local(*mut core::ffi::c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: it comes from a function that says to free it like this, and nobody else has it
        unsafe { LocalFree(self.0) };
    }
}

/// Who may do what
struct Description(Local);

impl Description {
    /// Reads the language that Windows has for it (SDDL).
    fn parse(text: &str) -> io::Result<Self> {
        let mut description: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: the text ends with a zero, and the result goes to `description`
        check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide(text.as_ref()).as_ptr(),
                SDDL_REVISION_1,
                &mut description,
                null_mut(),
            )
        })?;
        Ok(Self(Local(description)))
    }

    fn list(&self) -> io::Result<*const ACL> {
        let (mut is_there, mut list, mut is_default) = (0, null_mut(), 0);
        // SAFETY: the description is valid, and the results go to variables
        check(unsafe { GetSecurityDescriptorDacl(self.0 .0, &mut is_there, &mut list, &mut is_default) })?;
        Ok(list)
    }
}

/// The user who runs this, in the form `S-1-5-21-...`. Not the owner of new files: for an administrator that is the
/// group of all of them, and without its rights the same user could not read the files later.
fn user() -> io::Result<String> {
    let mut token = null_mut();
    // SAFETY: the handle of the own process is always valid, and the result goes to `token`
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    // SAFETY: it was just opened, and nobody else has it
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    // The identity comes after the struct and has at most 68 bytes. In numbers, as the struct has to be aligned
    let mut buffer = [0_u64; 32];
    let mut length = 0;
    // SAFETY: the buffer has the size that is told
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut length,
        )
    })?;
    let mut text = null_mut();
    // SAFETY: the buffer starts with this struct now, and what it points to is in the buffer as well
    check(unsafe { ConvertSidToStringSidW((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text) })?;
    let _free = Local(text.cast());
    // SAFETY: the text ends with a zero, and lives until the end of this function
    let characters =
        unsafe { std::slice::from_raw_parts(text, (0..).take_while(|index| *text.add(*index) != 0).count()) };
    Ok(String::from_utf16_lossy(characters))
}

/// How many bytes this user can still write to the disk that has the file.
pub fn free_space(file: &File) -> io::Result<u64> {
    let mut path = vec![0; 1024];
    let length = loop {
        // SAFETY: the file is open, and the buffer has the size that is told
        let length =
            unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), path.as_mut_ptr(), path.len() as u32, 0) };
        match length as usize {
            0 => return Err(io::Error::last_os_error()),
            length if length < path.len() => break length,
            // What it needs
            length => path.resize(length + 1, 0),
        }
    };
    let path = PathBuf::from(std::ffi::OsString::from_wide(&path[..length]));
    // It wants a folder
    let folder = path.parent().unwrap_or(&path);
    let mut free = 0;
    // SAFETY: the path ends with a zero, and the result goes to `free`
    check(unsafe { GetDiskFreeSpaceExW(wide(folder.as_os_str()).as_ptr(), &mut free, null_mut(), null_mut()) })?;
    Ok(free)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::Command;

    use super::*;

    /// Who `icacls` says may do what, one line each
    fn allowed(path: &Path) -> Vec<String> {
        let output = Command::new("icacls").arg(path).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout).replace(&*path.to_string_lossy(), "");
        text.lines().map(str::trim).take_while(|line| !line.is_empty()).map(str::to_owned).collect()
    }

    fn is_private(path: &Path) {
        let allowed = allowed(path);
        assert_eq!(allowed.len(), 3, "{allowed:?}");
        // Nothing of it comes from the folder around it
        assert!(allowed.iter().all(|line| line.contains("(F)") && !line.contains("(I)")), "{allowed:?}");
    }

    #[test]
    fn only_the_user_reads_a_private_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new");
        let mut file = open_private(OpenOptions::new().write(true).create_new(true), &path).unwrap();
        file.write_all(b"secret").unwrap();
        assert!(File::open(&path).is_err(), "nobody reads it while it is new");
        let renamed = folder.path().join("renamed");
        std::fs::rename(&path, &renamed).unwrap();
        drop(file);
        is_private(&renamed);
        assert_eq!(std::fs::read(&renamed).unwrap(), b"secret");

        let old = folder.path().join("old");
        std::fs::write(&old, "old").unwrap();
        drop(open_private(OpenOptions::new().append(true), &old).unwrap());
        is_private(&old);
        std::fs::remove_file(&old).unwrap();
    }

    #[test]
    fn what_is_in_a_private_folder_is_private_as_well() {
        let folder = tempfile::tempdir().unwrap();
        let before = folder.path().join("before");
        std::fs::write(&before, "").unwrap();
        restrict(folder.path()).unwrap();
        let after = folder.path().join("after");
        std::fs::write(&after, "").unwrap();
        for file in [before, after] {
            assert_eq!(allowed(&file).len(), 3, "{:?}", allowed(&file));
        }
    }

    #[test]
    fn a_disk_has_room() {
        let folder = tempfile::tempdir().unwrap();
        let free = free_space(&tempfile::tempfile_in(folder.path()).unwrap()).unwrap();
        assert!(free > 1024 * 1024 && free < 1 << 50, "{free}");
    }
}
