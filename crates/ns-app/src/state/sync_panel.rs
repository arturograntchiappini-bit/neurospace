//! The sync window's model and the background worker that serves the sync engine (spec 9.5).
//! Nothing here draws and nothing here makes its caller wait.
//!
//! A ticket carries the group secret: it appears only in `SyncPanel::ticket` and in the
//! messages that carry it, and every `Debug` impl below prints `<redacted>` in its place.

use std::collections::BTreeMap;
use std::fmt;
use std::mem;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ns_sync::{InviteInput, InviteState, NetMode, Status, parse_invite_input, sanitize_name};

use crate::log;
use crate::state::panels::counted;

const WINDOW_REFRESH: Duration = Duration::from_secs(2);
const IDLE_REFRESH: Duration = Duration::from_secs(10);
const STOP_POLL: Duration = Duration::from_millis(20);

/// What `SyncControl::start` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartOutcome {
    /// This process runs the engine now.
    Started,
    /// Another process holds the engine lock of the vault.
    HandledElsewhere,
}

/// What a status refresh found out about the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineStatus {
    /// The engine's status, or the status file of the process that runs it.
    Running(Status),
    /// Nothing new: the engine did not answer, or no fresh status file exists.
    Unknown,
    /// The engine this process started has ended without being asked to. `configured` says
    /// whether the vault still has a sync group.
    Gone {
        /// Whether a group secret still exists.
        configured: bool,
    },
}

/// What the sync window needs from the engine. Every call may block, so the window only
/// reaches an implementation through a `SyncWorker`.
pub trait SyncControl: Send {
    /// Whether the vault has a sync group (a group secret exists).
    fn configured(&self) -> bool;
    /// Starts the engine; `HandledElsewhere` when another process already runs it.
    fn start(&mut self) -> Result<StartOutcome, String>;
    /// A ticket for this device and group; starts the engine if needed.
    fn invite(&mut self) -> Result<String, String>;
    /// Starts an invite (and the engine, if needed); returns its code text and when it expires.
    /// Replaces an invite that still waits.
    fn invite_code(&mut self) -> Result<(String, Instant), String>;
    /// Where the invite stands; `None` when there is none. A finished invite is reported once.
    fn invite_state(&mut self) -> Option<InviteState>;
    /// Ends a waiting invite and its temporary endpoint; does nothing without one.
    fn cancel_invite(&mut self);
    /// Joins the group of `text`, an invite code or a ticket; starts the engine if needed. A code
    /// is redeemed first, which may take up to 30 s.
    fn join(&mut self, text: &str) -> Result<(), String>;
    /// Leaves the group, then stops the engine.
    fn leave(&mut self) -> Result<(), String>;
    /// What is known about the engine now; the status file when another process runs it.
    fn status(&mut self) -> EngineStatus;
    /// Saves the network mode and restarts the engine if it runs. `HandledElsewhere` when the
    /// restart lost the lock to another process; `Started` otherwise, also when nothing ran.
    fn set_mode(&mut self, mode: NetMode) -> Result<StartOutcome, String>;
    /// Stops the engine and waits until it released the vault.
    fn stop(&mut self);
    /// The saved network mode.
    fn mode(&self) -> NetMode;
    /// The local device nicknames by device id; none by default.
    fn names(&mut self) -> Result<BTreeMap<String, String>, String> {
        Ok(BTreeMap::new())
    }
    /// Saves the local device nicknames.
    fn save_names(&mut self, _names: &BTreeMap<String, String>) -> Result<(), String> {
        Ok(())
    }
}

/// Something the window asks the worker to do.
pub enum Request {
    /// Try to start the engine again (the lock decides who runs it).
    Start,
    /// Create a ticket.
    Invite,
    /// Create an invite code.
    InviteCode,
    /// Cancel the waiting invite.
    CancelInvite,
    /// Join the group of this ticket.
    Join(String),
    /// Leave the group and stop the engine.
    Leave,
    /// Switch the network mode.
    SetMode(NetMode),
    /// Read the status again.
    RefreshStatus,
    /// Read the local device nicknames.
    LoadNames,
    /// Save these local device nicknames.
    SaveNames(BTreeMap<String, String>),
    /// Stop the engine and end the worker.
    Stop,
}

impl fmt::Debug for Request {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Request::Start => out.write_str("Start"),
            Request::Invite => out.write_str("Invite"),
            Request::InviteCode => out.write_str("InviteCode"),
            Request::CancelInvite => out.write_str("CancelInvite"),
            Request::Join(_) => out.write_str("Join(<redacted>)"),
            Request::Leave => out.write_str("Leave"),
            Request::SetMode(mode) => out.debug_tuple("SetMode").field(mode).finish(),
            Request::RefreshStatus => out.write_str("RefreshStatus"),
            Request::LoadNames => out.write_str("LoadNames"),
            Request::SaveNames(_) => out.write_str("SaveNames(<names>)"),
            Request::Stop => out.write_str("Stop"),
        }
    }
}

/// The worker's answer to a request, or its first word after it started.
pub enum Reply {
    /// The vault has no sync group, so no engine was started.
    NotConfigured,
    /// The engine was started, or someone else runs it.
    Started(Result<StartOutcome, String>),
    /// The ticket, or why there is none.
    Invited(Result<String, String>),
    /// The code and its expiry, or why there is none.
    InviteCode(Result<(String, Instant), String>),
    /// Where the invite stands, sent with every status refresh while one waits.
    InviteState(Option<InviteState>),
    /// Whether joining worked.
    Joined(Result<(), String>),
    /// Whether leaving worked.
    Left(Result<(), String>),
    /// Whether the mode was saved and the engine restarted, and who runs the engine now.
    ModeSet(Result<StartOutcome, String>),
    /// What a refresh found out.
    Status(EngineStatus),
    /// The device nicknames now on disk, or why they could not be read or saved.
    Names(Result<BTreeMap<String, String>, String>),
    /// The worker ended.
    Stopped,
}

