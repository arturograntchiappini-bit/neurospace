#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[allow(dead_code)] // this file uses only part of the shared helpers
mod common;

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::Context;
use egui_kittest::kittest::Queryable;
use ns_app::app::{AppOptions, NeurospaceApp};
use ns_app::state::sync_panel::{EngineStatus, StartOutcome, SyncControl};
use ns_sync::NetMode;

use common::{harness_for, run_until};

const TICKET: &str = "ns1/0101010101010101010101010101010101010101010101010101010101010101/0202020202020202020202020202020202020202020202020202020202020202";

/// A control that remembers what it was asked to join.
struct Recorder(Arc<Mutex<Vec<String>>>);

impl SyncControl for Recorder {
    fn configured(&self) -> bool {
        false
    }
    fn start(&mut self) -> Result<StartOutcome, String> {
        Ok(StartOutcome::Started)
    }
    fn invite(&mut self) -> Result<String, String> {
        Err("not used".into())
    }
    fn invite_code(&mut self) -> Result<(String, Instant), String> {
        Err("not used".into())
    }
    fn invite_state(&mut self) -> Option<ns_sync::InviteState> {
        None
    }
    fn cancel_invite(&mut self) {}
    fn join(&mut self, ticket: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(ticket.to_owned());
        Ok(())
    }
    fn leave(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn status(&mut self) -> EngineStatus {
        EngineStatus::Unknown
    }
    fn set_mode(&mut self, _mode: NetMode) -> Result<StartOutcome, String> {
        Ok(StartOutcome::Started)
    }
    fn stop(&mut self) {}
    fn mode(&self) -> NetMode {
        NetMode::Internet
    }
}

#[test]
fn welcome_join_with_a_ticket_should_open_the_new_vault_and_send_join() {
    let dir = tempfile::tempdir().unwrap();
    let joins = Arc::new(Mutex::new(Vec::new()));
    let options = AppOptions {
        settings_path: dir.path().join("app.json"),
        state_base: dir.path().join("state"),
        vault: None,
    };
    let control = Box::new(Recorder(joins.clone()));
    let app = NeurospaceApp::with_sync_control(&Context::default(), options, control);
    let mut harness = harness_for(app);
    harness.run();
    let parent = dir.path().join("shared");
    harness.state_mut().set_join_fields(TICKET, &parent);
    harness.run();
    harness.get_by_label("Join").click_accesskit();
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    assert!(parent.join("Shared vault").is_dir());
    let deadline = Instant::now() + Duration::from_secs(10);
    while joins.lock().unwrap().is_empty() {
        harness.step();
        assert!(Instant::now() < deadline, "join was never sent");
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(*joins.lock().unwrap(), [TICKET]);
    harness.run();
    harness.get_by_label("Sync is on");
}

#[test]
fn welcome_join_should_show_the_error_and_stay_usable_when_the_input_is_bad() {
    let dir = tempfile::tempdir().unwrap();
    let options = AppOptions {
        settings_path: dir.path().join("app.json"),
        state_base: dir.path().join("state"),
        vault: None,
    };
    let mut harness = common::harness_from(options);
    harness.run();
    let parent = dir.path().join("shared");
    harness.state_mut().set_join_fields("not a code", &parent);
    harness.run();
    harness.get_by_label("Join").click_accesskit();
    run_until(&mut harness, "join error", |app| app.join_error().is_some());
    assert_eq!(harness.state().screen_name(), "welcome");
    assert!(!parent.exists());
    harness.get_by_label("Join");
}

#[test]
fn welcome_join_should_not_send_join_and_should_report_it_when_the_new_vault_cannot_open() {
    let dir = tempfile::tempdir().unwrap();
    let joins = Arc::new(Mutex::new(Vec::new()));
    let options = AppOptions {
        settings_path: dir.path().join("app.json"),
        state_base: dir.path().join("state"),
        vault: None,
    };
    let control = Box::new(Recorder(joins.clone()));
    let app = NeurospaceApp::with_sync_control(&Context::default(), options, control);
    let mut harness = harness_for(app);
    harness.run();
    let missing = dir.path().join("gone");
    harness
        .state_mut()
        .open_vault_and_join(missing, Some(TICKET.to_owned()));
    run_until(&mut harness, "join error", |app| app.join_error().is_some());
    assert_eq!(harness.state().screen_name(), "welcome");
    assert!(harness.state().welcome_error().is_none());
    assert!(harness.query_by_label("Retry").is_none());
    thread::sleep(Duration::from_millis(300));
    harness.run();
    assert!(joins.lock().unwrap().is_empty());
}

fn app_after_failed_join_open(dir: &std::path::Path, folder: &std::path::Path) -> NeurospaceApp {
    let options = AppOptions {
        settings_path: dir.join("app.json"),
        state_base: dir.join("state"),
        vault: None,
    };
    let control = Box::new(Recorder(Arc::default()));
    let mut app = NeurospaceApp::with_sync_control(&Context::default(), options, control);
    app.fail_opening(folder.to_owned(), "boom", true);
    app
}

#[test]
fn failed_join_open_should_remove_an_empty_vault_folder_and_report_on_the_join_card() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Shared vault");
    std::fs::create_dir(&folder).unwrap();
    let app = app_after_failed_join_open(dir.path(), &folder);
    assert!(!folder.exists());
    assert!(app.join_error().is_some_and(|e| e.contains("boom")));
}

#[test]
fn failed_join_open_should_keep_a_vault_folder_that_holds_files() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Shared vault");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("note.md"), "x").unwrap();
    let app = app_after_failed_join_open(dir.path(), &folder);
    assert!(folder.join("note.md").is_file());
    assert!(app.join_error().is_some());
}
