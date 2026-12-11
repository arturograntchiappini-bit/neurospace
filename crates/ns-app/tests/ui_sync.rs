#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

#[allow(dead_code)] // this file uses only part of the shared helpers
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Context, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ns_app::app::{AppOptions, NeurospaceApp};
use ns_app::state::settings::Settings;
use ns_app::state::sync_panel::{EngineStatus, StartOutcome, SyncControl};
use ns_sync::{BlockedNote, InviteState, NetMode, PeerStatus, Status};
use tempfile::TempDir;

use common::{harness_for, run_until, settle};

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
    leaves: Arc<AtomicUsize>,
    /// The nicknames on "disk".
    names: Arc<Mutex<BTreeMap<String, String>>>,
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
            leaves: Arc::new(AtomicUsize::new(0)),
            names: Arc::new(Mutex::new(BTreeMap::new())),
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
        self.leaves.fetch_add(1, Ordering::SeqCst);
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

    fn names(&mut self) -> Result<BTreeMap<String, String>, String> {
        Ok(self.names.lock().unwrap().clone())
    }

    fn save_names(&mut self, names: &BTreeMap<String, String>) -> Result<(), String> {
        *self.names.lock().unwrap() = names.clone();
        Ok(())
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

/// Steps until a label is gone; fails after 10 s.
fn wait_until_gone(harness: &mut Harness<'static, NeurospaceApp>, label: &str) {
    let deadline = Instant::now() + DEADLINE;
    loop {
        harness.step();
        if harness.query_by_label(label).is_none() {
            return;
        }
        assert!(Instant::now() < deadline, "{label:?} never went away");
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
    // Not a pointer click: right after the label changes, the top bar's right-aligned cluster is
    // laid out one frame late, so the node's rect is where the pill was, and a click at its centre
    // can miss the pill (seen on Windows, where the frame after the status arrives is slower).
    pill.unwrap().click_accesskit();
    harness.run();
}

fn open_details(harness: &mut Harness<'static, NeurospaceApp>) {
    harness.get_by_label("Details").click_accesskit();
    harness.step();
    harness.step();
}

fn synced_control() -> FakeControl {
    let mut control = FakeControl::off();
    control.configured = true;
    control.status = Some(status());
    control
}

fn open_synced_window(control: FakeControl) -> (Harness<'static, NeurospaceApp>, TempDir) {
    let (mut harness, dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: Synced");
    open_window(&mut harness);
    wait_for_label(&mut harness, "Devices");
    (harness, dir)
}

fn top(harness: &Harness<'static, NeurospaceApp>, label: &str) -> f32 {
    harness.get_by_label(label).rect().top()
}

#[test]
fn should_lay_the_sync_window_out_in_the_guiding_order() {
    let (harness, _dir) = open_synced_window(synced_control());
    let order = [
        "Synced",
        "Invite a device",
        "Show QR and full ticket",
        "Devices",
        "Details",
        "Turn sync off",
    ];
    let tops: Vec<f32> = order.iter().map(|label| top(&harness, label)).collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    assert!(harness.get_by_label("Join").rect().top() - tops[1] < 1.0);
}

#[test]
fn should_name_devices_by_default_and_keep_ids_inside_details() {
    let (mut harness, _dir) = open_synced_window(synced_control());
    harness.get_by_label("Device aaaaaa");
    harness.get_by_label("Device bbbbbb");
    harness.get_by_label("Device dddddd");
    assert!(harness.query_by_label_contains(&"a".repeat(12)).is_none());
    assert!(harness.query_by_label_contains(&"d".repeat(12)).is_none());
    open_details(&mut harness);
    harness.get_by_label_contains(&"a".repeat(64));
    harness.get_by_label_contains(&"d".repeat(64));
}

fn rename_to(harness: &mut Harness<'static, NeurospaceApp>, old: &str, text: &str) {
    harness
        .get_by_label(&format!("Rename {old}"))
        .click_accesskit();
    harness.run();
    if !text.is_empty() {
        harness.get_by_label("Device name").type_text(text);
    }
    harness.run();
}

#[test]
fn should_save_a_local_name_with_enter() {
    let control = synced_control();
    let saved = control.names.clone();
    let (mut harness, _dir) = open_synced_window(control);
    rename_to(&mut harness, "Device aaaaaa", "Work laptop");
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("Work laptop");
    assert!(harness.query_by_label("Device aaaaaa").is_none());
    let deadline = Instant::now() + DEADLINE;
    while saved
        .lock()
        .unwrap()
        .get(&"a".repeat(64))
        .map(String::as_str)
        != Some("Work laptop")
    {
        assert!(Instant::now() < deadline, "name was never saved");
        harness.step();
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn should_cancel_a_rename_with_escape_and_keep_the_window_open() {
    let control = synced_control();
    let saved = control.names.clone();
    let (mut harness, _dir) = open_synced_window(control);
    rename_to(&mut harness, "Device aaaaaa", "Nope");
    harness.key_press(Key::Escape);
    harness.run();
    harness.get_by_label("Device aaaaaa");
    harness.get_by_label("Devices");
    assert!(saved.lock().unwrap().is_empty());
}

#[test]
fn should_show_a_saved_name_and_drop_an_empty_one() {
    let control = synced_control();
    control
        .names
        .lock()
        .unwrap()
        .insert("b".repeat(64), "Phone".to_owned());
    let (mut harness, _dir) = open_synced_window(control);
    wait_for_label(&mut harness, "Phone");
    rename_to(&mut harness, "Phone", "");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.key_press(Key::Backspace);
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("Device bbbbbb");
}

#[test]
fn enter_in_the_turn_off_question_should_keep_sync_on_never_turn_it_off() {
    let control = synced_control();
    let leaves = control.leaves.clone();
    let (mut harness, _dir) = open_synced_window(control);
    harness.get_by_label("Turn sync off").click_accesskit();
    harness.run();
    harness.get_by_label("Turn off");
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert!(harness.query_by_label("Turn off").is_none());
    harness.get_by_label("Turn sync off");
    assert_eq!(leaves.load(Ordering::SeqCst), 0);
}

#[test]
fn escape_in_the_turn_off_question_should_cancel_it_and_keep_the_window_open() {
    let control = synced_control();
    let (mut harness, _dir) = open_synced_window(control);
    harness.get_by_label("Turn sync off").click_accesskit();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert!(harness.query_by_label("Turn off").is_none());
    harness.get_by_label("Turn sync off");
}

#[test]
fn should_ask_before_turning_sync_off() {
    let control = synced_control();
    let leaves = control.leaves.clone();
    let (mut harness, _dir) = open_synced_window(control);
    harness.get_by_label("Turn sync off").click_accesskit();
    harness.run();
    harness.get_by_label("Keep sync on").click_accesskit();
    harness.run();
    assert_eq!(leaves.load(Ordering::SeqCst), 0);
    harness.get_by_label("Turn sync off").click_accesskit();
    harness.run();
    harness.get_by_label("Turn off").click_accesskit();
    let deadline = Instant::now() + DEADLINE;
    while leaves.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline, "never left");
        harness.step();
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn should_not_overlap_or_clip_the_sync_window_at_both_zoom_levels() {
    for zoom in [0.75, 2.0] {
        let (mut harness, _dir) = open_synced_window(synced_control());
        harness.ctx.set_zoom_factor(zoom);
        harness.run();
        open_details(&mut harness);
        let screen = harness.ctx.content_rect();
        let rects: Vec<(String, eframe::egui::Rect)> = harness
            .query_all_by_role(Role::Button)
            .filter(|node| node.rect().center().y > 60.0)
            .map(|node| {
                (
                    node.accesskit_node().label().unwrap_or_default(),
                    node.rect(),
                )
            })
            .collect();
        assert!(rects.len() >= 5, "{rects:?}");
        for (name, rect) in &rects {
            // Rows scroll vertically; only the width must fit.
            let fits = rect.left() >= screen.left() && rect.right() <= screen.right();
            assert!(fits, "{name} {rect:?} outside {screen:?} at {zoom}");
        }
        for (i, (a, ra)) in rects.iter().enumerate() {
            for (b, rb) in &rects[i + 1..] {
                let overlap = ra.intersect(*rb);
                let clear = overlap.width() <= 0.5 || overlap.height() <= 0.5;
                assert!(clear, "{a} overlaps {b} at {zoom}");
            }
        }
    }
}

/// The name of the focused button or disclosure header.
fn focused_name(harness: &Harness<'static, NeurospaceApp>) -> Option<String> {
    let button = harness
        .query_all_by_role(Role::Button)
        .find(|node| node.is_focused());
    if let Some(node) = button {
        return node.accesskit_node().label();
    }
    let header = harness.query_all_by_label("Details");
    header
        .into_iter()
        .any(|node| node.is_focused())
        .then(|| "Details".to_owned())
}

#[test]
fn should_tab_through_the_sync_window_in_layout_order() {
    let (mut harness, _dir) = open_synced_window(synced_control());
    harness.get_by_label("Invite a device").focus();
    harness.run();
    let mut order = Vec::new();
    for _ in 0..16 {
        order.extend(focused_name(&harness));
        harness.key_press(Key::Tab);
        harness.run();
    }
    let at = |name: &str| {
        order
            .iter()
            .position(|found| found == name)
            .unwrap_or_else(|| panic!("{name} not reached: {order:?}"))
    };
    let path = [
        "Invite a device",
        "Join",
        "Rename Device dddddd",
        "Rename Device aaaaaa",
        "Rename Device bbbbbb",
        "Details",
        "Turn sync off",
    ];
    let spots: Vec<usize> = path.iter().map(|name| at(name)).collect();
    assert!(spots.windows(2).all(|pair| pair[0] < pair[1]), "{order:?}");
}

#[test]
fn should_open_sync_window_and_show_sync_off() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Invite a device");
    harness.get_by_label("Join").click_accesskit();
    harness.run();
    harness.get_by_label("Paste an invite code or ticket");
    open_details(&mut harness);
    harness.get_by_label("Internet");
    harness.get_by_label("LAN only");
    assert!(harness.query_by_label("Turn sync off").is_none());
}

#[test]
fn should_close_sync_window_with_escape() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Invite a device");
    harness.key_press(Key::Escape);
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Invite a device").is_none());
}

#[test]
fn should_reset_the_join_form_when_the_window_is_closed_and_reopened() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Join").click_accesskit();
    harness.run();
    harness.get_by_label("Paste an invite code or ticket");
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Invite a device").is_none());
    open_window(&mut harness);
    harness.get_by_label("Invite a device");
    assert!(
        harness
            .query_by_label("Paste an invite code or ticket")
            .is_none()
    );
}

#[test]
fn should_show_ticket_after_create_invite() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Invite a device").click();
    wait_for_label(&mut harness, "Copy code");
    harness
        .get_by_label("Show QR and full ticket")
        .click_accesskit();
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
    harness.get_by_label("Invite a device").click();
    wait_for_label(&mut harness, "Creating invite…");
    let disabled = |harness: &Harness<'static, NeurospaceApp>, label: &str| {
        let node = harness.get_by_label(label);
        node.accesskit_node().is_disabled()
    };
    assert!(disabled(&harness, "Invite a device"));
    open_details(&mut harness);
    assert!(disabled(&harness, "LAN only"));
    wait_for_label(&mut harness, "Copy code");
    harness.step();
    assert!(!disabled(&harness, "Invite a device"));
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
    wait_for_label(&mut harness, "Details");
    open_details(&mut harness);
    harness.get_by_label("Relay: https://relay.example");
    harness.get_by_label("Sync is handled by another process (for example `ns sync run`).");
    harness.get_by_label("online");
    harness.get_by_label("offline");
    harness.get_by_label("Broken.md: blocked (not valid UTF-8)");
    for hidden in [
        "Invite a device",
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
    harness.run();
    harness.get_by_label("Turn off").click_accesskit();
    wait_until_gone(&mut harness, "Turn sync off");
}

#[test]
fn should_show_a_synced_pill_with_peers_online_in_its_tooltip_when_sync_runs() {
    let mut control = FakeControl::off();
    control.configured = true;
    control.status = Some(status());
    let (mut harness, _dir) = open_with(control);
    wait_for_label(&mut harness, "Sync: Synced");
    settle(&mut harness, "Sync: Synced");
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
    harness.get_by_label("Invite a device").click();
    wait_for_label(&mut harness, "Creating invite…");
    // `run` fails when the page keeps asking for frames, as a spinning spinner does.
    harness.run();
    harness.get_by_label("Creating invite…");
}

fn open_invite(control: FakeControl) -> (Harness<'static, NeurospaceApp>, TempDir) {
    let (mut harness, dir) = open_with(control);
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Invite a device").click();
    wait_for_label(&mut harness, "Copy code");
    (harness, dir)
}

#[test]
fn should_show_the_whole_invite_area_without_scrolling_on_a_large_screen() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    harness.set_size(eframe::egui::vec2(1440.0, 900.0));
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    harness.get_by_label("Invite a device").click();
    wait_for_label(&mut harness, "Copy code");
    // The QR section makes the window much taller than the invite alone.
    harness
        .get_by_label("Show QR and full ticket")
        .click_accesskit();
    wait_for_label(&mut harness, "Copy ticket");
    for _ in 0..8 {
        harness.step();
    }
    let screen = harness.ctx.content_rect();
    for label in [CODE, "Show QR and full ticket", "Expires in", "Cancel"] {
        let rect = harness.get_by_label_contains(label).rect();
        assert!(
            screen.contains_rect(rect),
            "{label}: {rect:?} off {screen:?}"
        );
    }
    // As tall as its content, so centred: equal room above and below.
    let top = harness.get_by_label("Sync").rect().top();
    let bottom = screen.bottom() - harness.get_by_label("Turn sync off").rect().bottom();
    assert!((top - bottom).abs() < 40.0, "not centred: {top} / {bottom}");
}

