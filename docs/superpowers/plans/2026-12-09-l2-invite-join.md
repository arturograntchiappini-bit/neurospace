# Short invite codes and the join flow — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Invite a device with a dictatable code (`4821-tiger-lamp`, SPAKE2-protected) or a QR/ticket, join from the welcome screen into a folder named after the inviter's vault, and make reopening and failures visible (recent vaults, Retry, log file).

**Architecture:** A new invite layer in `ns-sync` (code, exchange protocol over generic streams, temporary iroh endpoint with a nameplate-derived key) independent of the sync engine; `ns-cli` and `ns-app` call it. The app gains a log module, settings with recent vaults, a welcome join flow and invite states in the Sync window.

**Tech Stack:** Rust 1.98, iroh 1.4, `spake2` (pinned), `chacha20poly1305`, `qrcode`, `blake3`, eframe/egui 0.37, `egui_kittest`.

**Spec:** `docs/superpowers/specs/2026-12-09-invite-join-design.md` (read it whole). Level-1 spec sections 8.2, 8.6, 8.8, 9.1, 9.5.

## Global Constraints

- CLAUDE.md V.3: Rust only; `.md` files are the truth; every path from a peer/CLI/MCP validated and confined; no silent data loss; `cargo fmt`, `cargo clippy --all-targets -- -D warnings` clean; doc comments on public items; no `unsafe`; no `unwrap()`/`expect()`/`panic!` outside tests; functions ≤ 30 lines and ≤ 4 parameters; Conventional Commits; Windows and Linux.
- Never log, print in `Debug`, or put in an error message: a ticket, a code's password words, the group secret, the PAKE key, note text.
- Code format `NNNN-word-word`: nameplate 4 decimal digits (`0000`–`9999`), 2 words of the BIP39 English list (2048 words). Input case-insensitive; separators any run of `-`, ` `, `.`; a word may be typed as its first 4 letters (or the whole word if shorter).
- Rendezvous key: `blake3::derive_key("ns-invite-rendezvous-v1", nameplate_4_digits_ascii)` → `iroh::SecretKey::from_bytes`.
- ALPN `neurospace/invite/1`. SPAKE2 symmetric, identity `"ns-invite-v1/" + nameplate`. Confirmations `blake3::keyed_hash(K, b"ns-invite-confirm-joiner")` then `…-inviter`, compared in constant time. Payload key `blake3::derive_key("ns-invite-payload-v1", K)`, ChaCha20-Poly1305, random 12-byte nonce.
- Frames: 4-byte big-endian length + body, each ≤ 4096 bytes; whole exchange ≤ 30 s; an idle connection that sends no SPAKE2 message is closed after 10 s and does not spend the attempt.
- Invite lifetime 10 min, single use; a received SPAKE2 message spends the attempt; failure after that cancels the invite.
- Joiner dials for up to 30 s, then «no invite found for this code; if the other device is on another network, both must use Internet mode».
- Inviter's message on a wrong attempt: «Someone tried a wrong code; the invite was cancelled. Create a new one.»
- Vault-name sanitising: remove control chars and `<>:"/\|?*`, trim spaces **and dots** at both ends (orchestrator's call: no `..`, no hidden or trailing-dot names), ≤ 64 chars; Windows reserved name or empty → `Shared vault`; ticket-only join → `Shared vault`; collisions → `name (2)`, `name (3)`…
- Default join parent `<home>/Neurospace` (`USERPROFILE` on Windows, `HOME` elsewhere). No new crate for it.
- `recent_vaults`: most recent first, ≤ 8, no duplicates; old `app.json` without it loads.
- Log `neurospace.log` in the state base; rotate at 1 MiB to `neurospace.log.1` (one old file).
- `spake2` pinned with `=`; README security section says it was never independently audited (user accepted, 2026-12-09).

## Review Focus

1. A code typed with odd spacing/case (`4821 Tiger  LAMP`, `4821.tige.lamp`) → accepted; a wrong word count or unknown word → clear parse error, no network. Test in Task 1.
2. The joiner enters the code twice (first try typo) → the first wrong attempt cancels the invite; the second gets «no invite found», never a hang. Test in Task 3.
3. A malicious inviter sends an oversized frame, a vault name `..\..\Windows` or `CON` → frame rejected / name becomes `Shared vault`, nothing written outside the parent. Tests in Tasks 2 and 7.
4. The app closes while an invite is waiting → the temporary endpoint stops, no thread left blocking exit. Test in Task 6.
5. The join folder's parent does not exist or is not writable → error shown, no half-created vault, the welcome screen stays usable. Test in Task 7.

---

### Task 0: Spike (throwaway, orchestrator-dispatched, outside the repo)

In the scratchpad, not committed. Verify and report with commands and output:
- A process with an endpoint whose key is `SecretKey::from_bytes(blake3::derive_key("ns-invite-rendezvous-v1", b"4821"))` under `presets::N0` with no mDNS is found by id (`endpoint.connect(EndpointAddr::new(id), ALPN)`) from a second process in < 10 s, 3/3 runs, on this PC.
- Same in `lan` (`presets::Minimal` + `MdnsAddressLookup`) between two processes.
- `spake2` (latest 0.4.x, `Ed25519Group`, `start_symmetric`/`finish`), `chacha20poly1305` 0.10, `qrcode` (latest, `default-features = false`) compile with Rust 1.98 on Windows and in `rust:1-bullseye`; record exact versions and API names.
Gate: if the N0 rendezvous fails, Tasks 2–3's network part and the code paths of Tasks 4, 6, 7 stop and the orchestrator returns to the user (spec §7); the rest proceeds with tickets only.

### Task 1: Invite code (`ns-sync`)

**Files:**
- Create: `crates/ns-sync/src/invite_code.rs`, `crates/ns-sync/assets/bip39-english.txt` (the 2048-word list, one per line), `crates/ns-sync/assets/BIP39-LICENSE.txt`
- Modify: `crates/ns-sync/src/lib.rs` (module + re-exports)

**Interfaces:**
- Produces:
  - `pub struct InviteCode` (fields private; `Debug` prints only the nameplate and `<redacted>`).
  - `impl InviteCode { pub fn generate() -> InviteCode; pub fn nameplate(&self) -> &str /* "0042" */; pub fn password(&self) -> String /* "tiger-lamp", full words, lowercase */; pub fn rendezvous_key(&self) -> [u8; 32] }`
  - `impl Display for InviteCode` → `"4821-tiger-lamp"`; `impl FromStr for InviteCode { type Err = SyncError /* InvalidCode(String) */ }`.
  - `pub enum InviteInput { Code(InviteCode), Ticket(Ticket) }` with `pub fn parse_invite_input(text: &str) -> Result<InviteInput>`: text starting with `ns1/` (after trim) is a ticket, anything else a code.
  - New `SyncError::InvalidCode(String)` («invalid invite code: …»).

- [ ] **Step 1: Write the failing tests** in `invite_code.rs`:
  - `should_print_and_parse_round_trip` — for 50 `generate()` codes, `code.to_string().parse::<InviteCode>()` equals the code; the text matches `^\d{4}-[a-z]+-[a-z]+$`.
  - `should_normalise_case_separators_and_prefixes` — `"4821 Tiger  LAMP"`, `"4821.tige.lamp"`, `"4821--TIGER-lamp "` all parse to the same code as `"4821-tiger-lamp"`.
  - `should_reject_bad_codes` — `""`, `"482-tiger-lamp"`, `"48210-tiger-lamp"`, `"abcd-tiger-lamp"`, `"4821-tiger"`, `"4821-tiger-lamp-extra"`, `"4821-zzzz-lamp"` → `Err(SyncError::InvalidCode(_))`; the error text never contains the words.
  - `should_derive_rendezvous_from_nameplate_only` — same nameplate, different words → same key; different nameplate → different key; equals `blake3::derive_key("ns-invite-rendezvous-v1", b"4821")` for nameplate `4821`.
  - `should_load_the_full_wordlist` — 2048 unique words, first `abandon`, last `zoo`, all unique by their first 4 letters.
  - `should_tell_codes_from_tickets` — `parse_invite_input` on a valid `ns1/…` ticket gives `Ticket`, on `"4821-tiger-lamp"` gives `Code`, on `"ns1/garbage"` gives `InvalidTicket`.
  - `should_redact_words_in_debug`.
- [ ] **Step 2:** `cargo test -p ns-sync invite_code` → FAIL (module missing).
- [ ] **Step 3: Implement.** Wordlist via `include_str!`, parsed once into a `std::sync::OnceLock<Vec<&'static str>>`; words stored as `u16` indices; `generate` uses `getrandom` (already a dependency) for the nameplate (`u32 % 10_000`, bias accepted and commented) and two indices (`u16 & 0x07FF`).
- [ ] **Step 4:** `cargo test -p ns-sync invite_code` → PASS; `cargo clippy -p ns-sync --all-targets -- -D warnings` clean.
- [ ] **Step 5: Commit** `feat(sync): add short invite codes`.

### Task 2: Invite exchange protocol over generic streams (`ns-sync`)

**Files:**
- Create: `crates/ns-sync/src/invite_exchange.rs`
- Modify: `crates/ns-sync/Cargo.toml` (add `spake2 = "=<version from Task 0>"`, `chacha20poly1305 = "<from Task 0>"`), `crates/ns-sync/src/lib.rs`, `crates/ns-sync/src/error.rs`

**Interfaces:**
- Consumes: `InviteCode` (Task 1), `Ticket`.
- Produces:
  - `pub struct InvitePayload { pub ticket: Ticket, pub vault_name: String }` (`Debug` redacts the ticket).
  - `pub async fn host_exchange<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S, code: &InviteCode, payload: &InvitePayload) -> Result<()>`
  - `pub async fn redeem_exchange<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S, code: &InviteCode) -> Result<InvitePayload>`
  - `pub const INVITE_FRAME_MAX: usize = 4096;`
  - New errors: `SyncError::InviteWrongCode` («the invite code is wrong»), `SyncError::InviteNotFound` (text in Global Constraints), `SyncError::InviteExpired` («the invite expired»), `SyncError::Invite(String)` («invite failed: …»).

Message order: joiner→`spake2 msg`; inviter→`spake2 msg`; joiner→`confirm_joiner`; inviter verifies, →`confirm_inviter`; joiner verifies; inviter→`nonce ‖ ciphertext(payload JSON {"ticket": "ns1/…", "vault_name": "…"})`. Each message one frame.

- [ ] **Step 1: Write the failing tests** using `tokio::io::duplex(8192)`:
  - `should_deliver_the_payload_with_the_right_code` — redeem gets the same ticket and vault name.
  - `should_fail_both_sides_with_a_wrong_password` — same nameplate, different words: host → `Err(InviteWrongCode)`, redeem → `Err(InviteWrongCode)` (or a closed-stream error mapped to it); no payload bytes written.
  - `should_reject_an_oversized_frame` — a raw writer sends length 4097 → `Err(Protocol(_))` without allocating it.
  - `should_reject_a_tampered_payload` — flip one ciphertext byte through a man-in-the-middle pump → redeem `Err(Invite(_))`.
  - `should_reject_a_payload_with_an_invalid_ticket` — host test helper that encrypts `{"ticket":"ns1/bad"}` → redeem `Err(InvalidTicket(_))`.
- [ ] **Step 2:** `cargo test -p ns-sync invite_exchange` → FAIL.
- [ ] **Step 3: Implement** with values from Global Constraints. Use `subtle`-free constant-time compare via `blake3::Hash` equality (`blake3::Hash: PartialEq` is constant-time). Frame I/O as two private helpers.
- [ ] **Step 4:** tests PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(sync): add the SPAKE2 invite exchange`.

### Task 3: Invite networking (`ns-sync`)

**Files:**
- Create: `crates/ns-sync/src/invite_net.rs`
- Modify: `crates/ns-sync/src/net.rs` (make the endpoint-builder helpers `bind_with`/`add_local_discovery` `pub(crate)` and reusable with a given key and an ALPN-free config), `crates/ns-sync/src/lib.rs`

**Interfaces:**
- Consumes: Tasks 1–2; `NetConfig`/`NetMode`.
- Produces:
  - `pub const INVITE_ALPN: &[u8] = b"neurospace/invite/1"; pub const INVITE_LIFETIME: Duration = 10 min; pub const REDEEM_TIMEOUT: Duration = 30 s;`
  - `pub enum InviteState { Waiting, Joined, WrongCode, Expired, Cancelled, Failed(String) }` (`Clone, Debug, PartialEq, Eq`).
  - `pub struct InviteHost` with `pub fn start(payload: InvitePayload, config: &NetConfig) -> Result<(InviteHost, InviteCode)>` (generates the code, binds the endpoint with the rendezvous key, waits until bound and — `internet` — relay known or 5 s), `pub fn state(&self) -> InviteState`, `pub fn expires_at(&self) -> Instant`, `pub fn addrs(&self) -> Vec<SocketAddr>` (for tests), `pub fn cancel(&mut self)` (also on `Drop`; never blocks more than 2 s; safe on a tokio thread like `IrohNetwork`).
  - `pub struct RedeemOptions { pub config: NetConfig, pub hints: Vec<SocketAddr>, pub timeout: Duration }` (`hints` for tests; GUI and CLI pass none).
  - `pub fn redeem(code: &InviteCode, options: &RedeemOptions) -> Result<InvitePayload>` (blocking, own runtime; refuses on a tokio thread).

- [ ] **Step 1: Write the failing tests** (`lan` mode, `mdns: false`, hints = host's `addrs()`):
  - `should_redeem_a_code_in_process` — payload arrives, host state becomes `Joined`.
  - `should_cancel_after_one_wrong_attempt` — wrong words → redeem `InviteWrongCode`, host `WrongCode`; then the right code → `InviteNotFound` within the (test-shortened) timeout.
  - `should_not_spend_the_attempt_on_an_idle_connection` — a raw connection that sends nothing and closes; then the right code still works.
  - `should_expire` — host built with a test lifetime of 1 s (crate-private constructor `start_with_lifetime`) → state `Expired`, redeem `InviteNotFound`.
  - `should_report_not_found_for_an_unknown_nameplate` — timeout 2 s → `InviteNotFound`.
  - `should_stop_quickly_when_dropped` — drop a waiting host, elapsed < 3 s.
- [ ] **Step 2:** `cargo test -p ns-sync invite_net` → FAIL.
- [ ] **Step 3: Implement.** Mirror `IrohNetwork` (own multi-thread runtime, `Router` with one acceptor for `INVITE_ALPN`); the acceptor serves exactly one exchange at a time behind an `AtomicBool`-guarded "attempt spent" flag; state in `Arc<Mutex<InviteState>>`. Redeem dials with retry every 1 s until `options.timeout`.
- [ ] **Step 4:** tests PASS; full `cargo test -p ns-sync` PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(sync): host and redeem invite codes over iroh`.

### Task 4: CLI (`ns-cli`)

**Files:**
- Modify: `crates/ns-cli/src/cli.rs` (`Invite { #[arg(long)] code: bool }`; `Join` doc says code or ticket), `crates/ns-cli/src/sync_cmd.rs`, `crates/ns-cli/tests/sync.rs`, README CLI table (done in Task 8).

**Interfaces:**
- Consumes: `parse_invite_input`, `InviteHost`, `redeem`, `RedeemOptions`, `control::invite`, `control::status`.

Behaviour: `ns sync invite --code` → if `control::status(state, now)` is `None`, error «start `ns sync run` (or open the vault in the app) first»; else builds the payload (ticket from `control::invite`, vault name = vault root folder name), prints the code (`--json`: `{"code": …, "expires_in_secs": 600}`) to stdout, waits polling `state()` every 200 ms, exits 0 on `Joined`, 1 with the matching message otherwise. `ns sync join <TEXT>` → `parse_invite_input`; a code is redeemed with the vault's `config.json` and `REDEEM_TIMEOUT`, then joined like a ticket.

- [ ] **Step 1: Write the failing tests** in `tests/sync.rs`:
  - `invite_code_should_refuse_without_a_running_engine` — exit 1, stderr contains `start \`ns sync run\``.
  - `join_should_accept_a_code_shaped_argument_and_fail_cleanly` — `ns sync join 0000-abandon-ability` on a `lan` vault with `mdns:false`, test timeout via env `NS_REDEEM_TIMEOUT_MS=1500` (read only in the CLI, documented as a test hook) → exit 1, stderr contains «no invite found», no group created.
  - `join_should_reject_a_malformed_code_without_network` — `ns sync join 12-x` → exit 1 «invalid invite code».
  - `invite_code_and_join_should_pair_two_vaults` (two processes, `lan`, engines running via `ns sync run`, joiner given the host's address through `NS_INVITE_HINTS=ip:port,…` test hook) → joiner exits 0 and its `peers.json` lists the inviter.
- [ ] **Step 2:** `cargo test -p ns-cli --test sync` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(cli): invite and join with short codes`.

### Task 5: App log, settings, recent vaults and Retry (`ns-app`)

**Files:**
- Create: `crates/ns-app/src/log.rs`
- Modify: `crates/ns-app/src/lib.rs`, `src/main.rs` (init log at `state_base/neurospace.log`), `src/state/settings.rs`, `src/app.rs` (record to log wherever it now `eprintln!`s; push recent on `finish_opening`; keep the failed path for Retry), `src/state/welcome.rs` (`failed: Option<PathBuf>`), `src/ui/welcome.rs` (recent list, Retry, settings notice), tests `crates/ns-app/tests/ui_shell.rs`.

**Interfaces:**
- Produces:
  - `pub fn init(path: PathBuf)` and `pub fn record(line: &str)` in `log.rs` (global `OnceLock<Mutex<…>>`; `record` also `eprintln!`s; prefixes a UTC timestamp `YYYY-MM-DDTHH:MM:SSZ` using `ns_core` time helper if present, else seconds since epoch; rotation at `LOG_MAX_BYTES = 1_048_576`). Without `init` it only writes stderr (tests).
  - `Settings.recent_vaults: Vec<PathBuf>`; `impl Settings { pub fn remember_vault(&mut self, path: PathBuf) }` (front, dedupe, cap `MAX_RECENT = 8`); `pub fn load(path: &Path) -> (Settings, Option<String>)` — the `String` says why an existing file was not usable (missing file → `None`).
  - `WelcomeForm.failed: Option<PathBuf>` and `WelcomeForm.notice: Option<String>`.

- [ ] **Step 1: Write the failing tests:** settings — `should_remember_recent_vaults_most_recent_first_without_duplicates_capped_at_8`, `should_load_an_old_file_without_recent_vaults`, `should_report_why_an_existing_file_is_unusable` (invalid JSON → `Some(reason)`, missing → `None`); log — `should_append_and_rotate_at_the_limit` (write past 1 MiB into a temp dir → `neurospace.log.1` exists, new file smaller than limit); UI (`ui_shell.rs`) — `welcome_should_list_recent_vaults_and_open_one_on_click`, `welcome_should_show_retry_after_a_failed_reopen` (start with `last_vault` pointing at a file, not a folder → error text and a «Retry» button; create the folder, click Retry → screen `vault`), `welcome_should_mark_a_missing_recent_vault_not_found`.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement.** Replace every `eprintln!` in `ns-app/src` with `log::record` (10 sites). Never pass ticket/code text to `record`.
- [ ] **Step 4:** `cargo test -p ns-app` PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(app): log file, recent vaults and retry on a failed reopen`.

### Task 6: Invite codes and QR in the Sync window (`ns-app`)

**Files:**
- Create: `crates/ns-app/src/ui/qr.rs`
- Modify: `crates/ns-app/Cargo.toml` (`qrcode` from Task 0, `default-features = false`), `src/state/sync_panel.rs`, `src/sync_control.rs`, `src/ui/sync_window.rs`, `src/ui/mod.rs`, tests `crates/ns-app/tests/ui_sync.rs`.

**Interfaces:**
- Consumes: `InviteHost`, `InvitePayload`, `InviteState`, `control::invite`, `parse_invite_input`, `redeem`.
- Produces:
  - `SyncControl` gains `fn invite_code(&mut self) -> Result<(String, Instant), String>` (starts the engine if needed, then an `InviteHost`; returns code text and expiry), `fn invite_state(&mut self) -> Option<InviteState>`, `fn cancel_invite(&mut self)`. `join(&mut self, text: &str)` now accepts a code or a ticket (redeem first, with the vault's config).
  - `Request::InviteCode`, `Request::CancelInvite`; `Reply::InviteCode(Result<(String, Instant), String>)` (`Debug` redacted), `Reply::InviteState(Option<InviteState>)` (sent with every status refresh).
  - `SyncPanel.invite: Option<InviteView { code: String, expires_at: Instant, state: InviteState }>`; `SyncPanel.ticket` stays (shown under «Show QR and full ticket»).
  - `pub fn qr_texture(ctx: &Context, text: &str) -> Option<TextureHandle>` in `ui/qr.rs` (one module-level cache keyed by text hash; quiet zone 4 modules; black on white regardless of theme).

UI: section «INVITE A DEVICE» → button «Create invite code» → large monospace code + «Copy code», «Expires in m:ss», state line (Waiting… / Joined ✓ / the wrong-attempt message / «The invite expired. Create a new one.»), «Cancel»; a collapsing «Show QR and full ticket» that requests `Request::Invite` on first open, then shows the QR, the ticket field, «Copy ticket» and the existing warning. «JOIN» field hint becomes «Paste an invite code or ticket».

- [ ] **Step 1: Write the failing tests** (fake control in `sync_panel.rs` tests and `ui_sync.rs`): `should_show_code_and_countdown_after_create_invite_code`, `should_show_the_wrong_attempt_message`, `should_show_joined`, `should_show_qr_and_ticket_when_expanded` (a texture named `ns-qr` exists / the ticket field is present), `should_cancel_the_invite_when_the_window_closes_or_the_vault_switches` (fake records `cancel_invite`), `should_redact_codes_in_debug`, `qr_texture_should_encode_a_191_char_ticket` (unit, decodes width ≥ 41).
- [ ] **Step 2:** FAIL.
- [ ] **Step 3: Implement.** `EngineControl` owns `Option<InviteHost>`; `stop()` and `leave()` drop it.
- [ ] **Step 4:** `cargo test -p ns-app` PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(app): invite codes and QR in the sync window`.

### Task 7: «Join a shared vault» on the welcome screen (`ns-app`)

**Files:**
- Create: `crates/ns-app/src/state/join_flow.rs`
- Modify: `src/state/mod.rs`, `src/state/welcome.rs`, `src/ui/welcome.rs`, `src/app.rs`, `src/sync_host.rs` (pending join), tests `crates/ns-app/tests/ui_shell.rs` (or a new `ui_join.rs`).

**Interfaces:**
- Consumes: `parse_invite_input`, `redeem`, `RedeemOptions`, `NetConfig`, `StateDir::for_vault_in`, `StateDir::save_config`.
- Produces:
  - `pub fn sanitize_vault_name(raw: &str) -> String` and `pub fn vault_folder_for(parent: &Path, name: &str) -> PathBuf` (first non-existing of `name`, `name (2)`, …) in `join_flow.rs`.
  - `pub fn default_join_parent(env: &dyn Fn(&str) -> Option<String>, windows: bool) -> Option<PathBuf>`.
  - `pub struct JoinForm { pub input: String, pub parent: String, pub lan_only: bool, pub error: Option<String>, job: Option<Job<Result<PreparedJoin, String>>> }` with `start(&mut self, state_base: PathBuf, wake)` and `poll(&mut self) -> Option<PreparedJoin>`.
  - `pub struct PreparedJoin { pub vault: PathBuf, pub ticket: String /* Debug redacted */ }` — the job: parse/redeem → create the folder (`create_dir_all(parent)`, then `create_dir` of the chosen name) → write the mode to the new vault's `config.json` → return. On failure after creating the folder, remove it only if empty.
  - `SyncHost::switch_to_and_join(&mut self, path: &Path, ticket: String, ctx: &Context)`: after the worker is ready it sends `Request::Join(ticket)` once and opens the Sync window.

UI: welcome screen gets a second card «Join a shared vault»: field «Invite code or ticket», «Folder for shared vaults» (prefilled with `default_join_parent`, picker button), checkbox «LAN only», button «Join», spinner «Finding the other device…» while the job runs, errors inline.

- [ ] **Step 1: Write the failing tests:** `should_sanitize_vault_names` (`"..\\..\\Windows"` → `"Windows"` after removing separators and trimming dots… exactly: separators removed gives `"....Windows"`, dot-trim gives `"Windows"`; `"CON"` → `"Shared vault"`; `"  "` → `"Shared vault"`; `"a<b>c"` → `"abc"`; a 100-char name → its first 64 chars; `"notes."` → `"notes"`), `should_pick_the_first_free_folder_name`, `should_default_to_home_neurospace`, `join_job_should_create_folder_and_config_from_a_ticket` (ticket input; vault folder `Shared vault`, `config.json` mode `lan` when `lan_only`), `join_job_should_leave_nothing_when_the_parent_is_unwritable` (parent is a file → error, no folder), UI `welcome_join_with_a_ticket_should_open_the_new_vault_and_send_join` (fake sync control records `join`).
- [ ] **Step 2:** FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** `cargo test -p ns-app` PASS; clippy clean.
- [ ] **Step 5: Commit** `feat(app): join a shared vault from the welcome screen`.

### Task 8: Documentation

**Files:** `README.md` (invite section with code + QR, security section with the `spake2` audit caveat and the nameplate trade-off of spec §5.2, CLI table, «Not verified» updates), `CHANGELOG.md` (`[Unreleased]` → Added/Changed), spec level-1 9.1/9.5 pointers to the new spec.

- [ ] **Step 1:** Write the docs. **Step 2:** `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` clean. **Step 3: Commit** `docs: invite codes, join flow and security notes`.

### Orchestrator checks (after Task 8)

- Windows: `fmt`, `clippy -D warnings`, full suite.
- Linux `rust:1-bullseye`: `fmt`, `clippy`, full suite.
- Two release processes on this PC, `internet` mode, `mdns:false`: `ns sync invite --code` → `ns sync join <code>` → joined in < 10 s, 3/3; same in `lan` mode with mDNS on.
- GUI release: welcome «Join a shared vault» with a code from a second vault's GUI; folder created with the inviter's name; reopening the app reopens the joined vault and the inviter sees it online.
- `neurospace.log` contains no code words, ticket or secret (grep for the words and the hex secret).
