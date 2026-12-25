//! `logs/latest.log`, which is packed and starts over with every start and every day.
//!
//! As the `RollingRandomAccessFile` in `bootstrap/standalone/src/main/resources/log4j2.xml`.
//!
//! No Java counterpart: in Java the library Log4j does this, with that file as its settings.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, NaiveDate};
use flate2::write::GzEncoder;
use flate2::Compression;

/// How many old files are kept of each day, the default of Log4j.
const FILES_PER_DAY: usize = 7;

pub struct LogFile {
    folder: PathBuf,
    path: PathBuf,
    file: File,
    day: NaiveDate,
}

impl LogFile {
    pub fn open(folder: &Path, now: DateTime<Local>) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let path = folder.join("latest.log");
        if let Ok(old) = fs::metadata(&path) {
            if old.len() > 0 {
                let day = old.modified().map_or(now, DateTime::<Local>::from).date_naive();
                pack(folder, &path, day)?;
            }
        }
        Ok(Self { folder: folder.to_owned(), file: File::create(&path)?, path, day: now.date_naive() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&mut self, line: &str, now: DateTime<Local>) -> io::Result<()> {
        if now.date_naive() != self.day {
            pack(&self.folder, &self.path, self.day)?;
            self.file = File::create(&self.path)?;
            self.day = now.date_naive();
        }
        self.file.write_all(line.as_bytes())
    }
}

/// Moves a log to the next free file of its day. The oldest one goes if there is none.
fn pack(folder: &Path, log: &Path, day: NaiveDate) -> io::Result<()> {
    let packed = |index: usize| folder.join(format!("{day}-{index}.log.gz"));
    let index = match (1..=FILES_PER_DAY).find(|index| !packed(*index).exists()) {
        Some(index) => index,
        None => {
            for index in 1..FILES_PER_DAY {
                fs::rename(packed(index + 1), packed(index))?;
            }
            FILES_PER_DAY
        }
    };
    let mut encoder = GzEncoder::new(File::create(packed(index))?, Compression::default());
    io::copy(&mut File::open(log)?, &mut encoder)?;
    encoder.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    use chrono::{Days, TimeZone};
    use flate2::read::GzDecoder;

    fn read(file: PathBuf) -> String {
        let mut text = String::new();
        GzDecoder::new(File::open(&file).unwrap_or_else(|error| panic!("{file:?}: {error}")))
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn starts_over_every_time() {
        let folder = tempfile::tempdir().unwrap();
        let now = Local::now();
        for start in 0..9 {
            LogFile::open(folder.path(), now).unwrap().write(&format!("start {start}"), now).unwrap();
        }
        assert_eq!(fs::read_to_string(folder.path().join("latest.log")).unwrap(), "start 8");
        let day = now.date_naive();
        // Of the eight old ones, the first is gone
        assert_eq!(read(folder.path().join(format!("{day}-1.log.gz"))), "start 1");
        assert_eq!(read(folder.path().join(format!("{day}-7.log.gz"))), "start 7");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 8);
    }

    #[test]
    fn starts_over_every_day() {
        let folder = tempfile::tempdir().unwrap();
        let evening = Local.with_ymd_and_hms(2026, 3, 1, 23, 59, 59).unwrap();
        let mut log = LogFile::open(folder.path(), evening).unwrap();
        log.write("evening", evening).unwrap();
        log.write("morning", evening + Days::new(1)).unwrap();
        assert_eq!(read(folder.path().join("2026-03-01-1.log.gz")), "evening");
        assert_eq!(fs::read_to_string(folder.path().join("latest.log")).unwrap(), "morning");
    }
}
