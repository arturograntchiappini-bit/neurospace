# Neurospace — UI refinement: typography, clarity, polish (level 2, project 4)

Date: 2026-12-09. Status: **[Proposto — applicato su delega]**: written by the orchestrator under the user's full delegation of 2026-12-09. The level-1 visual direction stays binding (CLAUDE.md V.1, 2026-11-17): «molto semplice e minimal ma molto molto ben leggibile e accessibile, polished, un po' stile mac con effetto glass»; neutral backdrops only, no coloured gradients.

## 1. Intent and why

User's words (2026-12-09): «un po' di refinement sull'UI che sembra molto basilare e poco intuitiva, anche di estetica i font sono abbastanza brutti». User profile: wants measured, top-tier UI and hates anything that looks AI-generated or templated.

What the current screens show (`docs/images/*.png`, read on 2026-12-09):
- **Fonts:** the editor uses egui's built-in monospace at a small size, so writing looks like a terminal; headings in edit mode are the same size as body text; Inter is used everywhere else at one weight and size, so nothing stands out.
- **Top bar:** five text buttons (`New`, `Quick open`, `Graph`, `Preview`, `Sync`) with the same weight, no icons, no grouping, no state; the active view is not visible; sync state is only text in the status bar.
- **Sidebar:** a plain tree with tiny triangles; no icons for folders or notes, no indentation guides, no header actions (new note/folder are only in a context menu nobody discovers).
- **Editor:** text starts at the far left of a very wide surface, no comfortable line length, no title area.
- **Right panel:** backlinks are long blue paragraphs with raw `[[…]]` syntax; sections are tiny all-caps labels.
- **Sync window:** a column of small all-caps labels and plain buttons; device ids are 64-hex strings; nothing says what to do first.
- **Welcome:** one picker; (project 1 adds recent vaults and «Join a shared vault» functionally).

## 2. Goals, non-goals, anti-goals

Goals:
1. **Typography that reads like a writing app:** a proportional, highly legible writing face for the editor, a reading face for preview, a proper monospace only for code, and a clear type scale (sizes, weights, line height).
2. **Obvious structure and state:** icon+label controls grouped by purpose; the current view (Edit / Preview / Graph) visible as a segmented control; sync state visible at a glance as a status pill with a coloured dot that opens the Sync window.
3. **Discoverable actions:** sidebar header with «New note» and «New folder» buttons and the search field; hover affordances; empty states that say what to do; tooltips with shortcuts.
4. **Comfortable editing:** centred text column (max ≈ 72 characters), larger headings in edit mode, quieter Markdown syntax, title area showing the note name.
5. **Readable backlinks:** cards with note title and a one-line excerpt where `[[links]]` are rendered as link text, not raw syntax; counts in section headers.
6. **A Sync window that guides:** primary action first (Invite / Join), devices shown with a friendly name (local nickname, editable; default «Device 1a2b3c») and online dot, technical details (ids, relay, mode explanation) collapsed under «Details».
7. **Welcome screen as a launcher:** logo, «Open folder», «Create vault», «Join a shared vault», recent vaults with path and last-opened, consistent cards.
8. Keep or improve accessibility: WCAG AA contrast for all text (4.5:1 body, 3:1 large and UI graphics), visible 2 px focus ring, keyboard reachability, AccessKit names, Reduce motion/transparency honoured.

Non-goals: new features beyond the above (no tabs, no plugins, no themes picker, no WYSIWYG editor); changing graph physics; mobile layouts.

Anti-goals: coloured gradients or glows; decorative noise; emoji as icons; more than one accent colour; a busier screen than today; any regression in the 10 000-note performance numbers (CLAUDE.md V.7, M3b/M4).

## 3. Constraints

CLAUDE.md V.3 (Rust only; `theme.rs` stays the only place for colours, fonts, radii and shadows). Fonts and icons must be embeddable with OFL/ISC/MIT licences, licence files shipped next to the binaries (the release archive lists change accordingly). Binary size may grow by at most ~3 MB.

## 4. Approaches considered

- **A — refine inside the current egui shell with a real type system, an icon font and redesigned components (chosen).** Keeps architecture and tests; biggest visible win per line changed.
- **B — custom-drawn widgets everywhere (own buttons, own text layout).** More control, much more code and test churn; not needed for the goals.
- **C — switch UI toolkit (e.g. Slint, Iced).** Rewrite of the GUI and its 1 000+ UI tests; out of proportion.

## 5. Design

