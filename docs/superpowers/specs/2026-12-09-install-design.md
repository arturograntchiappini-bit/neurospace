# Neurospace — faster, cleaner installation (level 2, project 3)

Date: 2026-12-09. Status: **[Proposto — applicato su delega]**: written by the orchestrator under the user's full delegation of 2026-12-09 («da qua procedi in totale autonomia fino al completamento integrale»); the user asked for the plans to be ready on GitHub before execution.

## 1. Intent and why

User's words (2026-12-09): «controlla i metodi di installazione, devono essere più veloci e puliti».

How it works today (README «Quick start», «Install and build»):
- Windows: download a zip from the Release page, unzip it somewhere, run `neurospace.exe`, put `ns.exe` on the `PATH` by hand. No Start-menu entry, no uninstall, no upgrade path.
- Linux: download a tarball, unpack, run five shell commands (`install`, `mkdir`, `sed`, `install`), make sure `~/.local/bin` is on `PATH`.
- Release assets are built by hand on the developer PC (Windows build plus a Docker build for Linux) and uploaded by hand.
- Building from source takes minutes and needs Rust 1.98 (and Docker for the Linux script).

So «slow and messy» is: many manual steps, nothing to uninstall or upgrade, and releases that depend on one PC.

## 2. Goals, non-goals, anti-goals

Goals:
1. **One command per system** installs or upgrades the latest release for the current user, without admin rights, in seconds:
   - Windows PowerShell: `irm https://github.com/arturograntchiappini-bit/neurospace/releases/latest/download/install.ps1 | iex`
   - Linux: `curl -fsSL https://github.com/arturograntchiappini-bit/neurospace/releases/latest/download/install.sh | sh`
