#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[allow(dead_code)] // this file uses only part of the shared helpers
mod common;

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Context, Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ns_app::app::{AppOptions, NeurospaceApp};
use ns_app::state::settings::Settings;
use ns_app::state::sync_panel::{EngineStatus, StartOutcome, SyncControl};
use ns_sync::{BlockedNote, InviteState, NetMode, PeerStatus, Status};
use tempfile::TempDir;

use common::{harness_for, run_until};

const TICKET: &str = "ns1/FAKE-TICKET";
const CODE: &str = "4821-tiger-lamp";
const DEADLINE: Duration = Duration::from_secs(10);

struct FakeControl {
    configured: bool,
    start: StartOutcome,
    start_error: Option<&'static str>,
    invite_delay: Duration,
    status: Option<Status>,
    mode: NetMode,
    /// What the invite is doing; a test changes it while the window is open.
    invite_state: Arc<Mutex<InviteState>>,
    cancels: Arc<AtomicUsize>,
    tickets: Arc<AtomicUsize>,
}

impl FakeControl {
    fn off() -> FakeControl {
        FakeControl {
            configured: false,
            start: StartOutcome::Started,
            start_error: None,
            invite_delay: Duration::ZERO,
            status: None,
            mode: NetMode::Internet,
            invite_state: Arc::new(Mutex::new(InviteState::Waiting)),
            cancels: Arc::new(AtomicUsize::new(0)),
            tickets: Arc::new(AtomicUsize::new(0)),
        }
    }
}

impl SyncControl for FakeControl {
    fn configured(&self) -> bool {
        self.configured
    }

    fn start(&mut self) -> Result<StartOutcome, String> {
        self.start_error
            .map_or(Ok(self.start), |error| Err(error.to_owned()))
    }

    fn invite(&mut self) -> Result<String, String> {
        self.tickets.fetch_add(1, Ordering::SeqCst);
        thread::sleep(self.invite_delay);
        Ok(TICKET.to_owned())
    }

    fn invite_code(&mut self) -> Result<(String, Instant), String> {
        thread::sleep(self.invite_delay);
        let expires = Instant::now() + Duration::from_secs(600);
        Ok((CODE.to_owned(), expires))
    }

    fn invite_state(&mut self) -> Option<InviteState> {
        Some(self.invite_state.lock().unwrap().clone())
    }

    fn cancel_invite(&mut self) {
        self.cancels.fetch_add(1, Ordering::SeqCst);
    }

    fn join(&mut self, _ticket: &str) -> Result<(), String> {
        Ok(())
    }

