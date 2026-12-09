# UI refinement — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Neurospace read and feel like a polished writing app: real type system, icons, clear state, discoverable actions, guiding Sync window and welcome launcher.

**Architecture:** All tokens (fonts, sizes, colours, radii) stay in `crates/ns-app/src/ui/theme.rs`; components are redrawn in the existing `ui/*.rs` modules; behaviour stays in `state/*`, unit-tested without egui. Runs **after** the invite-join plan (it restyles that plan's screens).

**Tech Stack:** eframe/egui 0.37, egui_commonmark 0.26, egui_kittest, embedded TTF fonts (Inter, iA Writer Quattro S, JetBrains Mono, Lucide).

**Spec:** `docs/superpowers/specs/2026-12-09-ui-refinement-design.md` (read it whole); level-1 spec 9.6 for the glass rules.

## Global Constraints

- Neutral backdrops only, no coloured gradients, one accent colour; glass only on tool areas, the note on a solid surface (CLAUDE.md V.1).
- `theme.rs` is the only place with colour literals, font bytes, sizes, radii, shadows.
- Type scale exactly as spec §5.1 (UI small 12, UI body 13.5, section header 12/600 sentence case, editor body 16 with line height 1.55, H1 26/700, H2 21/700, H3 18/600, code 14.5, title area 20/600).
- Fonts: Inter Regular/Medium/SemiBold; iA Writer Quattro S Regular/Bold (OFL 1.1); JetBrains Mono Regular (OFL 1.1); Lucide TTF (ISC). Each licence file in `crates/ns-app/assets/` and in both release archives (`scripts/linux-release.sh`, Windows zip list in `release.yml` and README).
- Contrast: body text ≥ 4.5:1, large text and UI graphics ≥ 3:1, on both document and glass composites, both themes, all three materials — asserted in tests.
- Every icon-only control: tooltip with its name and shortcut, AccessKit label.
- Device nicknames live in `<state dir>/names.json`, never sent to peers, max 40 chars, sanitized like note titles.
- Performance: M3b/M4 10 000-note numbers within +10 %.
- CLAUDE.md V.3 code standards.

## Review Focus

1. Zoom 0.75 and 2.0 → no clipped or overlapping controls in the top bar, sidebar header and Sync window. Test in Tasks 3–6 (kittest at both zoom levels).
2. Window at minimum size 720×480 → top bar collapses labels to icons, nothing overflows. Test in Task 3.
3. Light theme with Reduce transparency → all new tokens still AA. Test in Task 1.
4. A note name of 200 characters or with emoji → title area and tree rows ellipsise, no layout break. Test in Tasks 4 and 5.
5. Keyboard only: Tab reaches every new control in a sensible order, focus ring visible. Test in Tasks 3 and 6.

---

### Task 1: Type system, fonts and tokens

**Files:** `crates/ns-app/assets/` (add `Inter-Medium.ttf`, `iAWriterQuattroS-Regular.ttf`, `iAWriterQuattroS-Bold.ttf`, `JetBrainsMono-Regular.ttf`, `lucide.ttf` and their licence files, downloaded from the upstream releases with their SHA-256 recorded in `crates/ns-app/assets/FONTS.md`), `src/ui/theme.rs`.

**Produces:** font families `Proportional` (Inter), `Name("medium")`, `bold_family()`, `Name("writer")`, `Name("writer-bold")`, `Monospace` (JetBrains Mono first), `Name("icons")`; `pub struct TypeScale` constants per spec; new palette tokens `success`, `warning`, `danger`, `text_tertiary`, `accent_fill`, `on_accent`; helper `pub fn icon(ui, glyph: char, size) -> RichText`; `pub mod glyphs` with named `char` constants for every Lucide glyph used later.

- [ ] Tests: `should_register_every_family`, `should_meet_contrast_for_new_tokens_in_every_theme_and_material`, `should_keep_section_headers_in_sentence_case_style` (size 12, family bold), existing theme tests still pass.
- [ ] Implement; `cargo test -p ns-app theme` PASS; clippy clean; binary size growth < 3 MB (report the number).
- [ ] Commit `feat(ui): add the type scale, writing fonts and icon font`.

### Task 2: Editor and preview typography

**Files:** `src/ui/editor.rs`, `src/state/markup.rs`, preview setup (where `egui_commonmark` is configured).

- [ ] Tests: highlighter assigns `writer` family to body, heading sizes 26/21/18, syntax characters `text_tertiary`, code spans monospace; editor column max width 720 with 32 padding and wrapping on (layout test in `tests/ui_editor.rs`); title area shows the note name and double-click starts rename; 200-char name ellipsised.
- [ ] Implement; tests PASS; 10 000-note save/scroll unit timings unchanged.
- [ ] Commit `feat(ui): writing typography and a centred editor column`.

### Task 3: Top bar

**Files:** `src/ui/shell.rs`, `src/ui/menu.rs`, `src/state/panels.rs` (view enum if needed), `tests/ui_shell.rs`.

- [ ] Tests: segmented control shows the current view and switches it (and Ctrl+E/Ctrl+G keep working); sync pill text/dot for each `SyncState` and peer counts (Synced, Syncing…, Offline, Sync off) and opens the Sync window; vault switcher lists recent vaults (from project 1 settings) and «Open another vault»; below 900 pt width labels become icons with tooltips; Tab order: sidebar toggle → vault switcher → segmented → new note → search → sync → menu; zoom 0.75/2.0 no overlap.
- [ ] Implement; PASS; commit `feat(ui): grouped top bar with view switcher and sync pill`.

### Task 4: Sidebar

**Files:** `src/ui/sidebar.rs`, `src/state/tree_rows.rs` (note counts), `src/state/workspace.rs` (new folder = `folder/Untitled.md` through the existing create path), `tests/ui_notes.rs`.

- [ ] Tests: header has search + New note + New folder; New folder dialog creates `<name>/Untitled.md` and selects it; rows 28 pt with icons and indentation guides; collapsed folder shows note count; empty vault state text; long/emoji names ellipsised; virtualised scrolling still used (5 000-note folder test unchanged).
- [ ] Implement; PASS; commit `feat(ui): sidebar header actions, icons and guides`.

### Task 5: Right panel

**Files:** `src/ui/inspector.rs`, `src/state/panels.rs` (excerpt rendering: `[[Target|Alias]]` → `Alias`, `[[Target]]` → `Target`, one line, ellipsised at 120 chars), `tests/ui_notes.rs`.

- [ ] Tests: excerpt function cases; headers «Backlinks 5» etc. collapsible and remembered for the session; card click opens the note.
- [ ] Implement; PASS; commit `feat(ui): backlink cards with readable excerpts`.

### Task 6: Sync window and device nicknames

**Files:** `src/ui/sync_window.rs`, `src/state/sync_panel.rs`, `crates/ns-sync/src/state.rs` (`StateDir::names() -> Result<BTreeMap<String,String>>`, `save_names`, file `names.json`, atomic write, private permissions like other state files), `tests/ui_sync.rs`.

- [ ] Tests: names round-trip and sanitising (≤ 40 chars, control chars removed); default name `Device <first 6 hex>`; layout order (state pill, Invite/Join row, invite area, Devices, Details collapsed, Turn sync off with confirmation); inline rename saves; ids only inside Details; zoom 0.75/2.0 no overlap; keyboard reachability.
- [ ] Implement; PASS; commit `feat(ui): guiding sync window and local device names`.

### Task 7: Welcome launcher, dialogs and notices

**Files:** `src/ui/welcome.rs`, `src/ui/dialogs.rs`, `src/ui/shell.rs` (notices), `src/app.rs` (Create vault), `tests/ui_shell.rs`.

- [ ] Tests: three cards present and working (Create vault creates an empty folder under the chosen parent with a sanitized name and opens it; refuses an existing non-empty folder); Recent list with path, «not found» dimmed, remove button; dialogs use primary/secondary/destructive styles; error notices persist, info notices dismiss after 6 s (time injected).
- [ ] Implement; PASS; commit `feat(ui): welcome launcher and consistent dialogs`.

### Task 8: Screenshots, docs, licences

**Files:** `scripts/screenshots.sh` (if it needs new scenes: welcome, sync window with invite), `docs/images/*`, `README.md` (screenshots, fonts and licences, look section), `CHANGELOG.md`, `scripts/linux-release.sh` and the Windows archive list (new licence files).

- [ ] Regenerate captures; commit `docs: new screenshots and font licences`.

### Orchestrator checks
- Look at every capture (dark/light, Mica/simulated/opaque) against the anti-goals; before/after sheet.
- Re-run the 10 000-note GUI measurements of M3b/M4 on a release build.
- Windows + Linux container suites, fmt, clippy.
