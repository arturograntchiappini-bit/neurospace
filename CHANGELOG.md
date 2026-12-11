# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.0] - 2026-12-11

### Added

- New app icon: a pixel-art [N] in two colours.
- New look: Inter for the interface, iA Writer Quattro S for the note text, JetBrains Mono for code, Lucide icons and Noto Emoji, with a centred editor column. Emoji now show in notes, file names and the tree. Every font ships with its licence in both release archives, including egui's default Ubuntu Light and Hack.
- Top bar regrouped, with an Edit/Preview/Graph view switcher and a sync pill that says what sync is doing; it keeps working with icons only in a small window.
- Sidebar header with icon buttons for new note and New folder, and guide lines in the file tree.
- Links panel with collapsible sections (with counts) for backlinks, outgoing links and tags; backlinks are cards with a short excerpt. New shortcut, Ctrl+Shift+L, to show or hide it.
- Sync window rewritten as guided steps. You can give each device a nickname (kept on this computer only, never sent to other devices), and «Turn sync off» now asks for confirmation.
- Welcome screen as a launcher with «Open a folder», «Create vault», «Join a shared vault» and the recent vaults, and dialogs that look the same everywhere.
- Invite codes: `ns sync invite --code` prints a short code (`NNNN-word-word`, for example `4821-tiger-lamp`) and waits up to 10 minutes; `ns sync join` now takes a code or a ticket. The code opens a SPAKE2 exchange with a temporary rendezvous endpoint, and the ticket travels encrypted. One attempt per invite: a wrong code cancels it. The `spake2` crate is pinned and has never been independently audited (README, «Invite codes and security»).
- Sync window: «Invite a device» with the code, a countdown, the state and «Cancel», and «Show QR and full ticket» with the QR code of the ticket, the ticket text and «Copy ticket».
- Welcome screen: «Join a shared vault» (invite code or ticket, folder for shared vaults, «LAN only») creates a folder named after the inviter's vault and joins it; «Recent vaults» (up to 8) and a «Retry» button after a failed open.
- The app writes `neurospace.log` (rotated at 1 MiB) in the state base folder; it never holds a code, ticket, secret or note text.
- One-line installers `scripts/install.ps1` (Windows) and `scripts/install.sh` (Linux): per-user, no admin rights or root, SHA-256 checked against `SHA256SUMS`; running them again upgrades. Options `-Version`/`--version`, `--prefix` (Linux).
- Uninstall and purge: `-Uninstall`/`--uninstall` remove the programs and never touch vaults or sync state; `-Purge`/`--purge` also remove the sync state folder after a confirmation. On Windows there is also an entry in «Installed apps».
- Release workflow `.github/workflows/release.yml`: a `v*` tag builds the Windows zip and the Linux tarball, writes `SHA256SUMS` and creates a draft release with the installers attached.

### Changed

- One type scale for every widget, and consistent buttons, error text and accessible names.
- The sync pill says «Sync: starting…» in a neutral colour while the engine starts, and devices are grey unless sync is on. The sync window opens fresh each time, and a nickname you could not save is kept in the field.
- Notices show in the status strip with an icon by kind; information goes away after 6 seconds, errors stay until dismissed. «Create vault» refuses names a folder cannot have, and the welcome cards fit narrow windows.
- A wrong code now tells the joiner that the invite is cancelled and to ask for a new code; a malformed or cut-off first message counts as a wrong attempt on the inviter's side, and a failed invite no longer shows «invite failed» twice.
- The pasted ticket or code is cleared from the join form after a successful join; folder names drop Unicode format characters (bidi overrides, zero-width marks); the vault name sent in an invite no longer comes out empty for `--vault .`.
- An `app.json` that cannot be read is kept and reported on the welcome screen instead of being replaced by defaults.
- The Linux archive ships every font licence file, as the Windows zip does.
- README redesigned with pixel art and marked experimental (level 1 of the architecture).

## [0.1.0] - 2026-11-20

First release.

### Added

