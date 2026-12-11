//! Joining a shared vault from the welcome screen (spec 5.5): the form, the background job that
//! redeems the code and makes the folder, and the folder-name rules.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ns_sync::{
    InviteInput, NetConfig, NetMode, REDEEM_TIMEOUT, RedeemOptions, StateDir, Ticket,
    parse_invite_input, redeem,
};

use crate::log;
use crate::state::jobs::{Job, Poll};

/// The folder name when the invite gives none, or one that cannot be a folder name.
const DEFAULT_NAME: &str = "Shared vault";

/// The longest folder name kept, in characters.
const NAME_MAX_CHARS: usize = 64;

/// Names Windows refuses as a file name, with or without an extension.
const RESERVED: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|prefix| {
        let digit = stem.strip_prefix(prefix);
        digit.is_some_and(|d| matches!(d.chars().collect::<Vec<_>>()[..], [c] if c.is_ascii_digit() || "\u{b9}\u{b2}\u{b3}".contains(c)))
    });
    numbered || RESERVED.contains(&stem.as_str())
}

/// Unicode format characters (category Cf) that can hide or reorder text in a name: bidi
/// overrides and isolates, zero-width marks, the byte order mark and the like. std has no
/// category test, so the ranges are listed.
fn is_format_char(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// Removes what cannot be in a folder name, trims spaces and dots, keeps at most 64 characters;
/// an empty result or a Windows reserved name becomes `Shared vault`.
pub fn sanitize_vault_name(raw: &str) -> String {
    usable_vault_name(raw).unwrap_or_else(|| DEFAULT_NAME.to_owned())
}

/// What `sanitize_vault_name` keeps of `raw`, or `None` when nothing usable is left (empty, or a
/// Windows reserved name).
pub fn usable_vault_name(raw: &str) -> Option<String> {
    let edge = |c: char| c == ' ' || c == '.';
    let kept: String = raw
        .chars()
        .filter(|c| !c.is_control() && !is_format_char(*c) && !"<>:\"/\\|?*".contains(*c))
        .collect();
    let cut: String = kept
        .trim_matches(edge)
        .chars()
        .take(NAME_MAX_CHARS)
        .collect();
    let name = cut.trim_matches(edge);
    (!name.is_empty() && !is_reserved(name)).then(|| name.to_owned())
}

/// The first of `name`, `name (2)`, `name (3)`… that does not exist under `parent`.
pub fn vault_folder_for(parent: &Path, name: &str) -> PathBuf {
    let taken = |path: &Path| path.symlink_metadata().is_ok();
    let first = parent.join(name);
    if !taken(&first) {
        return first;
    }
    (2..)
        .map(|n| parent.join(format!("{name} ({n})")))
        .find(|path| !taken(path))
        .unwrap_or(first)
}

/// `<home>/Neurospace`, with the home folder read from `USERPROFILE` (Windows) or `HOME`.
pub fn default_join_parent(env: &dyn Fn(&str) -> Option<String>, windows: bool) -> Option<PathBuf> {
    let home = env(if windows { "USERPROFILE" } else { "HOME" })?;
    (!home.is_empty()).then(|| PathBuf::from(home).join("Neurospace"))
}

/// Removes `path` when it is an empty folder; anything else, a non-empty folder included, stays.
pub fn remove_empty_folder(path: &Path) {
    // `remove_dir` refuses a folder that holds anything, which is exactly the rule.
    if let Err(error) = fs::remove_dir(path) {
        log::record(&format!("kept {}: {error}", path.display()));
    }
}

/// What the join job produced: the new vault and the ticket to join with.
pub struct PreparedJoin {
    /// The vault folder, created and empty.
    pub vault: PathBuf,
    /// The group ticket; a password, never logged or printed.
    pub ticket: String,
}

impl fmt::Debug for PreparedJoin {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("PreparedJoin")
            .field("vault", &self.vault)
            .field("ticket", &"<redacted>")
            .finish()
    }
}

/// What a join needs besides the cancel flag.
#[derive(Clone)]
pub struct JoinRequest {
    /// The pasted invite code or ticket.
    pub input: String,
    /// The folder that will hold the new vault.
    pub parent: PathBuf,
    /// Whether to use only the local network.
    pub lan_only: bool,
    /// Where the sync state of the new vault is kept.
    pub state_base: PathBuf,
}