2. The result is a clean install: Windows → `%LOCALAPPDATA%\Programs\Neurospace` (the folder already used on the user's PC), Start-menu shortcut, user `PATH`, an entry in «Installed apps» with a working uninstall; Linux → `~/.local/bin/{neurospace,ns}`, desktop entry with the absolute path, icon, a `PATH` hint when `~/.local/bin` is missing.
3. **Uninstall** is one command or one click (Windows «Installed apps»; `sh install.sh --uninstall`), and never touches vaults or sync state unless asked (`--purge` removes the state base too, after a prompt that names the folder).
4. Downloads are **verified**: the scripts check the SHA-256 against the release's `SHA256SUMS` before installing anything.
5. **Releases build themselves**: pushing a tag `v*` runs a GitHub Actions workflow that builds the Windows zip and the Linux tarball (in `rust:1-bullseye`, glibc ≤ 2.31 as today), writes `SHA256SUMS`, attaches `install.ps1`, `install.sh` and the archives to a draft GitHub Release.
6. A running app is handled: the Windows installer asks the user to close Neurospace when its files are in use, instead of failing half way.

Non-goals: MSI/MSIX, winget, Scoop, `.deb`, `.rpm`, AppImage, Flatpak (each is a separate publishing channel; can come later on top of the same release assets); code signing (needs a paid certificate; SmartScreen will warn on first run, documented); auto-update inside the app; a `neurospace://` URL handler.

Anti-goals: anything that needs admin/root; an installer that deletes notes or sync state by default; a script that runs an unverified download; a release that differs from what CI tested.

## 3. Constraints

CLAUDE.md V.3. The product stays Rust only; installer scripts are distribution tooling like the existing `scripts/linux-release.sh` (PowerShell 5.1-compatible for Windows, POSIX `sh` for Linux). Windows 10/11 and Linux with glibc ≥ 2.31.

## 4. Approaches considered

- **A — install scripts on the Release + CI release workflow (chosen).** Smallest moving parts, no new toolchain, one-liners match what users of similar tools expect, upgrades are re-running the line.
- **B — native installers (MSI via WiX, `.deb`/AppImage).** Cleaner for some users, but each needs its own toolchain and testing; out of scope now, can reuse A's assets.
- **C — self-installing binary (`neurospace --install`).** Rust-only, but the user still has to download and run an unsigned exe first; no gain over A's one-liner and more code in the product.

## 5. Design

### 5.1 Release workflow `.github/workflows/release.yml`
- Trigger: `push` of tags `v*`, plus `workflow_dispatch` with a tag input for re-runs.
- Jobs: `windows` (windows-latest, Rust 1.98, `cargo build --release --locked -p ns-cli -p ns-app`, zip `neurospace-<ver>-windows-x86_64.zip` with `neurospace.exe`, `ns.exe`, `README.md`, `LICENSE`, `Inter-LICENSE.txt` plus every new font licence the UI project adds); `linux` (ubuntu-22.04 running `scripts/linux-release.sh` inside `rust:1-bullseye`); `publish` (needs both: downloads artifacts, writes `SHA256SUMS` (`sha256sum` format), uploads archives + `SHA256SUMS` + `scripts/install.ps1` + `scripts/install.sh` to a **draft** release named `Neurospace <ver>` with notes from the matching `CHANGELOG.md` section). The version in the tag must equal the workspace version, else the workflow fails.
- The draft is published by the orchestrator after checking it (publishing is an outward action).

### 5.2 `scripts/install.ps1`
- Parameters: `-Version <x.y.z>` (default latest), `-Uninstall`, `-Purge`. Works when piped to `iex` (no `param` reliance when piped: reads `$env:NEUROSPACE_VERSION` etc. as the fallback).
- Steps: resolve the release (GitHub API `releases/latest` or the tag), download zip and `SHA256SUMS` to a temp folder, verify with `Get-FileHash`, stop if `neurospace.exe`/`ns.exe` are running (message: «Close Neurospace and run the command again»), extract to a staging folder, replace `%LOCALAPPDATA%\Programs\Neurospace` atomically (rename old → `.old`, move new, delete `.old`), create `Start Menu\Programs\Neurospace.lnk`, add the folder to the user `PATH` if absent, write the uninstall key `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Neurospace` (`DisplayName`, `DisplayVersion`, `Publisher`, `DisplayIcon`, `InstallLocation`, `UninstallString` = `powershell -NoProfile -ExecutionPolicy Bypass -File "<install dir>\uninstall.ps1"`, `NoModify`, `NoRepair`), copy itself as `uninstall.ps1` into the install folder. Prints the installed version and how to start it.
- Uninstall: removes the folder, shortcut, `PATH` entry and key; `-Purge` additionally removes `%LOCALAPPDATA%\neurospace` after a `Read-Host` confirmation (skipped when non-interactive: then it refuses and says how).

### 5.3 `scripts/install.sh`
- Options: `--version X.Y.Z`, `--uninstall`, `--purge`, `--prefix DIR` (default `~/.local`). POSIX `sh`, needs `curl` or `wget`, `tar`, `sha256sum` or `shasum -a 256`.
- Steps: check `x86_64` and glibc ≥ 2.31 (`ldd --version`), else a clear error; download tarball + `SHA256SUMS`, verify, unpack to a temp dir, `install -Dm755` both binaries, write the desktop file with the absolute `Exec`, install the icon to `hicolor/256x256/apps`, run `update-desktop-database`/`gtk-update-icon-cache` when present (ignore failure), print a `PATH` hint if needed. Uninstall/purge mirror Windows (`~/.local/share/neurospace` for purge, with confirmation; refuses without a TTY).

### 5.4 Docs
README «Quick start» becomes the two one-liners plus «what the script does» and «uninstall»; manual archive install and build-from-source stay below. SmartScreen and unsigned-binary note. CHANGELOG entry.

## 6. Verification
- `release.yml` validated by a run on a test tag (`v1.1.0-rc.1`, draft, deleted afterwards) — orchestrator.
- `install.sh`: run in containers `debian:bookworm`, `ubuntu:22.04`, `fedora:40` (install, `ns --version`, `desktop-file-validate`, upgrade over itself, uninstall leaves no file, purge refuses without TTY); a tampered `SHA256SUMS` makes it stop before installing. Also `shellcheck` clean.
- `install.ps1`: on this PC against the rc release: install, `ns --version`, shortcut and uninstall key exist, upgrade over itself, uninstall from «Installed apps» removes everything but `%LOCALAPPDATA%\neurospace`; with `neurospace.exe` running it refuses cleanly; a tampered checksum stops it. `PSScriptAnalyzer` if available.
- No admin prompt at any point.

## 7. Left to the builder
Exact messages beyond those quoted; temp-folder names; how the latest version is resolved (API JSON or the `latest/download` redirect).