    fn leave(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn status(&mut self) -> EngineStatus {
        self.status
            .clone()
            .map_or(EngineStatus::Unknown, EngineStatus::Running)
    }

    fn set_mode(&mut self, mode: NetMode) -> Result<StartOutcome, String> {
        self.mode = mode;
        Ok(StartOutcome::Started)
    }

    fn stop(&mut self) {}

    fn mode(&self) -> NetMode {
        self.mode
    }
}

fn status() -> Status {
    let peer = |digit: char, connected| PeerStatus {
        id: digit.to_string().repeat(64),
        connected,
    };
    Status {
        device_id: "d".repeat(64),
        peers: vec![peer('a', true), peer('b', false)],
        blocked: vec![BlockedNote {
            path: "Broken.md".to_owned(),
            reason: "not valid UTF-8".to_owned(),
        }],
        relay: Some("https://relay.example".to_owned()),
        ..Status::default()
    }
}

/// A harness on a vault whose sync control is `control`; the directories must outlive it.
fn open_with(control: FakeControl) -> (Harness<'static, NeurospaceApp>, TempDir) {
    open_with_settings(control, Settings::default())
}

fn open_with_settings(
    control: FakeControl,
    settings: Settings,
) -> (Harness<'static, NeurospaceApp>, TempDir) {
    open_named(control, settings, "vault")
}

/// Like `open_with_settings`, with the vault folder called `folder`.
fn open_named(
    control: FakeControl,
    settings: Settings,
    folder: &str,
) -> (Harness<'static, NeurospaceApp>, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    settings.save(&dir.path().join("app.json")).unwrap();
    let vault = dir.path().join(folder);
    fs::create_dir_all(&vault).unwrap();
    fs::write(vault.join("Alpha.md"), "# Alpha\n").unwrap();
    let options = AppOptions {
        settings_path: dir.path().join("app.json"),
        state_base: dir.path().join("state"),
        vault: Some(vault),
    };
    let app = NeurospaceApp::with_sync_control(&Context::default(), options, Box::new(control));
    let mut harness = harness_for(app);
    run_until(&mut harness, "vault screen", |app| {
        app.screen_name() == "vault"
    });
    (harness, dir)
}

/// Steps until a label exists; fails after 10 s.
fn wait_for_label(harness: &mut Harness<'static, NeurospaceApp>, label: &str) {
    let deadline = Instant::now() + DEADLINE;
    loop {
        harness.step();
        if harness.query_by_label(label).is_some() {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {label:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn open_window(harness: &mut Harness<'static, NeurospaceApp>) {
    // The pill is the only button of the top bar that names the sync state.
    let pill = [
        "Sync off",
        "Sync: Syncing…",
        "Sync: Offline",
        "Sync: Synced",
        "Sync error",
        "Sync: No devices",
        "Sync: other app",
    ]
    .into_iter()
    .find_map(|label| harness.query_by_role_and_label(Role::Button, label));
    pill.unwrap().click();
    harness.run();
}

#[test]
fn should_open_sync_window_and_show_sync_off() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Sync is off");
    harness.get_by_label("Create invite code");
    harness.get_by_label("Paste an invite code or ticket");
    harness.get_by_label("Internet");
    harness.get_by_label("LAN only");
    assert!(harness.query_by_label("Turn sync off").is_none());
}

#[test]
fn should_close_sync_window_with_escape() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Create invite code");
    harness.key_press(Key::Escape);
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Create invite code").is_none());
}

#[test]
fn should_show_ticket_after_create_invite() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Create invite code").click();
    wait_for_label(&mut harness, "Copy code");
    harness.get_by_label("Show QR and full ticket").click();
    wait_for_label(&mut harness, "Copy ticket");
    let field = harness.get_by_label("Invite ticket");
    assert_eq!(field.accesskit_node().value().as_deref(), Some(TICKET));
    harness.get_by_label("Anyone with this ticket can join your notes. Share it privately.");
    harness.get_by_label("Turn sync off");
    let ctx = harness.ctx.clone();
    let named = |name: &str| {
        let manager = ctx.tex_manager();
        let manager = manager.read();
        manager.allocated().any(|(_, meta)| meta.name == name)
    };
    assert!(named("ns-qr"));
}

#[test]
fn should_disable_buttons_while_busy() {
    let mut control = FakeControl::off();
    control.invite_delay = Duration::from_secs(4);
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Create invite code").click();
    wait_for_label(&mut harness, "Creating invite…");
    let disabled = |harness: &Harness<'static, NeurospaceApp>, label: &str| {
        let node = harness.get_by_label(label);
        node.accesskit_node().is_disabled()
    };
    assert!(disabled(&harness, "Create invite code"));
    assert!(disabled(&harness, "LAN only"));
    wait_for_label(&mut harness, "Copy code");
    harness.step();
    assert!(!disabled(&harness, "Create invite code"));
    assert!(harness.query_by_label("Creating invite…").is_none());
}

#[test]
fn should_show_read_only_status_when_handled_elsewhere() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.start = StartOutcome::HandledElsewhere;
    control.status = Some(status());
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: Synced");
    open_window(&mut harness);
    wait_for_label(&mut harness, "Relay: https://relay.example");
    harness.get_by_label("Sync is handled by another process (for example `ns sync run`).");
    harness.get_by_label("online");
    harness.get_by_label("offline");
    harness.get_by_label("Broken.md: blocked (not valid UTF-8)");
    for hidden in [
        "Create invite code",
        "Paste an invite code or ticket",
        "Join",
        "Turn sync off",
        "LAN only",
    ] {
        assert!(
            harness.query_by_label(hidden).is_none(),
            "{hidden} is shown"
        );
    }
}