impl fmt::Debug for Reply {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reply::NotConfigured => out.write_str("NotConfigured"),
            Reply::Started(result) => out.debug_tuple("Started").field(result).finish(),
            Reply::Invited(Ok(_)) => out.write_str("Invited(Ok(<redacted>))"),
            Reply::Invited(Err(error)) => write!(out, "Invited(Err({error:?}))"),
            Reply::InviteCode(Ok((_, expires))) => {
                write!(out, "InviteCode(Ok(<redacted>, {expires:?}))")
            }
            Reply::InviteCode(Err(error)) => write!(out, "InviteCode(Err({error:?}))"),
            Reply::InviteState(state) => out.debug_tuple("InviteState").field(state).finish(),
            Reply::Joined(result) => out.debug_tuple("Joined").field(result).finish(),
            Reply::Left(result) => out.debug_tuple("Left").field(result).finish(),
            Reply::ModeSet(result) => out.debug_tuple("ModeSet").field(result).finish(),
            Reply::Status(status) => out.debug_tuple("Status").field(status).finish(),
            Reply::Names(result) => write!(out, "Names({})", result.is_ok()),
            Reply::Stopped => out.write_str("Stopped"),
        }
    }
}

/// A `SyncControl` on its own thread, served through channels.
pub struct SyncWorker {
    requests: Sender<Request>,
    replies: Receiver<Reply>,
    thread: JoinHandle<()>,
    mode: NetMode,
}

impl SyncWorker {
    /// Runs `control` on a new thread. The thread first starts the engine when the vault has a
    /// sync group (replying `Started`) and otherwise starts nothing (replying `NotConfigured`,
    /// spec 9.5); then it serves requests one at a time. `wake` is called after every reply.
    pub fn spawn(control: Box<dyn SyncControl>, wake: impl Fn() + Send + 'static) -> SyncWorker {
        let mode = control.mode();
        let (requests, inbox) = mpsc::channel();
        let (outbox, replies) = mpsc::channel();
        let thread = thread::spawn(move || run(control, &inbox, &outbox, &wake));
        SyncWorker {
            requests,
            replies,
            thread,
            mode,
        }
    }

    /// The network mode saved when the worker was created.
    pub fn mode(&self) -> NetMode {
        self.mode
    }

    /// Queues `request`; never waits.
    pub fn send(&self, request: Request) {
        // A send fails only when the worker has ended: nobody is left to serve it.
        let _ = self.requests.send(request);
    }

    /// The replies that arrived since the last call.
    pub fn poll(&self) -> Vec<Reply> {
        self.replies.try_iter().collect()
    }

    /// Asks the worker to stop its engine and waits up to `timeout` for the thread to end.
    /// False when it did not end in time (a call to the engine is still running).
    pub fn stop_and_join(self, timeout: Duration) -> bool {
        self.send(Request::Stop);
        let deadline = Instant::now() + timeout;
        while !self.thread.is_finished() {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(STOP_POLL);
        }
        self.thread.join().is_ok()
    }
}

fn run(
    mut control: Box<dyn SyncControl>,
    inbox: &Receiver<Request>,
    outbox: &Sender<Reply>,
    wake: &impl Fn(),
) {
    let send = |reply| {
        // A send fails only when the window side is gone.
        let _ = outbox.send(reply);
        wake();
    };
    send(first_reply(control.as_mut()));
    let mut watching = false;
    // Also ends when the `SyncWorker` is dropped: the engine never outlives its owner.
    while let Ok(request) = inbox.recv() {
        let refresh = matches!(request, Request::RefreshStatus);
        let Some(reply) = answer(control.as_mut(), request) else {
            break;
        };
        watching = match &reply {
            Reply::InviteCode(result) => result.is_ok(),
            Reply::InviteState(state) => *state == Some(InviteState::Waiting),
            _ => watching,
        };
        send(reply);
        if refresh && watching {
            send(Reply::InviteState(control.invite_state()));
        }
    }
    control.cancel_invite();
    control.stop();
    send(Reply::Stopped);
}

fn first_reply(control: &mut dyn SyncControl) -> Reply {
    if control.configured() {
        Reply::Started(control.start())
    } else {
        Reply::NotConfigured
    }
}

fn answer(control: &mut dyn SyncControl, request: Request) -> Option<Reply> {
    Some(match request {
        // Same rule as the first start: never start an engine for a vault without a group.
        Request::Start => first_reply(control),
        Request::Invite => Reply::Invited(control.invite()),
        Request::InviteCode => Reply::InviteCode(control.invite_code()),
        Request::CancelInvite => {
            control.cancel_invite();
            Reply::InviteState(None)
        }
        Request::Join(text) => Reply::Joined(control.join(&text)),
        Request::Leave => Reply::Left(control.leave()),
        Request::SetMode(mode) => Reply::ModeSet(control.set_mode(mode)),
        Request::RefreshStatus => Reply::Status(control.status()),
        Request::LoadNames => Reply::Names(control.names()),
        Request::SaveNames(names) => {
            Reply::Names(control.save_names(&names).and_then(|()| control.names()))
        }
        Request::Stop => return None,
    })
}

/// Where the sync engine of the open vault stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncState {
    /// No sync group, or the group was left.
    Off,
    /// The worker has not answered yet.
    Starting,
    /// This process runs the engine.
    On,
    /// Another process runs the engine.
    HandledElsewhere,
    /// Starting the engine failed; the text says why.
    Error(String),
}

/// The colour of the dot in the sync pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillTone {
    /// Synced: green.
    Success,
    /// Syncing: amber.
    Warning,
    /// Offline: grey.
    Quiet,
    /// Error: red.
    Danger,
    /// Sync off: no dot.
    None,
}

