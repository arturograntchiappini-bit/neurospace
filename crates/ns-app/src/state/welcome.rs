//! What the welcome screen remembers: the typed path, the last error and the folder picker.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::state::jobs::{Job, Poll};
use crate::state::join_flow::{JoinForm, usable_vault_name};

/// The «Create vault» card: where the new folder goes and what it is called.
#[derive(Default)]
pub struct CreateForm {
    /// The parent folder.
    pub parent: String,
    /// The typed name; the folder gets its sanitised form.
    pub name: String,
    /// Why the last attempt was refused.
    pub error: Option<String>,
    picker: Option<Job<Option<PathBuf>>>,
}

impl CreateForm {
    /// Runs `pick` (the blocking folder dialog) on its own thread; `wake` repaints the UI.
    pub fn start_picker(
        &mut self,
        pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) {
        self.picker = Some(Job::spawn(pick, wake));
    }

    /// Whether a folder dialog is open.
    pub fn is_picking(&self) -> bool {
        self.picker.is_some()
    }

    /// Forgets a dialog still open.
    pub fn cancel_picker(&mut self) {
        self.picker = None;
    }

    /// Collects a finished dialog into the parent field.
    pub fn poll_picker(&mut self) {
        let Some(job) = self.picker.as_ref() else {
            return;
        };
        let picked = match job.poll() {
            Poll::Running => return,
            Poll::Ready(folder) => folder,
            Poll::Lost => None,
        };
        self.picker = None;
        if let Some(folder) = picked {
            self.parent = folder.display().to_string();
            self.error = None;
        }
    }

    /// Creates the folder; on refusal the reason is kept for the card.
    pub fn create(&mut self) -> Option<PathBuf> {
        match create_vault(Path::new(self.parent.trim()), &self.name) {
            Ok(path) => {
                self.error = None;
                Some(path)
            }
            Err(reason) => {
                self.error = Some(reason);
                None
            }
        }
    }
}

/// Makes `<parent>/<sanitised name>` and returns it. A name the sanitiser would replace
/// (reserved, or nothing left of it) is refused. An existing empty folder is reused; a file, a
/// link or a folder with anything in it is refused and left alone. The last component is made with
/// `create_dir`, so a folder that appears meanwhile is never written into unless it is empty.
pub fn create_vault(parent: &Path, name: &str) -> Result<PathBuf, String> {
    if !parent.is_dir() {
        return Err("Choose an existing parent folder.".to_owned());
    }
    let clean = vault_folder_name(name)?;
    let target = parent.join(clean);
    match fs::create_dir(&target) {
        Ok(()) => Ok(target),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => reuse_empty(&target),
        Err(error) => Err(format!("Could not create {}: {error}", target.display())),
    }
}

/// The folder name for what the user typed, or why it is refused.
fn vault_folder_name(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err("Type a name for the vault.".to_owned());
    }
    if typed.contains(['/', '\\']) {
        return Err("A vault name cannot contain / or \\. Pick a folder above instead.".to_owned());
    }
    let clean = usable_vault_name(typed)
        .ok_or_else(|| format!("“{typed}” cannot be used as a folder name."))?;
    // Refuse what the sanitiser would strip or cut, so the folder is named as typed.
    if clean != typed {
        return Err(UNUSABLE_CHARACTERS.to_owned());
    }
    Ok(clean)
}

const UNUSABLE_CHARACTERS: &str = "A vault name cannot contain < > : \" | ? *, control or \
    invisible characters, start or end with a dot, or be longer than 64 characters.";

/// Accepts `target` only when it is a real, empty folder (not a link, not a file).
fn reuse_empty(target: &Path) -> Result<PathBuf, String> {
    let shown = target.display();
    let kind =
        fs::symlink_metadata(target).map_err(|error| format!("Could not read {shown}: {error}"))?;
    if kind.file_type().is_symlink() {
        return Err(format!("{shown} is a link. Pick another name."));
    }
    if !kind.is_dir() {
        return Err(format!("{shown} is a file. Pick another name."));
    }
    if fs::read_dir(target).is_ok_and(|mut it| it.next().is_none()) {
        return Ok(target.to_path_buf());
    }
    Err(format!(
        "{shown} already exists and is not empty. Pick another name."
    ))
}