/// Redeems or parses the input, makes the vault folder and writes the network mode to its
/// `config.json`. Blocking: for a background thread. Once `cancel` is set, no folder is made.
pub fn prepare_join(request: &JoinRequest, cancel: &AtomicBool) -> Result<PreparedJoin, String> {
    let mode = if request.lan_only {
        NetMode::Lan
    } else {
        NetMode::Internet
    };
    let config = NetConfig {
        mode,
        ..NetConfig::default()
    };
    let (ticket, name) = ticket_and_name(&request.input, &config)?;
    if cancel.load(Ordering::SeqCst) {
        return Err("cancelled".to_owned());
    }
    let (parent, base) = (&request.parent, &request.state_base);
    let vault = create_vault(parent, &name, &config, base)?;
    log::record(&format!("join: vault created at {}", vault.display()));
    Ok(PreparedJoin {
        vault,
        ticket: ticket.to_string(),
    })
}

/// The ticket of `input` and the folder name for it: redeems a code, parses a ticket.
fn ticket_and_name(input: &str, config: &NetConfig) -> Result<(Ticket, String), String> {
    let text = |error: ns_sync::SyncError| error.to_string();
    match parse_invite_input(input).map_err(text)? {
        InviteInput::Ticket(ticket) => Ok((ticket, DEFAULT_NAME.to_owned())),
        InviteInput::Code(code) => {
            let options = RedeemOptions {
                config: config.clone(),
                hints: Vec::new(),
                timeout: REDEEM_TIMEOUT,
            };
            let payload = redeem(&code, &options).map_err(text)?;
            log::record("join: redeemed");
            Ok((payload.ticket, sanitize_vault_name(&payload.vault_name)))
        }
    }
}

/// Makes the folder and saves `config` for it; removes the folder again if that fails.
fn create_vault(
    parent: &Path,
    name: &str,
    config: &NetConfig,
    state_base: &Path,
) -> Result<PathBuf, String> {
    let fail = |what: &str, path: &Path, error: &dyn fmt::Display| {
        format!("could not {what} {}: {error}", path.display())
    };
    fs::create_dir_all(parent).map_err(|e| fail("create the folder", parent, &e))?;
    let vault = vault_folder_for(parent, name);
    fs::create_dir(&vault).map_err(|e| fail("create the folder", &vault, &e))?;
    let saved =
        StateDir::for_vault_in(state_base, &vault).and_then(|state| state.save_config(config));
    if let Err(error) = saved {
        remove_empty_folder(&vault);
        return Err(format!("could not save the network settings: {error}"));
    }
    Ok(vault)
}

/// The join card's fields, the picker for its folder and the job in progress.
pub struct JoinForm {
    /// The pasted invite code or ticket.
    pub input: String,
    /// The folder that will hold the new vault.
    pub parent: String,
    /// Whether to use only the local network.
    pub lan_only: bool,
    /// Why the last attempt failed.
    pub error: Option<String>,
    job: Option<Job<Result<PreparedJoin, String>>>,
    /// Set when the running job's result is no longer wanted.
    cancel: Arc<AtomicBool>,
    picker: Option<Job<Option<PathBuf>>>,
}

impl Default for JoinForm {
    fn default() -> JoinForm {
        let home = default_join_parent(&|key| std::env::var(key).ok(), cfg!(windows));
        JoinForm {
            input: String::new(),
            parent: home.map(|p| p.display().to_string()).unwrap_or_default(),
            lan_only: false,
            error: None,
            job: None,
            cancel: Arc::new(AtomicBool::new(false)),
            picker: None,
        }
    }
}

impl Drop for JoinForm {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

impl JoinForm {
    /// Whether the join job is running.
    pub fn is_joining(&self) -> bool {
        self.job.is_some()
    }

    /// Runs the join on its own thread; `wake` repaints the UI when it ends. Does nothing while
    /// a join is already running.
    pub fn start(&mut self, state_base: PathBuf, wake: impl Fn() + Send + 'static) {
        if self.job.is_some() {
            return;
        }
        self.error = None;
        let parent = self.parent.trim();
        if parent.is_empty() {
            self.error = Some("Choose a folder for shared vaults.".to_owned());
            return;
        }
        let request = JoinRequest {
            input: self.input.clone(),
            parent: PathBuf::from(parent),
            lan_only: self.lan_only,
            state_base,
        };
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let work = move || {
            let result = prepare_join(&request, &cancel);
            if let Err(error) = &result {
                log::record(&format!("join failed: {error}"));
            }
            result
        };
        self.job = Some(Job::spawn(work, wake));
    }