/// The sync pill of the top bar: a state word, its dot and the tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncPill {
    /// «Synced», «Syncing…», «Offline», «No devices», «Sync off», «Sync error», «Sync: starting…»
    /// or «Sync: other app».
    pub label: &'static str,
    /// Colour of the dot.
    pub tone: PillTone,
    /// The state and its detail (peers online, or why there is no sync): the one tooltip.
    pub tooltip: String,
}

impl SyncPill {
    /// The label for screen readers: always says it is about sync.
    pub fn accessible_name(&self) -> String {
        if self.label.starts_with("Sync ") || self.label.starts_with("Sync:") {
            self.label.to_owned()
        } else {
            format!("Sync: {}", self.label)
        }
    }
}

/// The invite code on screen.
#[derive(Clone, PartialEq, Eq)]
pub struct InviteView {
    /// The code as the other device types it.
    pub code: String,
    /// When it stops working.
    pub expires_at: Instant,
    /// Where it stands.
    pub state: InviteState,
}

impl fmt::Debug for InviteView {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("InviteView")
            .field("code", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field("state", &self.state)
            .finish()
    }
}

/// An inline rename in progress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renaming {
    /// The device being renamed.
    pub id: String,
    /// The text typed so far.
    pub text: String,
    /// The field still has to take the keyboard focus.
    pub focus_pending: bool,
}

/// What the sync window shows and edits.
pub struct SyncPanel {
    /// Where the engine stands.
    pub state: SyncState,
    /// What a pending request is doing, while one is.
    pub busy: Option<&'static str>,
    /// The ticket made by the last «Create invite».
    pub ticket: Option<String>,
    /// The invite code made by the last «Create invite code», while it is on screen.
    pub invite: Option<InviteView>,
    /// Whether the «Show QR and full ticket» section is open; the ticket is asked for only when
    /// the user opens it, never again after sync was turned off or the vault changed.
    pub ticket_open: bool,
    /// The text of the join field (an invite code or a ticket).
    pub join_text: String,
    /// The last status read.
    pub status: Option<Status>,
    /// The network mode in force.
    pub mode: NetMode,
    /// Why the last request failed.
    pub error: Option<String>,
    /// Local device nicknames by device id (never sent to a peer).
    pub names: BTreeMap<String, String>,
    /// Said under the device list when the nicknames could not be read or saved.
    pub names_note: Option<&'static str>,
    /// The device being renamed and the text typed so far.
    pub renaming: Option<Renaming>,
    /// Whether the join form is open.
    pub join_open: bool,
    /// Whether «Turn sync off» is waiting for its confirmation.
    pub confirm_off: bool,
    names_requested: bool,
    pending_mode: Option<NetMode>,
    refreshing: bool,
    retry_start: bool,
    last_refresh: Option<Instant>,
}

impl Default for SyncPanel {
    fn default() -> SyncPanel {
        SyncPanel {
            state: SyncState::Starting,
            busy: None,
            ticket: None,
            invite: None,
            ticket_open: false,
            join_text: String::new(),
            status: None,
            mode: NetMode::Internet,
            error: None,
            names: BTreeMap::new(),
            names_note: None,
            renaming: None,
            join_open: false,
            confirm_off: false,
            names_requested: false,
            pending_mode: None,
            refreshing: false,
            retry_start: false,
            last_refresh: None,
        }
    }
}

impl fmt::Debug for SyncPanel {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = |text: &str| if text.is_empty() { "" } else { "<redacted>" };
        out.debug_struct("SyncPanel")
            .field("state", &self.state)
            .field("busy", &self.busy)
            .field("ticket", &self.ticket.as_deref().map(hidden))
            .field("invite", &self.invite)
            .field("join_text", &hidden(&self.join_text))
            .field("status", &self.status)
            .field("mode", &self.mode)
            .field("error", &self.error)
            .finish()
    }
}

const DEFAULT_NAME_HEX: usize = 6;
const NAMES_NOTE: &str = "Device names could not be read or saved; showing default names.";

fn busy_text(request: &Request) -> Option<&'static str> {
    match request {
        Request::Invite | Request::InviteCode => Some("Creating invite…"),
        Request::Join(text) if matches!(parse_invite_input(text), Ok(InviteInput::Code(_))) => {
            Some("Finding the other device…")
        }
        Request::Join(_) => Some("Joining…"),
        Request::Leave => Some("Turning sync off…"),
        Request::SetMode(_) => Some("Switching mode…"),
        Request::Start
        | Request::CancelInvite
        | Request::RefreshStatus
        | Request::LoadNames
        | Request::SaveNames(_)
        | Request::Stop => None,
    }
}

impl SyncPanel {
    /// Sends `request` to the worker and shows that it is in progress.
    pub fn request(&mut self, worker: &SyncWorker, request: Request) {
        self.error = None;
        self.busy = busy_text(&request);
        if let Request::SetMode(mode) = request {
            self.pending_mode = Some(mode);
        }
        worker.send(request);
    }

    /// Takes in one reply of the worker.
    pub fn apply(&mut self, reply: Reply) {
        match reply {
            Reply::NotConfigured | Reply::Stopped => self.state = SyncState::Off,
            Reply::Started(result) => {
                self.refreshing = false;
                self.state = started_state(result);
            }
            Reply::Invited(result) => self.finish(result, |panel, ticket| {
                panel.ticket = Some(ticket);
                panel.state = SyncState::On;
            }),
            Reply::InviteCode(result) => self.finish(result, Self::invite_created),
            Reply::InviteState(state) => self.invite_found(state),
            Reply::Joined(result) => self.finish(result, |panel, ()| {
                panel.join_text.clear();
                panel.state = SyncState::On;
            }),
            Reply::Left(result) => self.finish(result, Self::left),
            Reply::ModeSet(result) => self.set_mode_done(result),
            Reply::Status(found) => self.status_found(found),
            Reply::Names(result) => self.names_read(result),
        }
    }

