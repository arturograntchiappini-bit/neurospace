use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{Result, SyncError};

/// The 32-byte group secret shared by every replica of a sync group.
pub type Secret = [u8; 32];
/// A device's public id (the public half of its transport key).
pub type DeviceId = [u8; 32];

const APP_DIR: &str = "neurospace";
/// The most peers `peers.json` holds; a new peer beyond it is dropped and the oldest stay.
pub const MAX_STORED_PEERS: usize = 256;
const GROUP_FILES: [&str; 10] = [
    "secret",
    "peers.json",
    "names.json",
    "doc.snap",
    "doc.log",
    "base.json",
    "base.version",
    "fresh-join",
    "command.pending",
    "status.json",
];

/// The longest local device nickname, in characters.
pub const MAX_NAME_CHARS: usize = 40;

/// Unicode format characters (category Cf) that can hide or reorder text: bidi overrides and
/// isolates, zero-width marks, the byte order mark and the like. std has no category test, so the
/// ranges are listed; the same list as the GUI's join flow (`is_format_char` in `ns-app`), which
/// this crate cannot depend on.
fn is_format_char(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// A device nickname made safe to store and show: control and format characters (bidi overrides,
/// zero-width marks) removed, trimmed, at most `MAX_NAME_CHARS` characters. Empty when nothing
/// is left.
pub fn sanitize_name(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_control() && !is_format_char(*c))
        .collect();
    let short: String = clean.trim().chars().take(MAX_NAME_CHARS).collect();
    short.trim_end().to_owned()
}

fn sanitize_names(raw: BTreeMap<String, String>) -> BTreeMap<String, String> {
    raw.into_iter()
        .map(|(id, name)| (id, sanitize_name(&name)))
        .filter(|(_, name)| !name.is_empty())
        .collect()
}

/// Fills an array with operating-system randomness.
pub fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|error| SyncError::Io {
        path: PathBuf::from("getrandom"),
        source: io::Error::other(error.to_string()),
    })?;
    Ok(bytes)
}

/// Lowercase hexadecimal encoding.
pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Decodes hexadecimal text (either case, even length) into bytes.
pub(crate) fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Decodes exactly 64 hexadecimal characters (either case) into 32 bytes.
pub fn from_hex32(text: &str) -> Option<[u8; 32]> {
    from_hex(text)?.try_into().ok()
}

/// A known peer: its device id (64 hex characters) and address hints (`ip:port`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerEntry {
    /// The peer's device id, 64 hexadecimal characters.
    pub id: String,
    /// Addresses the peer was last reachable at.
    #[serde(default)]
    pub addrs: Vec<String>,
}

/// How the engine reaches other devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetMode {
    /// Public discovery and relay servers, plus the local network.
    Internet,
    /// Local network only: no contact with external servers.
    Lan,
}

/// Network settings read from `config.json`; every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetConfig {
    /// Where the engine looks for peers.
    pub mode: NetMode,
    /// A fixed local port, or `None` for any free port.
    pub bind_port: Option<u16>,
    /// Whether to announce and discover peers with mDNS.
    pub mdns: bool,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            mode: NetMode::Internet,
            bind_port: None,
            mdns: true,
        }
    }
}

/// A command for the running engine, left in `command.pending`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingCommand {
    /// Join the group described by this ticket.
    Join(String),
    /// Leave the group (the flag is always `true`).
    Leave(bool),
}

// A join ticket contains the group secret, so it never reaches logs.
impl std::fmt::Debug for PendingCommand {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Join(_) => out.debug_tuple("Join").field(&"<redacted>").finish(),
            Self::Leave(flag) => out.debug_tuple("Leave").field(flag).finish(),
        }
    }
}

/// A peer as shown in the status file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerStatus {
    /// The peer's device id, 64 hexadecimal characters.
    pub id: String,
    /// Whether a connection is currently open.
    pub connected: bool,
}

/// A note the engine cannot sync, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedNote {
    /// The note's path or file name.
    pub path: String,
    /// Why it is blocked.
    pub reason: String,
}

/// What the engine writes to `status.json` on every tick.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// Process id of the engine.
    pub pid: u32,
    /// This device's id, 64 hexadecimal characters.
    pub device_id: String,
    /// Addresses this device listens on.
    pub addresses: Vec<String>,
    /// Known peers and their connection state.
    pub peers: Vec<PeerStatus>,
    /// Number of notes in the sync document.
    pub notes: usize,
    /// Notes that cannot be synced right now.
    pub blocked: Vec<BlockedNote>,
    /// Entries of the sync document that a peer made up or garbled, skipped as malformed.
    #[serde(default)]
    pub rejected_entries: usize,
    /// The relay the network reached, if any: without one, `internet` mode cannot find peers by device id.
    #[serde(default)]
    pub relay: Option<String>,
    /// The most recent error, if any.
    pub last_error: Option<String>,
    /// Time of this update, in seconds since the Unix epoch.
    pub updated_unix: u64,
    /// The network mode the engine was started with; `None` in a file from an older version.
    #[serde(default)]
    pub mode: Option<NetMode>,
    /// Standing conditions, each shown exactly while it holds (never an error, never a secret).
    #[serde(default)]
    pub notices: Vec<String>,
    /// A sync round is running; the rest of the status is from the moment it began.
    #[serde(default)]
    pub busy: bool,
}

fn non_empty(env: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    env(name).filter(|value| !value.is_empty())
}