### 5.1 Type system (in `theme.rs`)
- **UI:** Inter (already embedded) — Regular 400, Medium 500 (new file), SemiBold 600; tabular numbers where counts are shown.
- **Editor (edit mode):** **iA Writer Quattro S** (SIL OFL 1.1, from github.com/iaolo/iA-Fonts) Regular and Bold — a proportional writing face designed for Markdown editing. Code spans and fenced code inside the editor use **JetBrains Mono** (OFL 1.1) Regular.
- **Preview:** body in iA Writer Quattro S too (one reading voice across edit and preview), headings in Inter SemiBold, code in JetBrains Mono.
- **Scale (points at zoom 1.0):** UI small 12, UI body 13.5, UI emphasis 13.5/600, section header 12/600 (sentence case, no letter-spaced capitals), editor body 16 with line height 1.55, H1 26/700, H2 21/700, H3 18/600, code 14.5, window title area 20/600.
- Markdown syntax characters (`#`, `**`, `[[`, `]]`) in edit mode are drawn in the secondary colour.

### 5.2 Icons
**Lucide** icon font (ISC licence) as a TTF family `icons`, a curated subset (≤ 40 glyphs) generated at build time is not needed: embed the full TTF if ≤ 500 KB, else a subset committed with its generation command documented. Every icon-only control has a tooltip and an AccessKit label; icons sit at 16 pt, optically centred.

### 5.3 Layout and components
- **Top bar (glass):** left: sidebar toggle, vault switcher (vault name + chevron, opens recent vaults / open another / create); centre: segmented control `Edit · Preview · Graph` (Ctrl+E / Ctrl+G still work); right: «New note» (icon+label on wide windows, icon only below 900 pt), «Search» (Ctrl+O, quick open), sync pill (`● Synced` green / `● Syncing…` amber / `● Offline` grey / `Sync off` no dot; tooltip with peers online), «…» menu.
- **Sidebar:** header row with the search field and two icon buttons (new note, new folder — a «new folder» creates `folder/Untitled.md` because folders exist only through notes; confirm dialog explains); tree rows 28 pt tall with folder/note icons, chevrons, 1 px indentation guides in the hairline colour, hover fill, rounded selection; counts of notes on collapsed folders in secondary text; empty vault state «No notes yet — New note (Ctrl+N)».
- **Editor:** title area (note name, 20/600; double-click renames, as the tree does); text column centred, max width 720 pt with 32 pt side padding, wrapping on; status bar: word count, saved state (`Saved` / `Saving…` / error), cursor-independent.
- **Right panel:** «Backlinks 5», «Outgoing links 2», «Tags 2» collapsible headers; each backlink a card (title 13.5/600 + one-line excerpt with links rendered as text, ellipsised); hover fill; click opens.
- **Sync window:** header with state pill; primary row «Invite a device» / «Join» as two equal buttons; invite area from project 1 restyled (big code in JetBrains Mono 28 pt, countdown, QR under a disclosure); «Devices» list: dot, nickname (editable inline, stored per vault in the sync state dir as `names.json`, never sent to peers), «this device» first; «Details» disclosure: device ids (copyable), relay, mode switch with its explanation; «Turn sync off» as a quiet destructive button at the bottom with a confirmation.
- **Welcome:** centred column: logo, title «Neurospace», three cards (Open folder, Create vault — picks a parent and a name and creates an empty folder, nothing else, consistent with «files are the truth»; Join a shared vault), then «Recent» list (name, path in secondary text, «not found» dimmed, remove on hover).
- **Dialogs and menus:** consistent 12 pt radius, 20 pt padding, primary button filled with the accent, secondary quiet; destructive actions in red text with confirmation.
- **Notices/toasts:** bottom-right, glass, icon by kind, auto-dismiss 6 s (errors stay until dismissed).

### 5.4 Colour and depth
Keep the palette tokens; add `success`, `warning`, `danger` (AA on both surfaces), `text_tertiary` (for syntax characters and metadata, ≥ 4.5:1 on the document surface in both themes), `accent_fill` (filled primary button, white text ≥ 4.5:1). Contrast is asserted in unit tests like the existing ones.

### 5.5 Verification
- Unit tests in `theme.rs` for every new contrast pair and the type scale; existing kittest suites updated, new ones for each component behaviour (segmented control state, sync pill states, sidebar header actions, backlink excerpt rendering, device nickname edit, welcome cards, responsive top bar below 900 pt).
- Screenshots: `scripts/screenshots.sh` regenerated (dark and light, 1440×900), plus a before/after sheet; the orchestrator looks at every capture against the anti-goals.
- Performance: the 10 000-note checks of M3b/M4 re-run (open, scroll, search, graph); no regression beyond 10 %.

## 6. Left to the builder
Exact pixel nudges within the scale; icon choice per action from Lucide; animation durations under 200 ms (none when Reduce motion is on).