/// The welcome screen's text field, its last error and the folder dialog in progress.
#[derive(Default)]
pub struct WelcomeForm {
    /// The text of the path field.
    pub path: String,
    /// Why the last attempt to open a vault failed.
    pub error: Option<String>,
    /// The vault whose opening failed, so Retry can try it again.
    pub failed: Option<PathBuf>,
    /// A note for the user that is not an error, such as an unusable settings file.
    pub notice: Option<String>,
    /// The «Create vault» card.
    pub create: CreateForm,
    /// The «Join a shared vault» card.
    pub join: JoinForm,
    /// Which recent vaults no longer exist; `None` until the first look.
    missing: Option<Vec<PathBuf>>,
    picker: Option<Job<Option<PathBuf>>>,
}

impl WelcomeForm {
    /// Runs `pick` (the blocking folder dialog) on its own thread; `wake` repaints the UI.
    pub fn start_picker(
        &mut self,
        pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) {
        self.picker = Some(Job::spawn(pick, wake));
    }

    /// Looks at the disk once, not on every frame, for which of `recent` no longer exist.
    pub fn check_recent(&mut self, recent: &[PathBuf]) {
        self.missing
            .get_or_insert_with(|| recent.iter().filter(|p| !p.is_dir()).cloned().collect());
    }

    /// Whether `check_recent` found `path` missing.
    pub fn is_missing(&self, path: &PathBuf) -> bool {
        self.missing.as_ref().is_some_and(|m| m.contains(path))
    }

    /// Makes the next `is_missing` look at the disk again.
    pub fn forget_missing(&mut self) {
        self.missing = None;
    }

    /// Forgets a dialog still open: a folder it returns later is not opened.
    pub fn cancel_picker(&mut self) {
        self.picker = None;
    }

    /// Whether a folder dialog is open.
    pub fn is_picking(&self) -> bool {
        self.picker.is_some()
    }