/// Chooses the base state directory from environment lookups (pure twin of the real environment).
pub fn base_dir_from(windows: bool, env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf> {
    if let Some(dir) = non_empty(env, "NS_STATE_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let base = if windows {
        non_empty(env, "LOCALAPPDATA").map(PathBuf::from)
    } else {
        non_empty(env, "XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                non_empty(env, "HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
            })
    };
    base.map(|dir| dir.join(APP_DIR))
        .ok_or(SyncError::NoStateDir)
}

/// Directory name of a vault's state: 16 hex characters of the path hash (case-folded on Windows).
pub fn vault_dir_name(canonical_vault_path: &str, windows: bool) -> String {
    let text = if windows {
        canonical_vault_path.to_lowercase()
    } else {
        canonical_vault_path.to_string()
    };
    to_hex(&blake3::hash(text.as_bytes()).as_bytes()[..8])
}

pub(crate) fn io_error(path: &Path) -> impl FnOnce(io::Error) -> SyncError + '_ {
    move |source| SyncError::Io {
        path: path.to_path_buf(),
        source,
    }
}

pub(crate) fn corrupt(path: &Path, reason: impl ToString) -> SyncError {
    SyncError::CorruptState {
        path: path.to_path_buf(),
        reason: reason.to_string(),
    }
}

/// Waits before each retry of `retry_when_denied`; five tries in all.
#[cfg(any(windows, test))]
const RETRY_DELAYS_MS: [u64; 4] = [10, 20, 40, 80];

/// Runs `operation` again while it fails with `PermissionDenied`, waiting 10, 20, 40 and 80 ms
/// between tries; any other result, or the fifth denial, is returned as it is.
#[cfg(any(windows, test))]
fn retry_when_denied<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut result = operation();
    for delay in RETRY_DELAYS_MS {
        if !matches!(&result, Err(error) if error.kind() == ErrorKind::PermissionDenied) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(delay));
        result = operation();
    }
    result
}

/// Windows refuses a read for a moment while another process replaces the file (`status.json` is
/// rewritten under its readers), so a denied read is tried again a few times there.
#[cfg(windows)]
fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    retry_when_denied(|| std::fs::read(path))
}

#[cfg(not(windows))]
fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// The rename of `write_atomic`: Windows refuses it for a moment while the target is being replaced
/// or opened by another process, so it is tried again a few times there.
#[cfg(windows)]
fn rename_over(from: &Path, to: &Path) -> io::Result<()> {
    retry_when_denied(|| std::fs::rename(from, to))
}

#[cfg(not(windows))]
fn rename_over(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

/// Waits before each re-read of a missing `status.json`: 100 ms in all, enough for the engine's rename.
const ABSENT_REREAD_DELAYS_MS: [u64; 4] = [10, 20, 30, 40];

/// Calls `read` until it finds something, then again after each delay of `ABSENT_REREAD_DELAYS_MS`;
/// an error ends it at once.
fn read_until_found<T>(mut read: impl FnMut() -> Result<Option<T>>) -> Result<Option<T>> {
    let mut found = read()?;
    for delay in ABSENT_REREAD_DELAYS_MS {
        if found.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(delay));
        found = read()?;
    }
    Ok(found)
}

pub(crate) fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match read_file(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error(path)(error)),
    }
}

pub(crate) fn remove_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error(path)(error)),
    }
}

/// Options for every file in the state directory: readable by the owner only on Unix.
#[cfg(unix)]
pub(crate) fn private_options() -> OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = OpenOptions::new();
    options.mode(0o600);
    options
}

#[cfg(not(unix))]
pub(crate) fn private_options() -> OpenOptions {
    OpenOptions::new()
}

/// Creates a directory and its missing parents, accessible to the owner only on Unix.
#[cfg(unix)]
fn create_private_dirs(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
fn create_private_dirs(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)
}

fn write_temporary(tmp: &Path, bytes: &[u8]) -> Result<()> {
    // A stale file would keep its older, possibly wider, mode when reopened.
    let _ = std::fs::remove_file(tmp);
    let written = private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(tmp)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()));
    written.map_err(|source| {
        let _ = std::fs::remove_file(tmp);
        io_error(tmp)(source)
    })
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Writes through a temporary file no other writer shares (the engine thread and the status keeper
/// both write `status.json`). A crash can leave one behind: `StateDir::clear_group` and the engine
/// at start-up remove them.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    tmp_name.push(format!(".{}-{counter}.tmp", std::process::id()));
    let tmp = path.with_file_name(tmp_name);
    write_temporary(&tmp, bytes)?;
    rename_over(&tmp, path).map_err(|source| {
        let _ = std::fs::remove_file(&tmp);
        io_error(path)(source)
    })
}

/// Whether `name` is `<stem>.<pid>-<counter>.tmp`, the temporary name of `write_atomic`, for a `stem`
/// in `stems`. Nothing else matches, so removing the matches never touches another file.
fn is_temporary_of(name: &str, stems: &[&str]) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    name.strip_suffix(".tmp")
        .and_then(|rest| rest.rsplit_once('.'))
        .is_some_and(|(stem, suffix)| {
            stems.contains(&stem)
                && suffix
                    .split_once('-')
                    .is_some_and(|(a, b)| digits(a) && digits(b))
        })
}

/// Describes a JSON failure by kind and position only: the message may quote the input.
fn json_corrupt(path: &Path, error: &serde_json::Error) -> SyncError {
    let reason = format!(
        "{:?} error at line {} column {}",
        error.classify(),
        error.line(),
        error.column()
    );
    corrupt(path, reason)
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let Some(bytes) = read_optional(path)? else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| json_corrupt(path, &error))
}

pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|error| SyncError::Doc(error.to_string()))?;
    write_atomic(path, &bytes)
}

fn read_hex32(path: &Path) -> Result<Option<[u8; 32]>> {
    let Some(bytes) = read_optional(path)? else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&bytes);
    from_hex32(text.trim())
        .map(Some)
        .ok_or_else(|| corrupt(path, "expected 64 hexadecimal characters"))
}

/// The per-vault directory that holds all sync state outside the vault.
#[derive(Debug, Clone)]
pub struct StateDir {
    dir: PathBuf,
}

/// Proof that this process is the only engine of a vault; the lock is released on drop.
#[derive(Debug)]
pub struct EngineLock {
    _file: File,
}

impl StateDir {
    /// The state directory of a vault, under the base directory of the real environment.
    pub fn for_vault(vault_root: &Path) -> Result<StateDir> {
        let base = base_dir_from(cfg!(windows), &|name| std::env::var(name).ok())?;
        Self::for_vault_in(&base, vault_root)
    }

    /// The state directory of a vault under an explicit base directory.
    pub fn for_vault_in(base: &Path, vault_root: &Path) -> Result<StateDir> {
        let canonical = std::fs::canonicalize(vault_root).map_err(io_error(vault_root))?;
        let canonical = canonical.to_string_lossy();
        let name = vault_dir_name(&canonical, cfg!(windows));
        let state = Self::at(base.join("vaults").join(name))?;
        let marker = state.file("vault-path.txt");
        if !marker.exists() {
            write_atomic(&marker, canonical.as_bytes())?;
        }
        Ok(state)
    }

    /// Exactly this directory, created if missing.
    pub fn at(dir: impl Into<PathBuf>) -> Result<StateDir> {
        let dir = dir.into();
        create_private_dirs(&dir).map_err(io_error(&dir))?;
        Ok(StateDir { dir })
    }

    /// The directory itself.
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// The path of a file inside the directory.
    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Takes the engine lock, or fails with `AlreadyRunning` when another process holds it.
    pub fn lock(&self) -> Result<EngineLock> {
        let path = self.file("engine.lock");
        let file = private_options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(io_error(&path))?;
        match file.try_lock() {
            Ok(()) => Ok(EngineLock { _file: file }),
            Err(TryLockError::WouldBlock) => Err(SyncError::AlreadyRunning),
            Err(TryLockError::Error(source)) => Err(SyncError::Io { path, source }),
        }
    }

    /// The device's secret key, if one was saved.
    pub fn device_key(&self) -> Result<Option<[u8; 32]>> {
        read_hex32(&self.file("device.key"))
    }

    /// Saves the device's secret key.
    pub fn save_device_key(&self, key: &[u8; 32]) -> Result<()> {
        write_atomic(&self.file("device.key"), to_hex(key).as_bytes())
    }

    /// The device's public id, as last written by the engine.
    pub fn device_id(&self) -> Result<Option<DeviceId>> {
        read_hex32(&self.file("device.id"))
    }

    /// Saves the device's public id.
    pub fn save_device_id(&self, id: &DeviceId) -> Result<()> {
        write_atomic(&self.file("device.id"), to_hex(id).as_bytes())
    }

    /// The group secret; its presence means sync is on.
    pub fn secret(&self) -> Result<Option<Secret>> {
        read_hex32(&self.file("secret"))
    }

    /// Saves the group secret.
    pub fn save_secret(&self, secret: &Secret) -> Result<()> {
        write_atomic(&self.file("secret"), to_hex(secret).as_bytes())
    }

    /// The group secret, created at random when missing.
    pub fn ensure_secret(&self) -> Result<Secret> {
        if let Some(secret) = self.secret()? {
            return Ok(secret);
        }
        let secret = random_bytes()?;
        self.save_secret(&secret)?;
        Ok(secret)
    }

    /// Known peers in order of first insertion; empty when none were saved.
    pub fn peers(&self) -> Result<Vec<PeerEntry>> {
        Ok(read_json(&self.file("peers.json"))?.unwrap_or_default())
    }

    /// Replaces the list of known peers.
    pub fn save_peers(&self, peers: &[PeerEntry]) -> Result<()> {
        write_json(&self.file("peers.json"), &peers)
    }

    /// Local device nicknames by peer id (64 hex characters); empty when none were saved.
    /// Never sent to a peer. Sanitised on load, so a hand-edited file cannot show odd names.
    ///
    /// # Errors
    /// `CorruptState` when the file is unreadable as JSON; nothing is overwritten then.
    pub fn names(&self) -> Result<BTreeMap<String, String>> {
        let names = read_json(&self.file("names.json"))?;
        Ok(sanitize_names(names.unwrap_or_default()))
    }

    /// Replaces the local device nicknames, sanitised; an empty name removes its entry.
    pub fn save_names(&self, names: &BTreeMap<String, String>) -> Result<()> {
        write_json(&self.file("names.json"), &sanitize_names(names.clone()))
    }

    /// Whether `add_peer` can keep this id: it is known already, or the list has room.
    pub fn peer_fits(&self, id: &str) -> Result<bool> {
        let peers = self.peers()?;
        Ok(peers.len() < MAX_STORED_PEERS || peers.iter().any(|known| known.id == id))
    }