#[test]
fn should_not_repeat_the_pill_in_a_state_line() {
    let (mut harness, _dir) = open_with(FakeControl::off());
    wait_for_label(&mut harness, "Sync off");
    open_window(&mut harness);
    for line in ["Sync is off", "Sync is on", "Sync is starting…"] {
        assert!(harness.query_by_label(line).is_none(), "{line}");
    }
    let (harness, _dir) = open_synced_window(synced_control());
    assert!(harness.query_by_label("Sync is on").is_none());
}

#[test]
fn should_show_code_and_countdown_after_create_invite_code() {
    let (harness, _dir) = open_invite(FakeControl::off());
    harness.get_by_label(CODE);
    harness.get_by_label("Waiting…");
    harness.get_by_label_contains("Expires in 9:5");
    harness.get_by_label("Cancel");
    // Sync was turned on by the invite.
    harness.get_by_label("Turn sync off");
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
    harness.get_by_label("Cancel").click_accesskit();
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
    harness
        .get_by_label("Show QR and full ticket")
        .click_accesskit();
    wait_for_label(&mut harness, "Copy ticket");
    // With the QR section open the window scrolls: bring the button into view, as a user would.
    harness.get_by_label("Turn sync off").scroll_to_me();
    harness.step();
    harness.step();
    harness.get_by_label("Turn sync off").click_accesskit();
    harness.run();
    harness.get_by_label("Turn off").click_accesskit();
    wait_until_gone(&mut harness, "Turn sync off");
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