- Linux release: `scripts/linux-release.sh`, run in `rust:1-bullseye`, builds `neurospace` and `ns` in release, refuses to pack a binary that needs glibc newer than 2.31, and writes `dist/neurospace-0.1.0-linux-x86_64.tar.gz` (about 29 MB) with both binaries, `neurospace.desktop`, `neurospace.png`, the README, the MIT `LICENSE` and the Inter licence. The README gives the `docker run` line and the commands for a per-user install.
- Linux desktop entry `packaging/linux/neurospace.desktop`; its `StartupWMClass` matches the window's app id, and a test pins that.
- Windows and Linux sync tested both ways in `lan` mode: edits arrived in 0.21 to 0.36 s (Linux to Windows) and 0.46 to 0.51 s (Windows to Linux), and a delete landed in the other vault's trash.
- The Neurospace logo (`assets/logo/neurospace.svg`) as the window and taskbar icon, the icon of `neurospace.exe` on Windows and the logo of the welcome screen.
- `ns` command line: `list`, `read`, `write`, `append`, `delete`, `rename`, `search`, `links`, `graph` and `tags`, with text or `--json` output.
- `ns mcp`: an MCP stdio server exposing the note operations as ten tools (`list_notes`, `read_note`, `write_note`, `append_to_note`, `delete_note`, `rename_note`, `search_notes`, `get_links`, `get_graph`, `list_tags`) for AI agents.
- Sync engine (`ns-sync`): peer-to-peer sync of a vault between devices over `iroh`, with no server of its own; a CRDT document merges edits line by line, concurrent differences become conflict copies, removals go to the vault's trash, and a file that cannot be read is blocked instead of deleted. Modes `internet` (default) and `lan`.
- `ns sync run`, `invite`, `join <TICKET>`, `leave` and `status`: pair devices with a ticket, run the engine in the foreground (log on stderr, clean stop on Ctrl+C or SIGTERM) and inspect it, with `--json` output.
- `ns sync status` shows the relay the device reached (`relay: <url>`, or a hint to check the firewall in `internet` mode when there is none yet), and `status.json` and `ns sync status --json` carry the number of rejected entries of the sync document.
- Desktop app `neurospace` (new crate `ns-app`, `eframe`/`egui` with OpenGL): a welcome screen, then a window with a top bar, the file tree (folders start closed and only the rows in view are drawn, so a 10 000-note vault scrolls smoothly; long names are cut short) and search on the left, the open note in the middle, backlinks, outgoing links and tags on the right and a status strip. `neurospace [VAULT_DIR]` reopens the last vault when no folder is given.
- Notes: an editor with Markdown colouring, a preview with clickable wikilinks (a link to a note that does not exist yet creates it, an attachment link never does, only `http` and `https` links open outside the app), quick open, create, rename and delete (to the vault's trash) from the tree, and the shortcuts Ctrl+N, Ctrl+O, Ctrl+E, Ctrl+G, Ctrl+F and Ctrl+Plus, Ctrl+Minus, Ctrl+0.
- Saving: autosave 500 ms after the last keystroke, on focus loss, on switching notes, on opening another vault and on exit. The vault folder is followed, so an external edit of the open note appears shortly after; unsaved edits that meet a changed or removed file go to a `<name> (conflict <id>).md` note, also when the window closes or another vault is opened. A save that fails keeps the text in the editor and shows the error; when the note is left (another note, create, rename, delete, a link, another vault, closing the window) the text goes to a conflict note and the status strip says where, so a read-only note or a full disk never traps you or drops text. If the conflict note cannot be written either, you stay on the note, and a second close writes the text to `recovered/` in the state folder. Text typed into a note that had changed on disk is no longer dropped on exit; it is kept in a conflict note, once.
- Graph view (Ctrl+G or «Graph»): a force-directed layout with pan, zoom about the cursor, node dragging, hover highlighting, labels when zoomed in, «Fit graph» (and Home), «List view» (and Enter) for keyboard users, a click that opens a note for editing or creates a not-yet-created one (creating a note from the New dialog also leaves the graph). The repulsion uses a Barnes–Hut quadtree, edges that do not reach the view, allowing for half their line width, are not drawn, and above 10 000 notes the layout is not simulated («Large vault: simplified layout»); after a wake the layout animates for at most 10 seconds (and at most 1500 steps), then stays still until the next wake (a drag, a change of the vault). Graph links have their own colour token with at least 3 : 1 contrast against the document surface. The «Reduce motion» setting (`reduce_motion` in `app.json`) runs the layout to rest at once.
- Sync window («Sync» in the top bar or the status strip): create an invite (ticket in a read-only field with «Copy»), join a pasted ticket, turn sync off, switch between Internet and LAN only, and see this device's id, the peers, blocked notes with their reason and the relay. The engine runs on a background thread and starts with a vault only when it already has a sync group (or when you invite or join), so a vault that never used sync never contacts the network; when another process runs the engine the window is read-only; switching vault and exit stop the engine (waiting up to 10 seconds). The ticket never appears in notices, logs or `Debug` output. «Turn sync off» never starts the network, a mistyped ticket is rejected before the engine starts, the window notices an engine that ended by itself, a quick vault switch or quit also stops an engine that was still starting, and the busy spinner is skipped with «Reduce motion».
- Look and accessibility: glass tool areas over a neutral backdrop (Windows Mica where the system accepts it, simulated glass elsewhere), a solid document surface, «Reduce transparency», theme System, Light or Dark, text size 75 % to 200 %, Inter 4.1 embedded under the SIL Open Font License 1.1, a visible focus ring, an accessible name on every field and symbol button, nothing conveyed by colour alone, and a test that every text colour has a WCAG 2 contrast of at least 4.5 : 1 on every surface it can meet.
- Quitting and opening another vault run the same steps (save the open note or keep it in a conflict note, save the settings, stop the sync engine); a failure while quitting is written to stderr, a failure of both the save and the conflict note while opening another vault keeps you on the vault.
- `ns_core::ops::create_note` (never replaces a note, adopts existing folder spelling), `new_note_path` (the path a click on an unresolved link creates, spec 6.6), `ATTACHMENT_EXTENSIONS` with `Link::is_attachment` and `is_attachment_target`, and `StateDir::save_config` in `ns-sync`.
- Headless UI tests (`egui_kittest`) that drive the real UI from the welcome screen: note lifecycle, search and graph, external edit, sync window and the exit path.

### Changed

- Graph layout at scale: it cools down on a fixed schedule and comes to rest by its own rule (about 246 steps at 10 000 notes, on a clustered vault and on a random one), the view keeps fitting every note while it settles, and clustered vaults separate into visible groups; a vault with no structure stays a round mass but stops moving. In the headless release tests a 10 000-note vault with about 20 random links per note rests by that rule with a median frame of about 14 ms (layout step and painting together); the figure in the running app is not recorded here.
- Graph painting: when more than 7 000 links would be on screen, only the links of the hovered note and of the open note are drawn and the pane says «Zoom in to see every link»; zooming in brings every link back. Painting a 10 000-note frame takes about 3 ms (it was 22 ms). With the 10 000-note graph open the Linux release app peaked at about 280 MB resident (it was 0.8 to 1.15 GB on Windows the whole time); node discs are drawn as textured quads, about 1 MB of mesh data per frame instead of 12.7 MB.
- First sync round: on a 10 000-note vault (about 100 MB) that Windows has already scanned, the first round of `ns sync run` takes 4.6 to 5.6 s. On a vault just written, copied or restored, Windows Defender scans each file at its first read (about 12 to 15 ms per note, about 2 minutes for 10 000 notes); this is outside Neurospace and parallel reads do not help. The desktop app's first «Opening the vault…» can take a minute or more for the same reason (seen, not proven).
- The project is renamed from Second Brain to Neurospace: binaries `neurospace` and `ns`, crates `ns-*`, vault folder `.neurospace/`, `NS_*` environment variables, tickets `ns1/`.
- Desktop app: a Markdown link to a note (`[text](Other.md#heading)`, percent-decoded) now opens that note from the preview instead of saying only web links open; «Turn sync off» is also offered when the engine failed to start or ended, and the window says «Sync is not running: …»; when another process released the engine (for example `ns sync run` was stopped) the app takes it over at the next status refresh; the folder watcher starts before the index is built, so a change made during opening is not missed.
- Desktop app: saving the open note no longer recomputes its backlinks or reruns the search at once; only the note's own links and tags are refreshed, and backlinks and search results update when another note may have changed (create, rename, delete, conflict note, rebuilt index) or the open note changes. The echo of your own save, seen by the folder watcher, no longer replaces the index, so nothing is recomputed because of it. Search results for the open note itself are refreshed at the next such change or query.
- Graph view: «Fit graph» zooms in up to 200 %, so the labels of a small graph show, and out to 5 % (it stopped at 20 %), so every node of a vault of several thousand notes shows; with «Reduce motion» one frame spends at most 200 ms (it was 500 ms) on layout steps before the next frame is drawn.
- Attachment links (`![[image.png]]`, `[[report.pdf]]`) are no longer ghost notes in the graph: they produce no node and no edge.
- The ghost of a `./` link is named by the note a click would create, so `[[./new]]` in two folders gives two ghosts; ghosts of plain names and of `/` links are unchanged. A link for which no valid note path exists produces no ghost.
- Reading a note larger than 4 MiB is refused instead of loading it; writing over a note that is a symbolic link is refused; replacing a note keeps its file permissions.
- The folder filter of `list` and `list_notes` is validated like a note path (`Projects\Sub`, `../x`, `./projects` and hidden folders are errors) and accepts one trailing `/`.
- Note paths reject more Windows device names (`CON .md` with trailing spaces, `COM0`, `LPT0`, `COM¹`–`COM³`, `LPT¹`–`LPT³`, `CONIN$`, `CONOUT$`), because a Linux peer may legally hold such names.
- Creating a note writes a temporary file and links it into place, so a crash never leaves a half-written file under the note's name.
- Writing or appending to a read-only note is refused with a permission error on every platform; it used to replace the file on Linux. On Windows a replace denied for a moment (an indexer or antivirus holding the note) is tried again up to five times within about 150 ms; the sync engine never retries a conditional replace, it blocks the note and tries next round.
- Sync cost: an update message without updates no longer triggers two full rescans, the note count in the status comes from the last round, and the rename matching of the planner and the claim resolution of the document no longer scan or hash the whole vault for every note.
- Sync robustness: a message over the 1 GiB frame limit is reported instead of silently ending sessions; a failed compaction no longer stops files from being written; the engine starts without a file watcher (and says so) when watching fails, and makes a new one after the vault came back; a new session gets nothing before its `Version` arrived; a failed read of the group secret heals at the next tick; `peers.json` holds at most 256 peers; a version with trailing bytes is rejected.
- Housekeeping: `loro` is pinned to `~1.17`, the workspace declares `rust-version = "1.98"` (the oldest toolchain tested), `ns sync run` retries for one second while `ns sync invite` holds the lock, a stop request no longer waits for the first status, and `ns sync run` says when it creates a new group.
- MCP tool descriptions now state limits, result shapes and that rename does not rewrite links; read-only and destructive tools carry annotations.
- Sync at scale: a round reads only the files whose size or modification time changed (a file modified within the last 3 seconds is always read again), keeps the disk state between rounds, and the sync document keeps a per-note view that a change updates for the notes it touched, so one change no longer costs several full reads of the vault and copies of every text. A program that rewrites a file with the same size and puts its time back is not noticed until the file changes again; the engine still re-reads a file before it replaces, moves or trashes it. A change now reaches the other device in about 0.66 s (median of 12, at most 0.72 s; about 4.2 s before), measured with two release `ns sync run` processes in `lan` mode on 10 000 notes and about 100 MB on Windows. A round ends after one pass when that pass confirms itself (every step only edited a note's text in the document, or only wrote, created or trashed a file from the document, and nothing blocked); otherwise a second pass runs as before, and the per-note view finds the changed notes from the new operations instead of asking the CRDT library for a diff.
- Status file: a keeper thread rewrites `status.json` at least every 5 seconds while a long round runs, so the first round of a large vault no longer reads as «engine not running»; the file carries `mode`, `notices` and `busy`, and `ns sync status` says «a sync round is running» (see the README). A queued `ns sync leave` leaves no status file behind, and a read of `status.json` that finds no file reads four more times, 10, 20, 30 and 40 ms apart (about 100 ms in all), before it says «engine not running». On Windows a denied read or replacing rename of a state file is tried again up to five times within about 150 ms.
- Desktop app: the index follows the vault folder by differences instead of rebuilding in full (a note the app wrote itself leaves the index when its file vanishes, also if the file was not valid UTF-8 before), and the sync window reads the engine's state from `status.json` instead of asking the engine, so it never waits for a busy round (a status up to 30 seconds old stays on screen if the file cannot be read).

### Fixed

- Renaming a note onto an existing file could replace it without a trace (on Windows, by naming it with its 8.3 short name); rename now refuses whenever anything is at the destination.
- One folder that could not be listed (access denied) made list, search, links, graph and tags fail; it is now reported as ignored and the scan goes on.
- Two MCP tool calls at the same moment could lose text (`append_to_note` on the same note); tool calls now run one at a time.
- A `[[Note#Heading\|Alias]]` link inside a table kept a backslash in its heading.
- Sync read a vault that disappeared during a scan (a pulled drive, an unmount) as "every note deleted" and sent the deletions to the other devices; the marker folder is now checked again after the scan. A note whose name differs only in case from another is blocked instead of taking over the synced note.
- `ns sync leave` now works when the vault lost its `.neurospace` folder or a state file is corrupt, an unreadable `base.json` is reset instead of stopping sync, and the "folder is missing" error says how to get out.

### Security

- The sync state files (device key, group secret, history) are readable by their owner only on Linux.
- A crash while a state file is written can leave a temporary file with the group secret or a snapshot: `ns sync leave` removes such leftovers (best effort, never failing the leave) and the engine removes stale ones when it starts.
- A sync ticket contains the group secret and is a password: whoever holds it can join the group and read and write every note. `ns sync run` never logs a ticket or the secret.

[Unreleased]: https://github.com/arturograntchiappini-bit/neurospace/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/arturograntchiappini-bit/neurospace/compare/v0.1.0...v1.1.0
[0.1.0]: https://github.com/arturograntchiappini-bit/neurospace/releases/tag/v0.1.0