    /// Adds a peer, or merges new addresses into a known one. True when the id is new and was stored;
    /// at `MAX_STORED_PEERS` a new id is dropped.
    pub fn add_peer(&self, peer: PeerEntry) -> Result<bool> {
        let mut peers = self.peers()?;
        let Some(known) = peers.iter_mut().find(|known| known.id == peer.id) else {
            if peers.len() >= MAX_STORED_PEERS {
                return Ok(false);
            }
            peers.push(peer);
            self.save_peers(&peers)?;
            return Ok(true);
        };
        let before = known.addrs.len();
        for addr in peer.addrs {
            if !known.addrs.contains(&addr) {
                known.addrs.push(addr);
            }
        }
        if known.addrs.len() != before {
            self.save_peers(&peers)?;
        }
        Ok(false)
    }

    /// The network settings, with defaults for a missing file or missing fields.
    pub fn config(&self) -> Result<NetConfig> {
        Ok(read_json(&self.file("config.json"))?.unwrap_or_default())
    }

    /// Replaces the network settings.
    pub fn save_config(&self, config: &NetConfig) -> Result<()> {
        write_json(&self.file("config.json"), config)
    }

    /// Whether this replica joined a group and has not reconciled since.
    pub fn fresh_join(&self) -> bool {
        self.file("fresh-join").exists()
    }

    /// Sets or clears the fresh-join marker.
    pub fn set_fresh_join(&self, on: bool) -> Result<()> {
        let marker = self.file("fresh-join");
        if on {
            write_atomic(&marker, b"")
        } else {
            remove_if_exists(&marker)
        }
    }

    /// Leaves a command for the running engine.
    pub fn write_pending(&self, command: &PendingCommand) -> Result<()> {
        write_json(&self.file("command.pending"), command)
    }

