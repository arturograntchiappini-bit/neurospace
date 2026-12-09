# Neurospace — short invite codes and the join flow (level 2, project 1)

Date: 2026-12-09. Status: **approved by the user** on 2026-12-09 («l'opzione 1 va bene»; full autonomy from here to the end of the agreed work). Builds on the level-1 spec `2026-11-15-second-brain-design.md` (sections 8.2, 8.6, 8.8, 9.1, 9.5); where this document says otherwise, it wins for this project.

## 1. Intent and why

The user's words (2026-12-09): «per la sincronizzazione peer i codici sono DAVVERO lunghi, metti una generazione qrcode o qualche modo per invitare meglio i peer»; on the short code: «ma è sicuro? trova una soluzione che fa entrambi» (short code **and** QR). They chose approach A (below).

The same day they reported: when they shared a vault with a friend, the friend «did not find the shared folder», and after the friend reopened the app it asked again to choose a folder, as on a first start, so the user never saw the friend online. The bug was **not reproduced** on the development PC: two `ns` 0.1.0 engines join, sync and find each other again after either restarts, also with mDNS off and no address hints (CLAUDE.md, V.7, 2026-12-09). The friend uninstalled and is unavailable. What the investigation did find:

- Joining requires creating an empty folder by hand, opening it, then pasting a ticket in the Sync window. Nothing named after the shared vault ever appears: «the shared folder» does not exist as a concept.
- When the reopening of the last vault fails, the app falls back to the welcome screen and the reason is lost on the next start; the GUI writes errors only to stderr, which nobody sees on Windows. There is no log to diagnose from.

So this project makes inviting short and safe, and makes the joining side robust and diagnosable, instead of chasing a cause nobody can observe.

## 2. Goals, non-goals, anti-goals

Goals:
1. An invite can be **dictated**: a code like `4821-tiger-lamp`, typed in seconds, working across the internet and on a LAN.
2. The code is **safe**: whoever does not know it gets nothing, an attacker gets one online guess per invite, and a network observer learns nothing that helps.
3. The full ticket stays available, also as a **QR code** and a copy button.
4. Joining from scratch is one flow on the welcome screen: enter the code, the app creates a folder named after the inviter's vault, opens it and joins.
5. A failed reopening is visible and retryable; recent vaults are one click away; the GUI keeps a log file.
6. CLI parity: `ns` can create and redeem codes (agents use the CLI, constraint 5).

Non-goals: a phone app or a QR scanner (no desktop camera assumed; the QR is for copying and for a later mobile client); a `neurospace://` URL handler (needs installer work, project 3); visual polish of the new screens beyond the current theme (project 4 restyles them); changing the sync protocol or the trust model of section 8.2.

Anti-goals (a failure even if it works): a code that can be brute-forced offline; anything that stores or can read notes or the group secret on a third-party server; a join flow that can overwrite or delete a local note (section 8.6 still holds); logging a ticket, a code or a secret.

## 3. Constraints

All of CLAUDE.md V.3 apply (Rust only, `.md` files are the truth, validated paths, no silent data loss, no `unwrap`/`expect` outside tests, functions within 30 lines and 4 parameters, `fmt` and `clippy -D warnings` clean, Windows and Linux). Everything received during an invite exchange is untrusted input (section 8.2 last bullet).

## 4. Approaches considered

- **A — short code with a rendezvous and a PAKE, plus QR of the full ticket (chosen by the user).** The code has a public part that finds the inviter and a secret part that is only ever used inside a password-authenticated key exchange. Works on the internet and on a LAN. Costs two or three new, well-known crypto crates and a spike to confirm the rendezvous on iroh.
- **B — shorter ticket (base32), QR and copy link.** About 100 characters instead of about 190; simple; still cannot be dictated. Its QR and copy parts are kept inside A.
- **C — short code only on a LAN, long ticket over the internet.** Simpler than A, but the user's real case (a friend on another network) stays as it is.

## 5. Design

### 5.1 The code

`NNNN-word-word`: a **nameplate** of 4 decimal digits, then a **password** of 2 words from the BIP39 English list (2048 words, 22 bits). Input is case-insensitive; spaces, dots or several dashes between parts are accepted and normalised; a word may be typed by its first 4 letters (BIP39 words are unique by their first 4 letters). *(Builder's call: English list, because the UI is in English; the list is embedded as a text file with its licence.)*

- The nameplate is **public**: it only says where to find the inviter.
- The password is **secret**: it never leaves the device except as input to the PAKE.

### 5.2 Rendezvous

The inviter starts a **temporary iroh endpoint** whose secret key is derived from the nameplate alone:

`rendezvous key = blake3::derive_key("ns-invite-rendezvous-v1", nameplate digits)` → `SecretKey::from_bytes`

- `internet` mode: preset `N0`, so the endpoint publishes its relay URL under that id (appendix A.2); the joiner derives the same id and dials it by id.
- `lan` mode: preset `Minimal` plus mDNS address lookup, as the engine does.
- **Which mode** *(orchestrator's call after the builder check)*: the inviter uses its vault's `config.json` mode; the joiner uses the «LAN only» switch (GUI) or the target vault's `config.json` (CLI). In both modes the temporary endpoint also runs mDNS, exactly as the engine does (honouring `mdns: false` in `config.json`), so an internet-mode side and a LAN-mode side on the **same** network still find each other; `lan` mode still contacts nothing outside the network. Across networks with either side in `lan` mode the code is not found, and the joiner's error says so («no invite found for this code; if the other device is on another network, both must use Internet mode»).
- The temporary endpoint serves only the ALPN `neurospace/invite/1`, lives until the invite ends, and is separate from the sync engine: the exchange itself never touches the sync state. The **ticket inside the payload** is the one `invite` already builds (device id, secret, address hints), so the inviter's sync engine must be running for the joiner to connect afterwards: the GUI starts it when an invite is created (as today); `ns sync invite --code` refuses with «start `ns sync run` (or open the vault in the app) first» when no engine is running for the vault *(orchestrator's call)*.
- The joiner dials the rendezvous id for up to 30 s, retrying, then reports «no invite found for this code». The inviter shows the code only once its endpoint is bound (and, in `internet` mode, has a relay or 5 s have passed).
- Because the key comes from a public 4-digit number, anyone can compute it, impersonate it, or find live invites by scanning 10 000 ids. That is accepted: it only gives a chance to **try one password** (5.3), or to disturb an invite (denial of service), never to read anything. Two inviters who pick the same nameplate at the same time make the PAKE fail for one of them; the joiner is told to ask for a new code.

### 5.3 Exchange

On the first bidirectional stream, after the joiner dials:

1. Both run **SPAKE2** (symmetric variant, crate `spake2`, version pinned with `=` in `Cargo.toml`; **the user accepted on 2026-12-09 that this crate has never been independently audited**, and the README says so in its security section) with the password and the identity string `"ns-invite-v1/" + nameplate`. Each sends one message; each derives a key K.
2. **Key confirmation**: the joiner sends `blake3::keyed_hash(K, "ns-invite-confirm-joiner")`; the inviter checks it in constant time, then sends its own with `"…-inviter"`, which the joiner checks.
3. The inviter sends the **payload** encrypted with ChaCha20-Poly1305 under a key derived from K (`blake3::derive_key("ns-invite-payload-v1", K)`), random nonce. The QUIC connection is not trusted for confidentiality here, because the rendezvous id can be impersonated (5.2).
4. The payload is: the `ns1` ticket of section 8.8 (device id, secret, address hints) and the inviter's **vault name**, which is the folder name of the inviter's vault root (there is no other vault-name concept). The joiner validates both (ticket parser; name rules in 5.5).

**One attempt per invite.** The attempt is spent as soon as a SPAKE2 message has been received (a bare connection that sends nothing, or disconnects before that, does not spend it and is closed after 10 s). A failed confirmation or a malformed message after that ends the invite on the inviter's side. The inviter's window says «Someone tried a wrong code; the invite was cancelled. Create a new one.»

**Lifetime.** An invite expires 10 minutes after creation, or after one successful exchange, or when cancelled. Message sizes are bounded (each frame at most 4 KiB) and the whole exchange times out after 30 s.

### 5.4 Inviting (GUI and CLI)

- **Sync window → Invite a device**: shows the code large and copyable, a countdown, the state (waiting, joined, cancelled after a wrong attempt, expired) and **Show QR and full ticket**, which reveals the QR of the `ns1` ticket plus its text and copy button, with the warning of section 8.2 that a ticket is a password. *(Builder's call: QR generated with the `qrcode` crate without default features and drawn as an egui texture.)*
- Creating an invite in a vault without a group creates the group, as today.
- **CLI**: `ns sync invite --code` prints the code and waits in the foreground until the invite ends, then exits with 0 on success and non-zero otherwise. `ns sync invite` without `--code` keeps its current behaviour.

### 5.5 Joining (GUI and CLI)

- **Welcome screen → Join a shared vault**: one field «Invite code or ticket», a parent folder (default `<home>/Neurospace`, from `USERPROFILE` on Windows and `HOME` on Linux, no new dependency; with a picker), a «LAN only» switch (off by default), and **Join**.
  1. The app redeems the code (or parses the ticket).
  2. It creates `<parent>/<vault name>`; if that exists, `<vault name> (2)`, `(3)`… The name is sanitised: control characters and `<>:"/\|?*` removed, trimmed, at most 64 characters, a Windows reserved name or an empty result becomes `Shared vault`. A ticket gives no name: `Shared vault`.
  3. It opens the folder as a vault, joins with the ticket (section 8.6) and shows the Sync window state. The chosen network mode is written to that vault's `config.json` before the engine starts.
  - Every failure says what failed and leaves nothing half done: a folder created for a join that then failed is removed only if it is still empty.
- **Sync window → Join** in an open vault accepts a code or a ticket, as today.
- **CLI**: `ns sync join <CODE-OR-TICKET>` accepts both.

### 5.6 Reopening, recent vaults, log

- An `app.json` that exists but cannot be read or parsed is no longer silently replaced by defaults: the reason goes to the log and to a notice on the welcome screen (a plausible contributor to the friend's «asked for a folder again»).
- `app.json` gains `recent_vaults` (most recent first, at most 8, no duplicates; an older file without it still loads).
- The welcome screen lists them; one that no longer exists is shown dimmed with «not found» and can be removed from the list.
- When reopening the last vault fails at start, the welcome screen shows the reason and a **Retry** button.
- The GUI writes `neurospace.log` in the state base: every message it now sends to stderr, plus vault opened or failed, sync started or failed, invite created, redeemed, cancelled or expired. When the file passes 1 MiB it is renamed to `neurospace.log.1` (one old file kept). Never a ticket, code, secret or note text. The CLI keeps logging to stderr only.

## 6. Verification

- Unit: code generation and parsing (normalisation, prefixes, bad input); rendezvous id deterministic and different for different nameplates; PAKE with a wrong password fails confirmation; tampered payload fails decryption; payload and vault-name validation; folder naming with collisions and reserved names; settings with and without `recent_vaults`; log rotation and redaction.
- In-process: inviter and joiner on two endpoints in one test process, `lan` mode with direct addresses: success, wrong password (inviter cancels, a second attempt finds nothing), expiry.
- GUI (`egui_kittest`, fake controls as today): welcome join flow, recent vaults, retry after a failed reopen, invite states in the Sync window.
- Manual, by the orchestrator: two processes on this PC in `internet` mode with mDNS off, code to joined in under 10 s; same in `lan` mode; Windows↔Linux container as in M4; the log contains no secret or code.

## 7. Open risk and the spike that settles it

Not verified yet: that a second endpoint in the same process with a derived key publishes under `N0` and is found by id from another process within seconds; that `spake2`, `chacha20poly1305` and `qrcode` build on Rust 1.98 for both targets. The plan starts with a throwaway spike on exactly these. It passes when a second endpoint in one process, with a derived key under `N0` and mDNS off, is found by id from another process in under 10 s, three times out of three. If it fails, only the rendezvous and PAKE work stops and comes back to the user with approach C as the fallback; everything that does not depend on it (QR and copy of the full ticket, the welcome join flow with a pasted ticket, recent vaults, Retry, the log, code generation and parsing) is built anyway *(orchestrator's call)*.

## 8. Left to the builder

Module and type names; the exact layout of the invite messages within the bounds above; wording of messages other than those quoted; whether the countdown shows seconds; how the QR is scaled.