    /// Collects a finished dialog. A picked folder fills the path field and clears the stale
    /// error; a cancelled or crashed dialog changes nothing.
    pub fn poll_picker(&mut self) -> Option<PathBuf> {
        let job = self.picker.as_ref()?;
        let picked = match job.poll() {
            Poll::Running => return None,
            Poll::Ready(folder) => folder,
            Poll::Lost => None,
        };
        self.picker = None;
        let folder = picked?;
        self.path = folder.display().to_string();
        self.error = None;
        Some(folder)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;

    fn poll_until_done(form: &mut WelcomeForm) -> Option<PathBuf> {
        let deadline = Instant::now() + Duration::from_secs(10);
        while form.is_picking() {
            if let Some(folder) = form.poll_picker() {
                return Some(folder);
            }
            assert!(Instant::now() < deadline, "picker never finished");
            thread::sleep(Duration::from_millis(20));
        }
        None
    }

    #[test]
    fn should_create_an_empty_folder_under_the_parent() {
        let parent = tempfile::tempdir().unwrap();
        let made = create_vault(parent.path(), " My vault ").unwrap();
        assert_eq!(made, parent.path().join("My vault"));
        assert_eq!(std::fs::read_dir(&made).unwrap().count(), 0);
    }

    #[test]
    fn should_refuse_a_name_the_sanitiser_would_change_instead_of_stripping_it() {
        let parent = tempfile::tempdir().unwrap();
        let long = "a".repeat(65);
        for raw in [
            "My:Vault",
            "a<b",
            "a|b",
            "q?",
            "a\u{202e}b",
            "tab\there",
            "Notes.",
            ".hidden",
            &long,
        ] {
            let error = create_vault(parent.path(), raw).unwrap_err();
            assert!(error.contains("cannot contain"), "{raw:?}: {error}");
            assert!(error.contains(':') && error.contains('?'), "{error}");
        }
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    #[test]
    fn should_accept_an_existing_empty_folder() {
        let parent = tempfile::tempdir().unwrap();
        std::fs::create_dir(parent.path().join("Empty")).unwrap();
        assert!(create_vault(parent.path(), "Empty").is_ok());
    }

    #[test]
    fn should_refuse_a_non_empty_folder_or_a_file_and_not_write_into_it() {
        let parent = tempfile::tempdir().unwrap();
        let full = parent.path().join("Full");
        std::fs::create_dir(&full).unwrap();
        std::fs::write(full.join("a.md"), "x").unwrap();
        let error = create_vault(parent.path(), "Full").unwrap_err();
        assert!(error.contains("is not empty"), "{error}");
        assert_eq!(std::fs::read_dir(&full).unwrap().count(), 1);
        std::fs::write(parent.path().join("File"), "x").unwrap();
        assert!(create_vault(parent.path(), "File").is_err());
    }

    #[test]
    fn should_refuse_names_the_sanitiser_would_replace() {
        let parent = tempfile::tempdir().unwrap();
        for raw in ["CON", "...", "<>?", "con.txt"] {
            let error = create_vault(parent.path(), raw).unwrap_err();
            assert!(error.contains("cannot be used"), "{raw}: {error}");
        }
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    #[test]
    fn should_refuse_separators_and_ask_for_a_name_when_blank() {
        let parent = tempfile::tempdir().unwrap();
        for raw in ["a/b", "../x", "..\\x", "a\\b"] {
            let error = create_vault(parent.path(), raw).unwrap_err();
            assert!(error.contains("cannot contain"), "{raw}: {error}");
        }
        let blank = create_vault(parent.path(), "  ").unwrap_err();
        assert_eq!(blank, "Type a name for the vault.");
        assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 0);
    }

    #[test]
    fn should_accept_names_that_merely_look_like_the_fallback() {
        let parent = tempfile::tempdir().unwrap();
        let made = create_vault(parent.path(), "Shared vault").unwrap();
        assert_eq!(made, parent.path().join("Shared vault"));
    }

    #[test]
    fn should_say_when_the_target_is_a_file() {
        let parent = tempfile::tempdir().unwrap();
        std::fs::write(parent.path().join("File"), "x").unwrap();
        let error = create_vault(parent.path(), "File").unwrap_err();
        assert!(error.contains("is a file"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn should_refuse_a_link_even_to_an_empty_folder() {
        let parent = tempfile::tempdir().unwrap();
        let real = parent.path().join("real");
        std::fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, parent.path().join("Link")).unwrap();
        let error = create_vault(parent.path(), "Link").unwrap_err();
        assert!(error.contains("is a link"), "{error}");
        assert_eq!(std::fs::read_dir(&real).unwrap().count(), 0);
    }

    #[test]
    fn should_refuse_a_parent_that_is_not_a_folder() {
        let parent = tempfile::tempdir().unwrap();
        assert!(create_vault(&parent.path().join("nope"), "V").is_err());
        assert!(create_vault(Path::new(""), "V").is_err());
    }

    #[test]
    fn should_fill_path_and_clear_stale_error_when_a_folder_is_picked() {
        let mut form = WelcomeForm {
            error: Some("Could not open the vault: old".to_owned()),
            ..WelcomeForm::default()
        };
        form.start_picker(|| Some(PathBuf::from("picked/vault")), || {});
        assert!(form.is_picking());
        let picked = poll_until_done(&mut form);
        assert_eq!(picked, Some(PathBuf::from("picked/vault")));
        assert_eq!(
            form.path,
            PathBuf::from("picked/vault").display().to_string()
        );
        assert_eq!(form.error, None);
        assert!(!form.is_picking());
    }

    #[test]
    fn should_forget_a_folder_dialog_that_is_still_open_when_it_is_cancelled() {
        let mut form = WelcomeForm::default();
        form.start_picker(|| Some(PathBuf::from("picked/vault")), || {});
        form.cancel_picker();
        assert!(!form.is_picking());
        assert_eq!(form.poll_picker(), None);
        assert_eq!(form.path, "");
    }

    #[test]
    fn should_keep_error_and_path_when_the_dialog_is_cancelled_or_lost() {
        let mut form = WelcomeForm {
            path: "typed".to_owned(),
            error: Some("Could not open the vault: old".to_owned()),
            ..WelcomeForm::default()
        };
        form.start_picker(|| None, || {});
        assert_eq!(poll_until_done(&mut form), None);
        form.start_picker(|| panic!("dialog crashed"), || {});
        assert_eq!(poll_until_done(&mut form), None);
        assert_eq!(form.path, "typed");
        assert!(form.error.is_some());
        assert!(!form.is_picking());
    }
}