    /// Reads and removes the pending command. The file is removed even when it is corrupt.
    pub fn take_pending(&self) -> Result<Option<PendingCommand>> {
        let path = self.file("command.pending");
        let Some(bytes) = read_optional(&path)? else {
            return Ok(None);
        };
        remove_if_exists(&path)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| json_corrupt(&path, &error))
    }

    /// Publishes the engine's status.
    pub fn write_status(&self, status: &Status) -> Result<()> {
        write_json(&self.file("status.json"), status)
    }

    /// The last published status, if any. A missing file is read up to four more times, waiting
    /// 10, 20, 30 and 40 ms before each (about 100 ms in total): the engine replaces it all the
    /// time, and a reader can hit the instant between two names.
    pub fn read_status(&self) -> Result<Option<Status>> {
        read_until_found(|| read_json(&self.file("status.json")))
    }

    /// Forgets the sync group but keeps the device key, device id and vault path. Leftover
    /// temporary files of the group files (they can hold the secret or a snapshot) go too, on a
    /// best-effort basis: one that cannot be deleted never fails the leave.
    pub fn clear_group(&self) -> Result<()> {
        GROUP_FILES
            .iter()
            .try_for_each(|name| remove_if_exists(&self.file(name)))?;
        self.remove_temporaries(&GROUP_FILES);
        Ok(())
    }

    /// Removes the temporary files a crash left behind for the state files the engine alone
    /// writes. Call it while holding the engine lock; the command line writes `command.pending`
    /// and `config.json` without the lock, so they are not touched. Best-effort, like `clear_group`.
    pub fn remove_stale_temporaries(&self, _lock: &EngineLock) {
        let mut stems = vec!["device.key", "device.id"];
        stems.extend(
            GROUP_FILES
                .iter()
                .filter(|name| **name != "command.pending"),
        );
        self.remove_temporaries(&stems);
    }

    /// Skips whatever cannot be deleted: a file held open, or a directory with a matching name.
    fn remove_temporaries(&self, stems: &[&str]) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name
                .to_str()
                .is_some_and(|name| is_temporary_of(name, stems))
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn fresh() -> (tempfile::TempDir, StateDir) {
        let tmp = tempfile::tempdir().unwrap();
        let state = StateDir::at(tmp.path().join("state")).unwrap();
        (tmp, state)
    }

    fn names(state: &StateDir) -> Vec<String> {
        let mut found: Vec<String> = std::fs::read_dir(state.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn should_choose_base_dir_from_environment() {
        for windows in [true, false] {
            let env = lookup(&[
                ("NS_STATE_DIR", "/x"),
                ("LOCALAPPDATA", "C:\\L"),
                ("HOME", "/h"),
            ]);
            assert_eq!(base_dir_from(windows, &env).unwrap(), PathBuf::from("/x"));
        }
        let env = lookup(&[("LOCALAPPDATA", "C:\\L")]);
        let expected = PathBuf::from("C:\\L").join("neurospace");
        assert_eq!(base_dir_from(true, &env).unwrap(), expected);
        let env = lookup(&[("XDG_DATA_HOME", "/d"), ("HOME", "/h")]);
        let expected = PathBuf::from("/d").join("neurospace");
        assert_eq!(base_dir_from(false, &env).unwrap(), expected);
        let home_default = PathBuf::from("/h").join(".local/share").join("neurospace");
        for pairs in [
            &[("HOME", "/h")][..],
            &[("XDG_DATA_HOME", ""), ("HOME", "/h")][..],
        ] {
            assert_eq!(base_dir_from(false, &lookup(pairs)).unwrap(), home_default);
        }
        for windows in [true, false] {
            let result = base_dir_from(windows, &lookup(&[("NS_STATE_DIR", "")]));
            assert!(matches!(result, Err(SyncError::NoStateDir)));
        }
    }

    #[test]
    fn should_name_vault_dir_by_path_hash() {
        let name = vault_dir_name("C:\\V", true);
        assert_eq!(name.len(), 16);
        assert!(name.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
        assert_eq!(name, vault_dir_name("c:\\v", true));
        assert_ne!(vault_dir_name("/V", false), vault_dir_name("/v", false));
        assert_ne!(vault_dir_name("/a", false), vault_dir_name("/b", false));
    }

    #[test]
    fn should_create_state_dir_and_record_vault_path() {
        let tmp = tempfile::tempdir().unwrap();
        let vault = tmp.path().join("vault");
        std::fs::create_dir(&vault).unwrap();
        let base = tmp.path().join("base");
        let state = StateDir::for_vault_in(&base, &vault).unwrap();
        let canonical = std::fs::canonicalize(&vault).unwrap();
        let canonical_text = canonical.to_string_lossy().into_owned();
        let expected = base
            .join("vaults")
            .join(vault_dir_name(&canonical_text, cfg!(windows)));
        assert_eq!(state.path(), expected);
        let recorded = std::fs::read_to_string(state.file("vault-path.txt")).unwrap();
        assert_eq!(recorded, canonical_text);
        let again = StateDir::for_vault_in(&base, &vault).unwrap();
        assert_eq!(again.path(), state.path());
    }

    #[test]
    fn should_hold_one_engine_lock_at_a_time() {
        let (_tmp, state) = fresh();
        let first = state.lock().unwrap();
        assert!(matches!(state.lock(), Err(SyncError::AlreadyRunning)));
        drop(first);
        assert!(state.lock().is_ok());
    }

    #[test]
    fn should_create_secret_once() {
        let (_tmp, state) = fresh();
        assert_eq!(state.secret().unwrap(), None);
        let secret = state.ensure_secret().unwrap();
        assert_eq!(state.ensure_secret().unwrap(), secret);
        assert_eq!(state.secret().unwrap(), Some(secret));
        let text = std::fs::read_to_string(state.file("secret")).unwrap();
        assert_eq!(text, to_hex(&secret));
        assert_eq!(text.len(), 64);
        std::fs::write(state.file("secret"), format!("{text}\n")).unwrap();
        assert_eq!(state.secret().unwrap(), Some(secret));
        std::fs::write(state.file("secret"), "zz").unwrap();
        assert!(matches!(
            state.secret(),
            Err(SyncError::CorruptState { .. })
        ));
    }

    #[test]
    fn should_store_device_key() {
        let (_tmp, state) = fresh();
        assert_eq!(state.device_key().unwrap(), None);
        state.save_device_key(&[7; 32]).unwrap();
        assert_eq!(state.device_key().unwrap(), Some([7; 32]));
        assert_eq!(state.device_id().unwrap(), None);
        state.save_device_id(&[8; 32]).unwrap();
        assert_eq!(state.device_id().unwrap(), Some([8; 32]));
    }

    #[cfg(unix)]
    #[test]
    fn should_keep_state_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let vault = tmp.path().join("vault");
        std::fs::create_dir(&vault).unwrap();
        let base = tmp.path().join("base");
        let state = StateDir::for_vault_in(&base, &vault).unwrap();
        state.save_secret(&[1; 32]).unwrap();
        state.save_device_key(&[2; 32]).unwrap();
        state.save_peers(&[]).unwrap();
        drop(state.lock().unwrap());
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&base), 0o700);
        assert_eq!(mode(state.path()), 0o700);
        for name in [
            "secret",
            "device.key",
            "peers.json",
            "vault-path.txt",
            "engine.lock",
        ] {
            assert_eq!(mode(&state.file(name)), 0o600, "{name}");
        }
    }

    #[test]
    fn should_leave_no_temporary_file_when_the_rename_fails() {
        let (_tmp, state) = fresh();
        std::fs::create_dir(state.file("peers.json")).unwrap();
        assert!(matches!(state.save_peers(&[]), Err(SyncError::Io { .. })));
        assert!(names(&state).iter().all(|n| !n.ends_with(".tmp")));
    }

    #[test]
    fn should_not_quote_file_content_in_corrupt_state_errors() {
        let (_tmp, state) = fresh();
        for content in [
            r#"{"join": 5 "SECRETSECRET""#,
            r#"{"leave": "SECRETSECRET"}"#,
        ] {
            std::fs::write(state.file("command.pending"), content).unwrap();
            let error = state.take_pending().unwrap_err();
            assert!(matches!(error, SyncError::CorruptState { .. }));
            assert!(!error.to_string().contains("SECRETSECRET"), "{error}");
        }
        std::fs::write(state.file("config.json"), r#"{"mdns": "SECRETSECRET"}"#).unwrap();
        assert!(
            !state
                .config()
                .unwrap_err()
                .to_string()
                .contains("SECRETSECRET")
        );
    }

    #[test]
    fn should_redact_join_ticket_in_debug_output() {
        let join = PendingCommand::Join("ns1/SECRETSECRET".to_string());
        assert_eq!(format!("{join:?}"), r#"Join("<redacted>")"#);
        assert_eq!(format!("{:?}", PendingCommand::Leave(true)), "Leave(true)");
    }

    #[test]
    fn should_merge_peers_by_id() {
        let (_tmp, state) = fresh();
        assert!(state.peers().unwrap().is_empty());
        let (id_a, id_b) = ("aa".repeat(32), "bb".repeat(32));
        let peer = |id: &str, addrs: &[&str]| PeerEntry {
            id: id.to_string(),
            addrs: addrs.iter().map(|a| (*a).to_string()).collect(),
        };
        assert!(state.add_peer(peer(&id_a, &["1.2.3.4:5"])).unwrap());
        assert!(
            !state
                .add_peer(peer(&id_a, &["1.2.3.4:5", "6.7.8.9:1"]))
                .unwrap()
        );
        assert_eq!(
            state.peers().unwrap(),
            vec![peer(&id_a, &["1.2.3.4:5", "6.7.8.9:1"])]
        );
        assert!(state.add_peer(peer(&id_b, &[])).unwrap());
        assert_eq!(
            state.peers().unwrap(),
            vec![peer(&id_a, &["1.2.3.4:5", "6.7.8.9:1"]), peer(&id_b, &[])]
        );
    }

    #[test]
    fn should_keep_the_oldest_peers_when_the_list_is_full() {
        let (_tmp, state) = fresh();
        let id = |n: usize| format!("{n:064x}");
        let peer = |n: usize| PeerEntry {
            id: id(n),
            addrs: Vec::new(),
        };
        let full: Vec<PeerEntry> = (0..MAX_STORED_PEERS).map(peer).collect();
        state.save_peers(&full).unwrap();
        assert!(!state.add_peer(peer(MAX_STORED_PEERS)).unwrap());
        let stored = state.peers().unwrap();
        assert_eq!(stored.len(), MAX_STORED_PEERS);
        assert!(stored.iter().all(|entry| entry.id != id(MAX_STORED_PEERS)));
        let extra = PeerEntry {
            id: id(0),
            addrs: vec!["1.2.3.4:5".to_string()],
        };
        assert!(!state.add_peer(extra).unwrap());
        assert_eq!(state.peers().unwrap()[0].addrs, ["1.2.3.4:5"]);
    }

    #[cfg(unix)]
    #[test]
    fn should_create_the_secret_readable_by_the_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, state) = fresh();
        state.save_secret(&[1; 32]).unwrap();
        let mode = std::fs::metadata(state.file("secret"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn should_default_config_and_accept_partial_files() {
        let (_tmp, state) = fresh();
        let default = NetConfig {
            mode: NetMode::Internet,
            bind_port: None,
            mdns: true,
        };
        assert_eq!(state.config().unwrap(), default);
        let config_from = |json: &str| {
            std::fs::write(state.file("config.json"), json).unwrap();
            state.config()
        };
        let lan = NetConfig {
            mode: NetMode::Lan,
            bind_port: Some(4000),
            mdns: true,
        };
        assert_eq!(
            config_from(r#"{"mode":"lan","bind_port":4000}"#).unwrap(),
            lan
        );
        let quiet = NetConfig {
            mdns: false,
            ..default
        };
        assert_eq!(config_from(r#"{"mdns":false}"#).unwrap(), quiet);
        assert!(matches!(
            config_from("{nope"),
            Err(SyncError::CorruptState { .. })
        ));
    }

    #[test]
    fn should_round_trip_config_when_saved() {
        let (_tmp, state) = fresh();
        let lan = NetConfig {
            mode: NetMode::Lan,
            bind_port: Some(4500),
            mdns: false,
        };
        state.save_config(&lan).unwrap();
        assert_eq!(state.config().unwrap(), lan);
    }

    #[test]
    fn should_set_and_clear_fresh_join_marker() {
        let (_tmp, state) = fresh();
        assert!(!state.fresh_join());
        state.set_fresh_join(true).unwrap();
        assert!(state.fresh_join());
        state.set_fresh_join(false).unwrap();
        assert!(!state.fresh_join());
        state.set_fresh_join(false).unwrap();
    }

    #[test]
    fn should_hand_over_pending_command_once() {
        let (_tmp, state) = fresh();
        state
            .write_pending(&PendingCommand::Join("ns1/x".to_string()))
            .unwrap();
        let text = std::fs::read_to_string(state.file("command.pending")).unwrap();
        assert_eq!(text, r#"{"join":"ns1/x"}"#);
        assert_eq!(
            state.take_pending().unwrap(),
            Some(PendingCommand::Join("ns1/x".to_string()))
        );
        assert!(!state.file("command.pending").exists());
        assert_eq!(state.take_pending().unwrap(), None);
        state.write_pending(&PendingCommand::Leave(true)).unwrap();
        let text = std::fs::read_to_string(state.file("command.pending")).unwrap();
        assert_eq!(text, r#"{"leave":true}"#);
    }

    #[test]
    fn should_remove_corrupt_pending_command_before_failing() {
        let (_tmp, state) = fresh();
        std::fs::write(state.file("command.pending"), "garbage").unwrap();
        assert!(matches!(
            state.take_pending(),
            Err(SyncError::CorruptState { .. })
        ));
        assert!(!state.file("command.pending").exists());
    }

    #[test]
    fn should_round_trip_status() {
        let (_tmp, state) = fresh();
        assert_eq!(state.read_status().unwrap(), None);
        let status = Status {
            pid: 42,
            device_id: "ab".repeat(32),
            addresses: vec!["1.2.3.4:5".to_string()],
            peers: vec![PeerStatus {
                id: "cd".repeat(32),
                connected: true,
            }],
            notes: 3,
            blocked: vec![BlockedNote {
                path: "a.md".to_string(),
                reason: "not UTF-8".to_string(),
            }],
            rejected_entries: 2,
            relay: Some("https://relay.example./".to_string()),
            last_error: Some("boom".to_string()),
            updated_unix: 1_700_000_000,
            mode: Some(NetMode::Lan),
            notices: vec!["watching is off".to_string()],
            busy: true,
        };
        state.write_status(&status).unwrap();
        assert_eq!(state.read_status().unwrap(), Some(status));
    }

    #[test]
    fn should_read_a_status_written_before_the_relay_field_existed() {
        let (_tmp, state) = fresh();
        let old = r#"{"pid":1,"device_id":"","addresses":[],"peers":[],"notes":0,"blocked":[],"last_error":null,"updated_unix":0}"#;
        std::fs::write(state.file("status.json"), old).unwrap();
        assert_eq!(state.read_status().unwrap().unwrap().relay, None);
    }

    #[test]
    fn should_read_an_old_status_without_the_new_fields() {
        let (_tmp, state) = fresh();
        let old = r#"{"pid":1,"device_id":"","addresses":[],"peers":[],"notes":0,"blocked":[],"last_error":null,"updated_unix":0}"#;
        std::fs::write(state.file("status.json"), old).unwrap();
        let status = state.read_status().unwrap().unwrap();
        assert_eq!(status.mode, None);
        assert!(status.notices.is_empty());
        assert!(!status.busy);
    }

    #[test]
    fn should_never_tear_status_json_when_two_threads_write_it() {
        use std::sync::atomic::AtomicUsize;
        let (_tmp, state) = fresh();
        let status = Status::default();
        state.write_status(&status).unwrap();
        let writers_left = AtomicUsize::new(2);
        let failures = AtomicUsize::new(0);
        let mut torn_reads = 0;
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    for _ in 0..200 {
                        if state.write_status(&status).is_err() {
                            failures.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                    writers_left.fetch_sub(1, Ordering::SeqCst);
                });
            }
            while writers_left.load(Ordering::SeqCst) > 0 {
                // Windows may refuse to open a file for an instant while a rename replaces it; that is
                // the rename's doing, not a torn file, so only a missing or unparsable file counts.
                match state.read_status() {
                    Ok(Some(read)) if read == status => {}
                    Err(SyncError::Io { .. }) => {}
                    _ => torn_reads += 1,
                }
            }
        });
        assert_eq!((failures.into_inner(), torn_reads), (0, 0));
    }

    fn named(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
            .collect()
    }

    #[test]
    fn should_return_no_names_when_the_file_is_missing() {
        let (_tmp, state) = fresh();
        assert!(state.names().unwrap().is_empty());
    }

    #[test]
    fn should_round_trip_names() {
        let (_tmp, state) = fresh();
        let saved = named(&[("ab12", "Laptop"), ("cd34", "Phone")]);
        state.save_names(&saved).unwrap();
        assert_eq!(state.names().unwrap(), saved);
    }

    #[test]
    fn should_sanitise_names_on_save_and_on_load() {
        let (_tmp, state) = fresh();
        let long = "x".repeat(60);
        let raw = named(&[
            ("a", "  Laptop \u{7}\n\t "),
            ("b", "   "),
            ("c", long.as_str()),
            ("d", "\u{0}\u{1b}"),
            ("e", "é".repeat(41).as_str()),
        ]);
        let expected = named(&[
            ("a", "Laptop"),
            ("c", &"x".repeat(40)),
            ("e", &"é".repeat(40)),
        ]);
        state.save_names(&raw).unwrap();
        assert_eq!(state.names().unwrap(), expected);
        let on_disk = serde_json::to_vec(&raw).unwrap();
        std::fs::write(state.file("names.json"), on_disk).unwrap();
        assert_eq!(state.names().unwrap(), expected);
    }

    #[test]
    fn should_strip_bidi_and_format_characters_from_names() {
        // Right-to-left override, isolates, marks, zero-width, BOM, soft hyphen, Arabic number sign.
        let hidden = [
            '\u{202a}',
            '\u{202e}',
            '\u{2066}',
            '\u{2069}',
            '\u{200e}',
            '\u{200f}',
            '\u{200b}',
            '\u{200d}',
            '\u{feff}',
            '\u{ad}',
            '\u{600}',
            '\u{e0041}',
        ];
        for c in hidden {
            let raw = format!("Lap{c}top");
            assert_eq!(sanitize_name(&raw), "Laptop", "U+{:04X}", c as u32);
        }
        assert_eq!(sanitize_name("\u{202e}gnp.exe"), "gnp.exe");
        assert_eq!(sanitize_name("\u{200b}\u{feff}"), "");
        // Ordinary non-ASCII text stays.
        assert_eq!(sanitize_name("Portátil – Łódź"), "Portátil – Łódź");
    }

    #[test]
    fn should_report_a_corrupt_names_file_and_leave_it_alone() {
        let (_tmp, state) = fresh();
        std::fs::write(state.file("names.json"), "{ nope").unwrap();
        assert!(matches!(state.names(), Err(SyncError::CorruptState { .. })));
        assert_eq!(std::fs::read(state.file("names.json")).unwrap(), b"{ nope");
        state.save_names(&named(&[("a", "Laptop")])).unwrap();
        assert_eq!(state.names().unwrap(), named(&[("a", "Laptop")]));
    }

    #[cfg(unix)]
    #[test]
    fn should_keep_names_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, state) = fresh();
        state.save_names(&named(&[("a", "Laptop")])).unwrap();
        let mode = std::fs::metadata(state.file("names.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn should_forget_group_but_keep_device_key() {
        let (_tmp, state) = fresh();
        let all = [
            "device.key",
            "device.id",
            "vault-path.txt",
            "secret",
            "peers.json",
            "names.json",
            "doc.snap",
            "doc.log",
            "base.json",
            "base.version",
            "fresh-join",
            "command.pending",
            "status.json",
        ];
        for name in all {
            std::fs::write(state.file(name), "x").unwrap();
        }
        let lock = state.lock().unwrap();
        state.clear_group().unwrap();
        drop(lock);
        assert_eq!(
            names(&state),
            ["device.id", "device.key", "engine.lock", "vault-path.txt"]
        );
        state.clear_group().unwrap();
    }

    #[test]
    fn should_remove_temporary_leftovers_of_group_files_when_clearing_the_group() {
        let (_tmp, state) = fresh();
        let leftovers = [
            "secret.12-3.tmp",
            "doc.snap.9-0.tmp",
            "status.json.1-2.tmp",
            "command.pending.7-7.tmp",
        ];
        let others = [
            "notes.12-3.tmp",
            "secret.tmp",
            "secret.12-3.tmp.bak",
            "secret.a-3.tmp",
            "secret.12-.tmp",
            "secret.-3.tmp",
            "device.key.1-1.tmp",
            "config.json.1-1.tmp",
        ];
        for name in leftovers.iter().chain(&others) {
            std::fs::write(state.file(name), "x").unwrap();
        }
        state.clear_group().unwrap();
        let mut expected: Vec<&str> = others.to_vec();
        expected.extend(
            ["device.id", "engine.lock", "vault-path.txt"]
                .iter()
                .filter(|n| state.file(n).exists()),
        );
        expected.sort_unstable();
        assert_eq!(names(&state), expected);
    }

    fn denied() -> io::Error {
        ErrorKind::PermissionDenied.into()
    }

    #[test]
    fn should_retry_an_operation_denied_twice_and_then_succeed() {
        let mut calls = 0;
        let result = retry_when_denied(|| {
            calls += 1;
            if calls <= 2 { Err(denied()) } else { Ok(calls) }
        });
        assert_eq!(result.unwrap(), 3);
    }

    #[test]
    fn should_give_up_after_five_denied_tries() {
        let mut calls = 0;
        let result: io::Result<()> = retry_when_denied(|| {
            calls += 1;
            Err(denied())
        });
        assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(calls, 5);
    }

    #[test]
    fn should_not_retry_any_other_error() {
        let mut calls = 0;
        let result: io::Result<()> = retry_when_denied(|| {
            calls += 1;
            Err(ErrorKind::NotFound.into())
        });
        assert_eq!(result.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(calls, 1);
    }

    #[test]
    fn should_find_a_status_that_appears_between_two_reads() {
        let (_tmp, state) = fresh();
        let status = Status::default();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                state.write_status(&status).unwrap();
            });
            assert_eq!(state.read_status().unwrap(), Some(status.clone()));
        });
    }

    #[test]
    fn should_read_five_times_before_calling_a_status_missing() {
        let mut reads = 0;
        let missing = read_until_found(|| {
            reads += 1;
            Ok::<Option<u8>, SyncError>(None)
        });
        assert_eq!((missing.unwrap(), reads), (None, 5));
        let mut reads = 0;
        let found = read_until_found(|| {
            reads += 1;
            Ok((reads == 2).then_some(7))
        });
        assert_eq!((found.unwrap(), reads), (Some(7), 2));
    }

    #[test]
    fn should_report_a_failed_status_read_at_once() {
        let mut reads = 0;
        let failed = read_until_found(|| {
            reads += 1;
            Err::<Option<u8>, _>(SyncError::NotConfigured)
        });
        assert!(failed.is_err());
        assert_eq!(reads, 1);
    }

    #[test]
    fn should_finish_clearing_the_group_when_a_leftover_cannot_be_deleted() {
        let (_tmp, state) = fresh();
        state.save_secret(&[1; 32]).unwrap();
        let stuck_dir = state.file("doc.snap.2-2.tmp");
        std::fs::create_dir(&stuck_dir).unwrap();
        std::fs::write(stuck_dir.join("inner"), "x").unwrap();
        std::fs::write(state.file("secret.3-3.tmp"), "x").unwrap();
        state.clear_group().unwrap();
        assert!(!state.file("secret").exists());
        assert!(!state.file("secret.3-3.tmp").exists());
        assert!(stuck_dir.join("inner").exists());
    }

    #[cfg(windows)]
    #[test]
    fn should_finish_clearing_the_group_when_a_leftover_is_held_open() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_tmp, state) = fresh();
        let leftover = state.file("secret.4-4.tmp");
        std::fs::write(&leftover, "x").unwrap();
        let held = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&leftover)
            .unwrap();
        state.clear_group().unwrap();
        drop(held);
        assert!(leftover.exists());
    }

    #[test]
    fn should_write_state_files_atomically() {
        let (_tmp, state) = fresh();
        state.save_peers(&[]).unwrap();
        state.save_secret(&[1; 32]).unwrap();
        assert!(names(&state).iter().all(|n| !n.ends_with(".tmp")));
    }

    #[test]
    fn should_parse_hex_of_exactly_64_characters() {
        let lower = "ab".repeat(32);
        assert_eq!(from_hex32(&lower), Some([0xab; 32]));
        assert_eq!(from_hex32(&lower.to_uppercase()), Some([0xab; 32]));
        assert_eq!(from_hex32(&lower[..62]), None);
        assert_eq!(from_hex32(&format!("{lower}00")), None);
        assert_eq!(from_hex32(&"é".repeat(32)), None);
        assert_eq!(to_hex(&[0x0f, 0xa0]), "0fa0");
    }

    #[test]
    fn should_generate_distinct_random_bytes() {
        let first: [u8; 32] = random_bytes().unwrap();
        let second: [u8; 32] = random_bytes().unwrap();
        assert_ne!(first, second);
    }
}
