//! The application log: `neurospace.log` in the state folder, rotated at 1 MiB.
//!
//! Callers must never pass a ticket, an invite code, the group secret or note text.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Size at which `neurospace.log` moves to `neurospace.log.1`.
pub const LOG_MAX_BYTES: u64 = 1_048_576;

static LOG: OnceLock<Mutex<LogFile>> = OnceLock::new();

struct LogFile {
    path: PathBuf,
    file: File,
    size: u64,
}

impl LogFile {
    fn open(path: &Path) -> io::Result<LogFile> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(LogFile {
            path: path.to_path_buf(),
            file,
            size,
        })
    }

    /// Writes one timestamped line, moving the file aside first when it would pass the limit.
    fn append(&mut self, line: &str) -> io::Result<()> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        // shortcut: seconds since the epoch, no date formatting; upgrade if people read the log by eye.
        let text = format!("{seconds} {}\n", line.replace('\n', " "));
        if self.size + text.len() as u64 > LOG_MAX_BYTES {
            self.rotate()?;
        }
        self.file.write_all(text.as_bytes())?;
        self.size += text.len() as u64;
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        let mut old = self.path.clone().into_os_string();
        old.push(".1");
        let old = PathBuf::from(old);
        // Windows does not rename over an existing file.
        match fs::remove_file(&old) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        fs::rename(&self.path, &old)?;
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.size = 0;
        Ok(())
    }
}

/// Starts logging to `path`; without it `record` only writes to stderr. A second call is ignored.
pub fn init(path: PathBuf) {
    match LogFile::open(&path) {
        Ok(log) => {
            let _ = LOG.set(Mutex::new(log));
        }
        Err(error) => eprintln!(
            "neurospace: cannot open the log {}: {error}",
            path.display()
        ),
    }
}

/// Writes `line` to stderr and, once `init` ran, to the log file. A failing log write is only
/// reported on stderr: the log must never stop the app.
pub fn record(line: &str) {
    eprintln!("neurospace: {line}");
    let Some(log) = LOG.get() else { return };
    let Ok(mut log) = log.lock() else { return };
    if let Err(error) = log.append(line) {
        eprintln!("neurospace: cannot write the log: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_append_and_rotate_at_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("neurospace.log");
        let mut log = LogFile::open(&path).unwrap();
        let line = "x".repeat(1023);
        for _ in 0..1100 {
            log.append(&line).unwrap();
        }
        assert!(dir.path().join("neurospace.log.1").exists());
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size > 0 && size < LOG_MAX_BYTES, "{size}");
    }

    #[test]
    fn should_keep_a_line_on_one_line_with_a_timestamp() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("neurospace.log");
        let mut log = LogFile::open(&path).unwrap();
        log.append("a\nb").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.trim_end().ends_with(" a b"), "{text}");
    }
}