    fn left(&mut self, (): ()) {
        self.state = SyncState::Off;
        self.ticket = None;
        self.invite = None;
        self.ticket_open = false;
        self.confirm_off = false;
        self.join_open = false;
        self.names.clear();
        self.status = None;
    }

    fn names_read(&mut self, result: Result<BTreeMap<String, String>, String>) {
        self.names_note = result.is_err().then_some(NAMES_NOTE);
        // An unreadable file or a failed save keeps what was shown: nicknames are never dropped.
        if let Ok(names) = result {
            self.names = names;
        }
    }

    /// Forgets the half-finished questions of the window (turn off, rename, join form).
    pub fn window_closed(&mut self) {
        self.confirm_off = false;
        self.renaming = None;
        self.join_open = false;
    }

    /// The name a device has until it gets a nickname: `Device <first 6 hex digits>`.
    pub fn default_name(id: &str) -> String {
        let short: String = id.chars().take(DEFAULT_NAME_HEX).collect();
        format!("Device {short}")
    }

    /// The nickname of device `id`, or its default name.
    pub fn display_name(&self, id: &str) -> String {
        let nickname = self.names.get(id);
        nickname.cloned().unwrap_or_else(|| Self::default_name(id))
    }

    /// The nicknames with `raw` as the new name of `id`: sanitised, and an empty name removes
    /// the nickname so the default shows again. Also what the window shows from now on.
    pub fn renamed(&mut self, id: &str, raw: &str) -> BTreeMap<String, String> {
        let name = sanitize_name(raw);
        if name.is_empty() {
            self.names.remove(id);
        } else {
            self.names.insert(id.to_owned(), name);
        }
        self.names.clone()
    }

    /// Asks once per vault for the nicknames.
    pub fn load_names_once(&mut self, worker: &SyncWorker) {
        if !std::mem::replace(&mut self.names_requested, true) {
            worker.send(Request::LoadNames);
        }
    }

    fn invite_created(&mut self, (code, expires_at): (String, Instant)) {
        log::record("invite created");
        let state = InviteState::Waiting;
        self.invite = Some(InviteView {
            code,
            expires_at,
            state,
        });
        self.state = SyncState::On;
    }

    /// Takes in what the control says about the invite; a finished one stays on screen.
    fn invite_found(&mut self, found: Option<InviteState>) {
        let Some(view) = &mut self.invite else {
            return;
        };
        let Some(state) = found else {
            if view.state == InviteState::Waiting {
                self.invite = None;
            }
            return;
        };
        if view.state == InviteState::Waiting {
            log_invite_end(&state);
        }
        view.state = state;
    }

    /// Cancels the waiting invite and takes it off the screen.
    pub fn cancel_invite(&mut self, worker: &SyncWorker) {
        if let Some(view) = self.invite.take() {
            if let Some(line) = cancel_log_line(&view) {
                log::record(line);
            }
            worker.send(Request::CancelInvite);
        }
    }

    fn status_found(&mut self, found: EngineStatus) {
        self.refreshing = false;
        match found {
            EngineStatus::Running(status) => self.status = Some(status),
            // The other process may have stopped: ask the lock again, it decides.
            EngineStatus::Unknown => self.retry_start = self.state == SyncState::HandledElsewhere,
            EngineStatus::Gone { configured } => {
                self.status = None;
                self.state = if configured {
                    SyncState::Error("the engine ended on its own".to_owned())
                } else {
                    SyncState::Off
                };
            }
        }
    }

    fn finish<T>(&mut self, result: Result<T, String>, on_success: impl FnOnce(&mut Self, T)) {
        self.busy = None;
        match result {
            Ok(value) => on_success(self, value),
            Err(error) => {
                self.error = Some(error);
                // A failed request may have ended the engine: find out at once.
                self.last_refresh = None;
            }
        }
    }

    fn set_mode_done(&mut self, result: Result<StartOutcome, String>) {
        let wanted = self.pending_mode.take();
        self.finish(result, |panel, outcome| {
            panel.mode = wanted.unwrap_or(panel.mode);
            if outcome == StartOutcome::HandledElsewhere {
                panel.state = SyncState::HandledElsewhere;
            }
        });
    }

    /// What the top bar's sync pill shows (spec 5.3).
    pub fn pill(&self) -> SyncPill {
        let pill = |label, tone, detail: &str| SyncPill {
            label,
            tone,
            tooltip: format!("{label}: {detail}"),
        };
        match (&self.state, &self.status) {
            (SyncState::Off, _) => pill("Sync off", PillTone::None, "open Sync to set it up"),
            (SyncState::Error(why), _) => pill("Sync error", PillTone::Danger, why),
            (SyncState::HandledElsewhere, None) => pill(
                "Sync: other app",
                PillTone::Quiet,
                "another process runs the engine",
            ),
            (SyncState::On | SyncState::HandledElsewhere, Some(status)) => {
                let online = status.peers.iter().filter(|peer| peer.connected).count();
                let peers = counted(status.peers.len(), "peer", "peers");
                let detail = format!("{online} of {peers} online");
                match (status.busy, online, status.peers.is_empty()) {
                    (true, _, _) => pill("Syncing…", PillTone::Warning, &detail),
                    (false, _, true) => {
                        pill("No devices", PillTone::Quiet, "no device is paired yet")
                    }
                    (false, 0, false) => pill("Offline", PillTone::Quiet, &detail),
                    (false, _, false) => pill("Synced", PillTone::Success, &detail),
                }
            }
            _ => pill("Sync: starting…", PillTone::Quiet, "the engine is starting"),
        }
    }