#[test]
fn should_offer_turn_sync_off_when_the_engine_failed_to_start() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.start_error = Some("state is corrupt");
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync error");
    open_window(&mut harness);
    harness.get_by_label("Sync is not running: state is corrupt");
    // kittest's pointer click lands ~13 px off this button once the QR header is in the window
    // (the accesskit rect and the drawn rect disagree); the accesskit action is exact.
    harness.get_by_label("Turn sync off").click_accesskit();
    wait_for_label(&mut harness, "Sync off");
}

#[test]
fn should_show_a_synced_pill_with_peers_online_in_its_tooltip_when_sync_runs() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.status = Some(status());
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: Synced");
    harness.get_by_label("Sync: Synced").hover();
    harness.run();
    harness.get_by_label("Synced: 1 of 2 peers online");
    assert_eq!(
        harness.query_all_by_label_contains("peers online").count(),
        1
    );
}

#[test]
fn should_show_an_offline_pill_when_no_peer_is_online() {
    let mut control = FakeControl::off();
    control.configured = true;
    let mut offline = status();
    offline
        .peers
        .iter_mut()
        .for_each(|peer| peer.connected = false);
    control.status = Some(offline);
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: Offline");
}

#[test]
fn should_show_no_devices_when_sync_runs_without_paired_peers() {
    let mut control = FakeControl::off();
    control.configured = true;
    let mut alone = status();
    alone.peers.clear();
    control.status = Some(alone);
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: No devices");
}

#[test]
fn should_show_a_neutral_pill_when_another_process_runs_the_engine_and_no_status_is_readable() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.start = StartOutcome::HandledElsewhere;
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: other app");
    assert!(harness.query_by_label("Sync: Syncing…").is_none());
}

#[test]
fn should_show_a_syncing_pill_while_a_round_runs() {
    let mut control = FakeControl::off();
    control.configured = true;
    let mut busy = status();
    busy.busy = true;
    control.status = Some(busy);
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: Syncing…");
}

#[test]
fn should_show_a_sync_error_pill_when_the_engine_fails_to_start() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.start_error = Some("boom");
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync error");
}

#[test]
fn should_not_animate_a_spinner_when_reduce_motion_is_on() {
    let mut control = FakeControl::off();
    control.invite_delay = Duration::from_secs(2);
    let settings = Settings {
        reduce_motion: true,
        ..Settings::default()
    };
    let (mut harness, _dir) = open_with_settings(control, settings);
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Create invite code").click();
    wait_for_label(&mut harness, "Creating invite…");
    // `run` fails when the page keeps asking for frames, as a spinning spinner does.
    harness.run();
    harness.get_by_label("Creating invite…");
}

fn open_invite(control: FakeControl) -> (Harness<'static, NeurospaceApp>, TempDir) {
    let (mut harness, dir) = open_with(control);
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Create invite code").click();
    wait_for_label(&mut harness, "Copy code");
    (harness, dir)
}

#[test]
fn should_show_code_and_countdown_after_create_invite_code() {
    let (harness, _dir) = open_invite(FakeControl::off());
    harness.get_by_label(CODE);
    harness.get_by_label("Waiting…");
    harness.get_by_label_contains("Expires in 9:5");
    harness.get_by_label("Cancel");
    // The window state: sync turned on by the invite.
    harness.get_by_label("Sync is on");
}

fn wait_after_state(state: InviteState, shown: &str) {
    let control = FakeControl::off();
    *control.invite_state.lock().unwrap() = state;
    let (mut harness, _dir) = open_invite(control);
    wait_for_label(&mut harness, shown);
}

