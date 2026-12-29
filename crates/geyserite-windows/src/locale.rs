//! The language of Windows.
//!
//! No Java counterpart: `Locale.getDefault` of the JVM knows it.

use windows_sys::Win32::Globalization::{GetUserDefaultLCID, GetUserDefaultUILanguage, LCIDToLocaleName};

/// The language of the user like `de_DE`: the one that Windows shows, with the country of the settings for numbers and
/// dates if those are for the same language. Java has the same as its default.
pub fn of_the_user() -> Option<String> {
    // The rest of the number says for which country it is
    const LANGUAGE: u32 = 0x3ff;
    // SAFETY: both only read a setting
    let (shown, formats) = unsafe { (u32::from(GetUserDefaultUILanguage()), GetUserDefaultLCID()) };
    let number = if shown & LANGUAGE == formats & LANGUAGE { formats } else { shown };
    let mut name = [0; 85];
    // SAFETY: the buffer has the size that is told
    let length = unsafe { LCIDToLocaleName(number, name.as_mut_ptr(), name.len() as i32, 0) };
    // It counts the zero at the end as well
    let length = usize::try_from(length).ok()?.checked_sub(1)?;
    let name = String::from_utf16_lossy(&name[..length]);
    // There can be an alphabet in between, as in "sr-Latn-RS"
    let mut parts = name.split('-');
    let language = parts.next()?;
    Some(parts.next_back().map_or_else(|| language.to_owned(), |country| format!("{language}_{country}")))
}