    /// Forgets the join in progress: a folder it has not made yet is never made.
    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.job = None;
    }

    /// Opens the folder dialog for the parent folder on its own thread.
    pub fn start_picker(
        &mut self,
        pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) {
        self.picker = Some(Job::spawn(pick, wake));
    }

    /// Whether the parent folder dialog is open.
    pub fn is_picking(&self) -> bool {
        self.picker.is_some()
    }

    /// Takes in a finished folder dialog and a finished join; returns the vault to open.
    pub fn poll(&mut self) -> Option<PreparedJoin> {
        self.poll_picker();
        self.poll_job()
    }

    fn poll_picker(&mut self) {
        let picked = match self.picker.as_ref().map(Job::poll) {
            None | Some(Poll::Running) => return,
            Some(Poll::Ready(folder)) => folder,
            Some(Poll::Lost) => None,
        };
        self.picker = None;
        if let Some(folder) = picked {
            self.parent = folder.display().to_string();
        }
    }

    fn poll_job(&mut self) -> Option<PreparedJoin> {
        let outcome = match self.job.as_ref()?.poll() {
            Poll::Running => return None,
            Poll::Ready(result) => result,
            Poll::Lost => {
                log::record("join failed: the job stopped unexpectedly");
                Err("joining stopped unexpectedly".to_owned())
            }
        };
        self.job = None;
        match outcome {
            Ok(prepared) => {
                // A pasted ticket is a password: do not keep it in the form.
                self.input.clear();
                Some(prepared)
            }
            Err(error) => {
                self.error = Some(format!("Could not join: {error}"));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use ns_sync::{NetMode, StateDir, Ticket};

    use super::*;

    #[test]
    fn should_sanitize_vault_names() {
        let long = "x".repeat(100);
        let cases = [
            ("..\\..\\Windows", "Windows"),
            ("CON", "Shared vault"),
            ("con.txt", "Shared vault"),
            ("com1", "Shared vault"),
            ("  ", "Shared vault"),
            ("a<b>c", "abc"),
            ("notes.", "notes"),
            (" my notes ", "my notes"),
            ("tab\there", "tabhere"),
            ("Console", "Console"),
            ("a\u{202e}b\u{2066}c\u{200b}d\u{feff}e", "abcde"),
            ("\u{200f}\u{202a}", "Shared vault"),
        ];
        for (raw, want) in cases {
            assert_eq!(sanitize_vault_name(raw), want, "for {raw:?}");
        }
        assert_eq!(sanitize_vault_name(&long), "x".repeat(64));
        let wide = "é".repeat(100);
        assert_eq!(sanitize_vault_name(&wide), "é".repeat(64));
    }

    #[test]
    fn should_clear_the_pasted_ticket_after_a_successful_join() {
        let mut form = JoinForm::default();
        form.input = ticket_text();
        let prepared = PreparedJoin {
            vault: PathBuf::from("v"),
            ticket: ticket_text(),
        };
        form.job = Some(Job::spawn(move || Ok(prepared), || {}));
        let mut got = None;
        while got.is_none() {
            got = form.poll_job();
            std::thread::yield_now();
        }
        assert!(form.input.is_empty());
    }

    #[test]
    fn should_pick_the_first_free_folder_name() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(vault_folder_for(dir.path(), "v"), dir.path().join("v"));
        std::fs::create_dir(dir.path().join("v")).unwrap();
        std::fs::create_dir(dir.path().join("v (2)")).unwrap();
        assert_eq!(vault_folder_for(dir.path(), "v"), dir.path().join("v (3)"));
    }

    #[test]
    fn should_default_to_home_neurospace() {
        let env = |key: &str| match key {
            "HOME" => Some("/home/u".to_owned()),
            "USERPROFILE" => Some("C:\\Users\\u".to_owned()),
            _ => None,
        };
        assert_eq!(
            default_join_parent(&env, false),
            Some(PathBuf::from("/home/u").join("Neurospace"))
        );
        assert_eq!(
            default_join_parent(&env, true),
            Some(PathBuf::from("C:\\Users\\u").join("Neurospace"))
        );
        assert_eq!(default_join_parent(&|_| None, false), None);
        assert_eq!(default_join_parent(&|_| Some(String::new()), false), None);
    }

    fn ticket_text() -> String {
        let ticket = Ticket {
            device_id: [1; 32],
            secret: [2; 32],
            addrs: Vec::new(),
        };
        ticket.to_string()
    }

    fn request(parent: &Path, lan_only: bool, base: &Path) -> JoinRequest {
        JoinRequest {
            input: ticket_text(),
            parent: parent.to_owned(),
            lan_only,
            state_base: base.to_owned(),
        }
    }

    fn run(request: &JoinRequest) -> Result<PreparedJoin, String> {
        prepare_join(request, &AtomicBool::new(false))
    }

    #[test]
    fn should_remove_an_empty_folder_and_keep_one_with_files() {
        let dir = tempfile::tempdir().unwrap();
        let (empty, full) = (dir.path().join("empty"), dir.path().join("full"));
        std::fs::create_dir(&empty).unwrap();
        std::fs::create_dir(&full).unwrap();
        std::fs::write(full.join("note.md"), "x").unwrap();
        remove_empty_folder(&empty);
        remove_empty_folder(&full);
        assert!(!empty.exists());
        assert!(full.join("note.md").is_file());
    }

    #[test]
    fn should_hide_the_ticket_when_a_prepared_join_is_debugged() {
        let prepared = PreparedJoin {
            vault: PathBuf::from("v"),
            ticket: "ns1/secret".to_owned(),
        };
        assert!(!format!("{prepared:?}").contains("secret"));
    }

    #[test]
    fn join_job_should_create_nothing_when_cancelled_before_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (parent, base) = (dir.path().join("p"), dir.path().join("state"));
        let cancelled = AtomicBool::new(true);
        let error = prepare_join(&request(&parent, false, &base), &cancelled).unwrap_err();
        assert_eq!(error, "cancelled");
        assert!(!parent.exists());
        assert!(!base.exists());
    }

    #[test]
    fn join_job_should_remove_the_folder_when_the_settings_cannot_be_saved() {
        let dir = tempfile::tempdir().unwrap();
        let (parent, base) = (dir.path().join("p"), dir.path().join("a-file"));
        std::fs::write(&base, "x").unwrap();
        assert!(run(&request(&parent, false, &base)).is_err());
        assert!(!parent.join("Shared vault").exists());
    }

    #[test]
    fn join_job_should_create_folder_and_config_from_a_ticket() {
        let dir = tempfile::tempdir().unwrap();
        let (parent, base) = (dir.path().join("Neurospace"), dir.path().join("state"));
        let prepared = run(&request(&parent, true, &base)).unwrap();
        assert_eq!(prepared.vault, parent.join("Shared vault"));
        assert!(prepared.vault.is_dir());
        assert_eq!(prepared.ticket, ticket_text());
        let state = StateDir::for_vault_in(&base, &prepared.vault).unwrap();
        assert_eq!(state.config().unwrap().mode, NetMode::Lan);
        let second = run(&request(&parent, false, &base)).unwrap();
        assert_eq!(second.vault, parent.join("Shared vault (2)"));
        let state = StateDir::for_vault_in(&base, &second.vault).unwrap();
        assert_eq!(state.config().unwrap().mode, NetMode::Internet);
    }

    #[test]
    fn join_job_should_leave_nothing_when_the_parent_is_unwritable() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("a-file");
        std::fs::write(&parent, "x").unwrap();
        let base = dir.path().join("state");
        let error = run(&request(&parent, false, &base)).unwrap_err();
        assert!(!error.is_empty());
        assert!(!error.contains("ns1/"));
        assert!(!parent.join("Shared vault").exists());
    }

    #[test]
    fn join_job_should_fail_on_bad_input_before_touching_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("p");
        let mut bad = request(&parent, false, dir.path());
        bad.input = "not a code".to_owned();
        let error = run(&bad).unwrap_err();
        assert!(!error.is_empty());
        assert!(!parent.exists());
    }
}