    /// Asks the worker for a fresh status when one is due: every 2 s while the sync window is
    /// open, every 10 s otherwise, never while a request or a refresh is pending. Returns when
    /// the next frame is needed, or `None` when nothing is scheduled.
    pub fn tick(
        &mut self,
        worker: &SyncWorker,
        now: Instant,
        window_open: bool,
    ) -> Option<Duration> {
        let watching = matches!(self.state, SyncState::On | SyncState::HandledElsewhere);
        if !watching || self.busy.is_some() || self.refreshing {
            return None;
        }
        if mem::take(&mut self.retry_start) {
            worker.send(Request::Start);
            self.refreshing = true;
            return None;
        }
        let interval = if window_open {
            WINDOW_REFRESH
        } else {
            IDLE_REFRESH
        };
        let since = self
            .last_refresh
            .map(|last| now.saturating_duration_since(last));
        let wait = since.map_or(Duration::ZERO, |since| interval.saturating_sub(since));
        if !wait.is_zero() {
            return Some(wait);
        }
        worker.send(Request::RefreshStatus);
        self.refreshing = true;
        self.last_refresh = Some(now);
        Some(interval)
    }
}

/// The log line for cancelling `view`: only an invite still waiting is cancelled by the user.
fn cancel_log_line(view: &InviteView) -> Option<&'static str> {
    (view.state == InviteState::Waiting).then_some("invite cancelled")
}

fn log_invite_end(state: &InviteState) {
    match state {
        InviteState::Waiting | InviteState::Cancelled => {}
        InviteState::Joined => log::record("invite joined"),
        InviteState::WrongCode => log::record("invite: wrong attempt"),
        InviteState::Expired => log::record("invite expired"),
        InviteState::Failed(reason) => log::record(&format!("invite failed: {reason}")),
    }
}