#[test]
fn should_show_the_wrong_attempt_message() {
    wait_after_state(
        InviteState::WrongCode,
        "Someone tried a wrong code; the invite was cancelled. Create a new one.",
    );
}

#[test]
fn should_show_joined() {
    wait_after_state(InviteState::Joined, "Joined ✓");
}

#[test]
fn should_show_expired() {
    wait_after_state(
        InviteState::Expired,
        "The invite expired. Create a new one.",
    );
}

#[test]
fn should_cancel_the_invite_when_the_window_closes() {
    let control = FakeControl::off();
    let cancels = control.cancels.clone();
    let (mut harness, _dir) = open_invite(control);
    harness.key_press(Key::Escape);
    let deadline = Instant::now() + DEADLINE;
    while cancels.load(Ordering::SeqCst) == 0 {
        harness.step();
        assert!(Instant::now() < deadline, "the invite was not cancelled");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn should_cancel_the_invite_with_the_cancel_button() {
    let control = FakeControl::off();
    let cancels = control.cancels.clone();
    let (mut harness, _dir) = open_invite(control);
    harness.get_by_label("Cancel").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Copy code").is_none());
    let deadline = Instant::now() + DEADLINE;
    while cancels.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline, "the invite was not cancelled");
        harness.step();
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn should_not_ask_for_a_ticket_again_after_turning_sync_off_with_the_qr_section_open() {
    let control = FakeControl::off();
    let tickets = control.tickets.clone();
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Show QR and full ticket").click();
    wait_for_label(&mut harness, "Copy ticket");
    // With the QR section open the window scrolls: bring the button into view, as a user would.
    harness.get_by_label("Turn sync off").scroll_to_me();
    harness.step();
    harness.step();
    harness.get_by_label("Turn sync off").click_accesskit();
    wait_for_label(&mut harness, "Sync is off");
    for _ in 0..40 {
        harness.step();
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(tickets.load(Ordering::SeqCst), 1);
    assert!(harness.query_by_label("Copy ticket").is_none());
}

/// The top bar at `width` points with a 60-character vault name and the pill `label` showing.
fn assert_bar_fits_with_pill(width: f32, label: &str, setup: impl FnOnce(&mut FakeControl)) {
    let mut control = FakeControl::off();
    control.configured = true;
    setup(&mut control);
    let name = "a-very-long-vault-name-of-sixty-characters-or-so-for-the-bar".to_owned();
    let (mut harness, _dir) = open_named(control, Settings::default(), &name);
    harness.set_size(eframe::egui::vec2(width, 600.0));
    wait_for_label(&mut harness, label);
    harness.run();
    common::assert_top_bar_fits(&harness);
}

#[test]
fn should_fit_the_top_bar_with_a_long_vault_name_and_every_wide_pill() {
    for width in [700.0, 760.0, 900.0] {
        assert_bar_fits_with_pill(width, "Sync error", |c| c.start_error = Some("boom"));
        assert_bar_fits_with_pill(width, "Sync: Syncing…", |c| {
            let mut busy = status();
            busy.busy = true;
            c.status = Some(busy);
        });
        assert_bar_fits_with_pill(width, "Sync: other app", |c| {
            c.start = StartOutcome::HandledElsewhere;
        });
        assert_bar_fits_with_pill(width, "Sync: No devices", |c| {
            let mut alone = status();
            alone.peers.clear();
            c.status = Some(alone);
        });
    }
}

#[test]
fn should_keep_the_pill_name_with_its_context_when_it_is_only_an_icon() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.status = Some(status());
    let (mut harness, _dir) = open_with(control);
    harness.set_size(eframe::egui::vec2(500.0, 600.0));
    wait_for_label(&mut harness, "Sync: Synced");
    harness.get_by_role_and_label(Role::Button, "Sync: Synced");
}
