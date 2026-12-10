//! What the welcome screen remembers: the typed path, the last error and the folder picker.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::state::jobs::{Job, Poll};
use crate::state::join_flow::{JoinForm, sanitize_vault_name};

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

/// Makes `<parent>/<sanitised name>` and returns it. An existing empty folder is accepted;
/// anything else that exists is refused and left alone. The last component is made with
/// `create_dir`, so a folder that appears meanwhile is never merged into.
pub fn create_vault(parent: &Path, name: &str) -> Result<PathBuf, String> {
    if !parent.is_dir() {
        return Err("Choose an existing parent folder.".to_owned());
    }
    let target = parent.join(sanitize_vault_name(name));
    match fs::create_dir(&target) {
        Ok(()) => Ok(target),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => reuse_empty(&target),
        Err(error) => Err(format!("Could not create {}: {error}", target.display())),
    }
}

fn reuse_empty(target: &Path) -> Result<PathBuf, String> {
    let empty = target.is_dir() && fs::read_dir(target).is_ok_and(|mut it| it.next().is_none());
    if empty {
        return Ok(target.to_path_buf());
    }
    Err(format!(
        "{} already exists and is not empty. Pick another name.",
        target.display()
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
    fn should_create_a_sanitised_empty_folder_under_the_parent() {
        let parent = tempfile::tempdir().unwrap();
        let made = create_vault(parent.path(), " My: vault. ").unwrap();
        assert_eq!(made, parent.path().join("My vault"));
        assert_eq!(std::fs::read_dir(&made).unwrap().count(), 0);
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