fn started_state(result: Result<StartOutcome, String>) -> SyncState {
    match result {
        Ok(StartOutcome::Started) => SyncState::On,
        Ok(StartOutcome::HandledElsewhere) => SyncState::HandledElsewhere,
        Err(error) => SyncState::Error(error),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use ns_sync::{InviteState, NetMode, PeerStatus, Status};

    use super::*;

    #[derive(Clone, Default)]
    struct Calls(Arc<Mutex<Vec<String>>>);

    impl Calls {
        fn push(&self, call: impl Into<String>) {
            self.0.lock().unwrap().push(call.into());
        }

        fn all(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }
    }

    struct FakeControl {
        configured: bool,
        start: Result<StartOutcome, String>,
        later_start: Option<Result<StartOutcome, String>>,
        /// What `configured` answers once `start` has been called (the other process left).
        configured_after_start: Option<bool>,
        invite: Result<String, String>,
        invite_delay: Duration,
        invite_state: Option<InviteState>,
        status: Option<Status>,
        mode: NetMode,
        calls: Calls,
    }

    fn fake(configured: bool) -> (FakeControl, Calls) {
        let calls = Calls::default();
        let control = FakeControl {
            configured,
            start: Ok(StartOutcome::Started),
            later_start: None,
            configured_after_start: None,
            invite: Ok("ns1/SECRET-TICKET".into()),
            invite_delay: Duration::ZERO,
            invite_state: Some(InviteState::Waiting),
            status: None,
            mode: NetMode::Internet,
            calls: calls.clone(),
        };
        (control, calls)
    }

    impl SyncControl for FakeControl {
        fn configured(&self) -> bool {
            self.configured
        }

        fn start(&mut self) -> Result<StartOutcome, String> {
            self.calls.push("start");
            let answer = self.start.clone();
            if let Some(configured) = self.configured_after_start {
                self.configured = configured;
            }
            if let Some(next) = self.later_start.take() {
                self.start = next;
            }
            answer
        }

        fn invite(&mut self) -> Result<String, String> {
            self.calls.push("invite");
            thread::sleep(self.invite_delay);
            self.invite.clone()
        }

        fn invite_code(&mut self) -> Result<(String, Instant), String> {
            self.calls.push("invite_code");
            Ok((
                "4821-tiger-lamp".into(),
                Instant::now() + Duration::from_secs(600),
            ))
        }

        fn invite_state(&mut self) -> Option<InviteState> {
            self.invite_state.clone()
        }

        fn cancel_invite(&mut self) {
            self.calls.push("cancel_invite");
        }

        fn join(&mut self, _ticket: &str) -> Result<(), String> {
            self.calls.push("join");
            Ok(())
        }

        fn leave(&mut self) -> Result<(), String> {
            self.calls.push("leave");
            Ok(())
        }

        fn status(&mut self) -> EngineStatus {
            self.calls.push("status");
            self.status
                .clone()
                .map_or(EngineStatus::Unknown, EngineStatus::Running)
        }

        fn set_mode(&mut self, mode: NetMode) -> Result<StartOutcome, String> {
            self.calls.push(format!("set_mode({mode:?})"));
            self.mode = mode;
            Ok(StartOutcome::Started)
        }

        fn stop(&mut self) {
            self.calls.push("stop");
        }

        fn mode(&self) -> NetMode {
            self.mode
        }
    }

    fn spawn(control: FakeControl) -> SyncWorker {
        SyncWorker::spawn(Box::new(control), || {})
    }

    /// Waits for `count` replies from the worker.
    fn replies(worker: &SyncWorker, count: usize) -> Vec<Reply> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut got = Vec::new();
        while got.len() < count {
            got.extend(worker.poll());
            assert!(Instant::now() < deadline, "got only {got:?}");
            thread::sleep(Duration::from_millis(20));
        }
        got
    }

    fn apply_next(panel: &mut SyncPanel, worker: &SyncWorker) {
        for reply in replies(worker, 1) {
            panel.apply(reply);
        }
    }

    fn status_with_peers(connected: &[bool]) -> Status {
        let peers = connected
            .iter()
            .enumerate()
            .map(|(index, &connected)| PeerStatus {
                id: format!("{index:064}"),
                connected,
            })
            .collect();
        Status {
            peers,
            ..Status::default()
        }
    }

    fn running(connected: &[bool]) -> Reply {
        Reply::Status(EngineStatus::Running(status_with_peers(connected)))
    }

    #[test]
    fn should_not_start_engine_when_sync_not_configured() {
        let (control, calls) = fake(false);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        assert_eq!(panel.state, SyncState::Starting);
        let first = replies(&worker, 1);
        assert!(matches!(first[0], Reply::NotConfigured), "{first:?}");
        panel.apply(Reply::NotConfigured);
        assert_eq!(panel.state, SyncState::Off);
        assert!(calls.all().is_empty(), "{:?}", calls.all());
    }

    #[test]
    fn should_start_engine_when_configured() {
        let (control, calls) = fake(true);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::On);
        assert_eq!(calls.all(), ["start"]);
    }

    #[test]
    fn should_show_handled_elsewhere_when_lock_taken() {
        let (mut control, _calls) = fake(true);
        control.start = Ok(StartOutcome::HandledElsewhere);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::HandledElsewhere);
        let pill = panel.pill();
        assert_eq!(
            (pill.label, pill.tone),
            ("Sync: other app", PillTone::Quiet)
        );
    }

    #[test]
    fn should_show_no_devices_when_sync_is_on_without_paired_peers() {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Started(Ok(StartOutcome::Started)));
        panel.apply(running(&[]));
        let pill = panel.pill();
        assert_eq!((pill.label, pill.tone), ("No devices", PillTone::Quiet));
    }

    #[test]
    fn should_name_the_pill_with_its_context_for_screen_readers() {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Started(Ok(StartOutcome::Started)));
        panel.apply(running(&[false]));
        assert_eq!(panel.pill().accessible_name(), "Sync: Offline");
        panel.apply(Reply::NotConfigured);
        assert_eq!(panel.pill().accessible_name(), "Sync off");
    }

    #[test]
    fn should_stay_responsive_during_slow_invite() {
        let (mut control, _calls) = fake(false);
        control.invite_delay = Duration::from_secs(2);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        let sent = Instant::now();
        panel.request(&worker, Request::Invite);
        assert!(sent.elapsed() < Duration::from_millis(500));
        assert_eq!(panel.busy, Some("Creating invite…"));
        thread::sleep(Duration::from_secs(1));
        assert!(worker.poll().is_empty(), "the invite finished too early");
        apply_next(&mut panel, &worker);
        assert_eq!(panel.busy, None);
        assert_eq!(panel.ticket.as_deref(), Some("ns1/SECRET-TICKET"));
        assert_eq!(panel.state, SyncState::On);
    }

    #[test]
    fn should_show_error_when_invite_fails() {
        let (mut control, _calls) = fake(false);
        control.invite = Err("network down".into());
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        panel.request(&worker, Request::Invite);
        apply_next(&mut panel, &worker);
        assert_eq!(panel.busy, None);
        assert_eq!(panel.error.as_deref(), Some("network down"));
        assert_eq!(panel.ticket, None);
        assert_eq!(panel.state, SyncState::Off);
    }

    #[test]
    fn should_stop_engine_when_leaving() {
        let (control, calls) = fake(true);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        panel.request(&worker, Request::Leave);
        assert_eq!(panel.busy, Some("Turning sync off…"));
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::Off);
        assert_eq!(panel.busy, None);
        assert_eq!(calls.all(), ["start", "leave"]);
    }

    #[test]
    fn should_save_mode_and_restart_when_switching() {
        let (control, calls) = fake(true);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        panel.request(&worker, Request::SetMode(NetMode::Lan));
        assert_eq!(panel.busy, Some("Switching mode…"));
        apply_next(&mut panel, &worker);
        assert_eq!(panel.mode, NetMode::Lan);
        assert_eq!(panel.busy, None);
        assert!(calls.all().contains(&"set_mode(Lan)".to_owned()));
    }

    #[test]
    fn should_show_synced_with_a_green_dot_when_a_peer_is_online() {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Started(Ok(StartOutcome::Started)));
        panel.apply(running(&[true, false, true]));
        let pill = panel.pill();
        assert_eq!((pill.label, pill.tone), ("Synced", PillTone::Success));
        assert_eq!(pill.tooltip, "Synced: 2 of 3 peers online");
    }

    #[test]
    fn should_show_offline_with_a_grey_dot_when_no_peer_is_online() {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Started(Ok(StartOutcome::Started)));
        panel.apply(running(&[false]));
        let pill = panel.pill();
        assert_eq!((pill.label, pill.tone), ("Offline", PillTone::Quiet));
        assert_eq!(pill.tooltip, "Offline: 0 of 1 peer online");
    }

    #[test]
    fn should_show_syncing_with_an_amber_dot_only_while_a_round_runs() {
        let mut panel = SyncPanel::default();
        let starting = panel.pill();
        // Starting is not work: neutral, never «Syncing…».
        assert_eq!(
            (starting.label, starting.tone),
            ("Sync: starting…", PillTone::Quiet)
        );
        panel.apply(Reply::Started(Ok(StartOutcome::Started)));
        let mut status = status_with_peers(&[true]);
        status.busy = true;
        panel.apply(Reply::Status(EngineStatus::Running(status)));
        assert_eq!(panel.pill().label, "Syncing…");
    }

    #[test]
    fn should_show_sync_off_without_a_dot_and_sync_error_with_a_red_one() {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::NotConfigured);
        let off = panel.pill();
        assert_eq!((off.label, off.tone), ("Sync off", PillTone::None));
        panel.apply(Reply::Started(Err("boom".into())));
        let error = panel.pill();
        assert_eq!((error.label, error.tone), ("Sync error", PillTone::Danger));
    }

    #[test]
    fn should_refresh_every_two_seconds_with_window_open_and_ten_otherwise() {
        let (mut control, calls) = fake(true);
        control.status = Some(status_with_peers(&[true]));
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        let t0 = Instant::now();
        let second = Duration::from_secs(1);
        assert_eq!(panel.tick(&worker, t0, true), Some(2 * second));
        assert_eq!(panel.tick(&worker, t0, true), None, "one refresh at a time");
        apply_next(&mut panel, &worker);
        assert_eq!(panel.tick(&worker, t0 + second, true), Some(second));
        assert_eq!(panel.tick(&worker, t0 + 2 * second, true), Some(2 * second));
        apply_next(&mut panel, &worker);
        assert_eq!(
            panel.tick(&worker, t0 + 3 * second, false),
            Some(9 * second)
        );
        let status_calls = calls.all().iter().filter(|call| *call == "status").count();
        assert_eq!(status_calls, 2);
    }

    #[test]
    fn should_not_refresh_while_off() {
        let (control, calls) = fake(false);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        assert_eq!(panel.tick(&worker, Instant::now(), true), None);
        assert!(!calls.all().contains(&"status".to_owned()));
    }

    #[test]
    fn should_stop_control_and_report_it_when_stopping_worker() {
        let (control, calls) = fake(true);
        let worker = spawn(control);
        assert!(worker.stop_and_join(Duration::from_secs(10)));
        assert_eq!(calls.all(), ["start", "cancel_invite", "stop"]);
    }

    #[test]
    fn should_show_the_code_and_report_the_invite_state_with_each_refresh() {
        let (mut control, _calls) = fake(false);
        control.invite_state = Some(InviteState::Joined);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        panel.request(&worker, Request::InviteCode);
        assert_eq!(panel.busy, Some("Creating invite…"));
        apply_next(&mut panel, &worker);
        let view = panel.invite.as_ref().unwrap();
        assert_eq!(view.code, "4821-tiger-lamp");
        assert_eq!(view.state, InviteState::Waiting);
        assert_eq!(panel.state, SyncState::On);
        worker.send(Request::RefreshStatus);
        let got = replies(&worker, 2);
        assert!(
            matches!(got[1], Reply::InviteState(Some(InviteState::Joined))),
            "{got:?}"
        );
        for reply in got {
            panel.apply(reply);
        }
        assert_eq!(panel.invite.as_ref().unwrap().state, InviteState::Joined);
        // A finished invite stays on screen when the control no longer has it.
        panel.apply(Reply::InviteState(None));
        assert_eq!(panel.invite.as_ref().unwrap().state, InviteState::Joined);
    }

    #[test]
    fn should_drop_a_waiting_invite_the_control_no_longer_has() {
        let mut panel = running_panel();
        let soon = Instant::now() + Duration::from_secs(5);
        panel.apply(Reply::InviteCode(Ok(("4821-tiger-lamp".into(), soon))));
        panel.apply(Reply::InviteState(None));
        assert!(panel.invite.is_none());
    }

    #[test]
    fn should_log_a_cancel_only_for_an_invite_still_waiting() {
        let view = |state| InviteView {
            code: String::new(),
            expires_at: Instant::now(),
            state,
        };
        assert!(cancel_log_line(&view(InviteState::Waiting)).is_some());
        for over in [
            InviteState::Joined,
            InviteState::WrongCode,
            InviteState::Expired,
            InviteState::Failed("x".into()),
        ] {
            assert!(cancel_log_line(&view(over)).is_none());
        }
    }

    #[test]
    fn should_cancel_the_invite_on_request_and_forget_it() {
        let (control, calls) = fake(false);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        panel.request(&worker, Request::InviteCode);
        apply_next(&mut panel, &worker);
        panel.cancel_invite(&worker);
        assert!(panel.invite.is_none());
        assert!(worker.stop_and_join(Duration::from_secs(10)));
        assert_eq!(calls.all()[..2], ["invite_code", "cancel_invite"]);
    }

    #[test]
    fn should_say_that_a_code_is_being_looked_for_when_joining_with_one() {
        let (control, _calls) = fake(false);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        panel.request(&worker, Request::Join("4821 tiger lamp".into()));
        assert_eq!(panel.busy, Some("Finding the other device…"));
        panel.request(&worker, Request::Join("ns1/whatever".into()));
        assert_eq!(panel.busy, Some("Joining…"));
    }

    #[test]
    fn should_clear_the_invite_and_close_the_ticket_section_when_sync_is_turned_off() {
        let mut panel = running_panel();
        let soon = Instant::now() + Duration::from_secs(5);
        panel.apply(Reply::InviteCode(Ok(("4821-tiger-lamp".into(), soon))));
        panel.ticket_open = true;
        panel.apply(Reply::Left(Ok(())));
        assert!(panel.invite.is_none());
        assert!(!panel.ticket_open);
        assert!(!SyncPanel::default().ticket_open);
    }

    #[test]
    fn should_redact_codes_in_debug() {
        let soon = Instant::now();
        let reply = Reply::InviteCode(Ok(("4821-tiger-lamp".into(), soon)));
        let mut panel = SyncPanel::default();
        panel.apply(reply);
        let shown = [
            format!(
                "{:?}",
                Reply::InviteCode(Ok(("4821-tiger-lamp".into(), soon)))
            ),
            format!("{panel:?}"),
            format!("{:?}", Request::Join("4821-tiger-lamp".into())),
        ];
        for text in shown {
            assert!(!text.contains("tiger"), "{text}");
            assert!(!text.contains("4821"), "{text}");
        }
    }

    #[test]
    fn should_give_up_waiting_when_the_control_is_stuck() {
        let (mut control, _calls) = fake(false);
        control.invite_delay = Duration::from_secs(2);
        let worker = spawn(control);
        worker.send(Request::Invite);
        assert!(!worker.stop_and_join(Duration::from_millis(100)));
    }

    #[test]
    fn should_never_print_a_ticket_in_debug_output() {
        let secret = "ns1/SECRET-TICKET";
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Invited(Ok(secret.into())));
        panel.join_text = secret.into();
        let shown = [
            format!("{:?}", Request::Join(secret.into())),
            format!("{:?}", Reply::Invited(Ok(secret.into()))),
            format!("{panel:?}"),
        ];
        for text in shown {
            assert!(!text.contains("SECRET"), "{text}");
            assert!(text.contains("<redacted>"), "{text}");
        }
    }

    fn running_panel() -> SyncPanel {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Started(Ok(StartOutcome::Started)));
        panel
    }

    #[test]
    fn should_turn_off_when_the_engine_is_gone_and_the_group_was_left() {
        let mut panel = running_panel();
        panel.apply(Reply::Status(EngineStatus::Gone { configured: false }));
        assert_eq!(panel.state, SyncState::Off);
    }

    #[test]
    fn should_show_a_short_error_when_the_engine_is_gone_but_the_group_remains() {
        let mut panel = running_panel();
        panel.apply(running(&[true]));
        panel.apply(Reply::Status(EngineStatus::Gone { configured: true }));
        assert_eq!(
            panel.state,
            SyncState::Error("the engine ended on its own".into())
        );
        assert_eq!(panel.pill().label, "Sync error");
        assert_eq!(panel.status, None);
    }

    #[test]
    fn should_show_handled_elsewhere_when_a_mode_restart_loses_the_lock() {
        let mut panel = running_panel();
        panel.apply(Reply::ModeSet(Ok(StartOutcome::HandledElsewhere)));
        assert_eq!(panel.state, SyncState::HandledElsewhere);
    }

    #[test]
    fn should_keep_state_on_when_a_mode_restart_succeeds() {
        let mut panel = running_panel();
        panel.apply(Reply::ModeSet(Ok(StartOutcome::Started)));
        assert_eq!(panel.state, SyncState::On);
    }

    #[test]
    fn should_keep_the_last_status_when_a_refresh_learns_nothing() {
        let mut panel = running_panel();
        panel.apply(running(&[true]));
        panel.apply(Reply::Status(EngineStatus::Unknown));
        assert_eq!(panel.pill().tooltip, "Synced: 1 of 1 peer online");
    }

    #[test]
    fn should_try_to_start_again_when_the_other_process_left_no_fresh_status() {
        let (mut control, calls) = fake(true);
        control.start = Ok(StartOutcome::HandledElsewhere);
        control.later_start = Some(Ok(StartOutcome::Started));
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::HandledElsewhere);
        let t0 = Instant::now();
        panel.tick(&worker, t0, true);
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::HandledElsewhere);
        panel.tick(&worker, t0, true);
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::On);
        assert_eq!(calls.all(), ["start", "status", "start"]);
    }

    #[test]
    fn should_not_start_an_engine_when_the_other_process_left_the_group() {
        let (mut control, calls) = fake(true);
        control.start = Ok(StartOutcome::HandledElsewhere);
        control.configured_after_start = Some(false);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::HandledElsewhere);
        let t0 = Instant::now();
        panel.tick(&worker, t0, true);
        apply_next(&mut panel, &worker);
        panel.tick(&worker, t0, true);
        apply_next(&mut panel, &worker);
        assert_eq!(panel.state, SyncState::Off);
        assert_eq!(calls.all(), ["start", "status"]);
    }

    #[test]
    fn should_not_start_again_while_the_other_process_reports_a_status() {
        let (mut control, calls) = fake(true);
        control.start = Ok(StartOutcome::HandledElsewhere);
        control.status = Some(status_with_peers(&[true]));
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        let t0 = Instant::now();
        panel.tick(&worker, t0, true);
        apply_next(&mut panel, &worker);
        assert_eq!(panel.tick(&worker, t0, true), Some(Duration::from_secs(2)));
        assert_eq!(calls.all(), ["start", "status"]);
    }

    #[test]
    fn should_refresh_at_once_after_a_failed_request() {
        let (control, _calls) = fake(true);
        let worker = spawn(control);
        let mut panel = SyncPanel::default();
        apply_next(&mut panel, &worker);
        let t0 = Instant::now();
        panel.tick(&worker, t0, true);
        apply_next(&mut panel, &worker);
        let soon = t0 + Duration::from_millis(100);
        assert!(panel.tick(&worker, soon, true) < Some(Duration::from_secs(2)));
        panel.apply(Reply::Left(Err("did not answer".into())));
        assert_eq!(
            panel.tick(&worker, soon, true),
            Some(Duration::from_secs(2))
        );
        assert!(panel.refreshing);
    }

    const PEER: &str = "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2";

    #[test]
    fn should_name_a_device_by_its_first_six_hex_digits_until_it_has_a_nickname() {
        let mut panel = SyncPanel::default();
        assert_eq!(panel.display_name(PEER), "Device a1b2c3");
        panel.names.insert(PEER.to_owned(), "Laptop".to_owned());
        assert_eq!(panel.display_name(PEER), "Laptop");
    }

    #[test]
    fn should_keep_default_names_and_say_so_when_the_names_cannot_be_read() {
        let mut panel = SyncPanel::default();
        panel.apply(Reply::Names(Err("corrupt".to_owned())));
        assert_eq!(panel.display_name(PEER), "Device a1b2c3");
        assert!(panel.names_note.is_some());
        panel.apply(Reply::Names(Ok(BTreeMap::new())));
        assert!(panel.names_note.is_none());
    }

    #[test]
    fn should_keep_the_nicknames_when_a_save_fails() {
        let mut panel = SyncPanel::default();
        panel.names.insert(PEER.to_owned(), "Laptop".to_owned());
        panel.apply(Reply::Names(Err("disk full".to_owned())));
        assert_eq!(panel.display_name(PEER), "Laptop");
        assert!(panel.names_note.is_some());
    }

    #[test]
    fn should_sanitise_a_rename_and_drop_an_empty_one() {
        let mut panel = SyncPanel::default();
        let saved = panel.renamed(PEER, "  Work\u{7} laptop ");
        assert_eq!(saved.get(PEER).map(String::as_str), Some("Work laptop"));
        assert_eq!(panel.display_name(PEER), "Work laptop");
        assert!(panel.renamed(PEER, "   ").is_empty());
        assert_eq!(panel.display_name(PEER), "Device a1b2c3");
    }
}
