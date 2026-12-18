# AltHive

**One hive for every Roblox alt.**

AltHive is a local-first, open-source desktop workspace for managing Roblox accounts, launching supported clients, and monitoring running sessions. It is built with Rust, Tauri 2, React, TypeScript, Tailwind CSS, and Vite, with a Linux-first design and graceful degradation on other platforms.

## Core features

- **Encrypted account vault:** Password-protected local storage using Argon2id and AES-256-GCM, zeroized keys and secrets, owner-only file permissions, atomic writes, and `.bak` recovery.
- **Account management:** Add accounts with validated Roblox session cookies, edit aliases/descriptions/groups, filter and search, remove, and track validation health and staleness.
- **Validation and import/export:** Batch cookie validation with retry-bounded requests, encrypted backups, merge/replace restore, and import of plaintext legacy `AccountData.json` exports.
- **Games and servers:** Search Roblox games, browse public servers with pagination, join servers, and keep a bounded local favorites/recent library.
- **Saved places:** Manually entered place IDs are saved (up to 20) with the game name and icon, so they can be joined again with one click.
- **Supported client launching:** Launch installed clients through Sober, Vinegar, `xdg-open`, a user-configured executable, or platform-native openers using documented `roblox-player:` URIs.
- **Running clients:** Linux `/proc` scanning for Roblox-compatible processes with CPU and memory usage, plus optional `wmctrl` window listing and focusing.
- **Preferences, themes, and localization:** Dark/light/system themes, amber accent palette, reduced-motion support, English and German translations, and persisted validated settings.
- **Diagnostics:** Sanitized capability report that never includes cookies, account identifiers, or filesystem paths.

AltHive intentionally does **not** implement multi-instance bypasses, botting or auto-rejoin, script execution, remote-control servers, client patching, hidden telemetry, or credential logging.

## Architecture

```text
crates/althive-core/   Pure-Rust domain logic, persistence, Roblox client, launch/process integration, tests
src-tauri/             Thin Tauri 2 shell: window setup, state, IPC commands, capabilities
src/                   React + TypeScript + Tailwind CSS workspace UI and tests
docs/AUDIT.md          Reference source audit, feature decisions, license review, and roadmap
```

Business logic lives in `althive-core` so it can be tested without a desktop runtime. The Tauri shell only exposes typed commands and minimal dialog permissions. The frontend calls those commands through `src/bridge.ts` and normalizes backend errors into structured codes and messages.

Reference project analysis, feature dispositions, and architectural rationale are documented in [`docs/AUDIT.md`](docs/AUDIT.md).

## Requirements

- **Rust:** 1.92 or newer (workspace `rust-version`).
- **Node.js:** 22.12 or newer (Node 24/26 also supported; Node 26.13 used for verification) with npm.
- **Linux desktop libraries for Tauri 2:** `pkg-config`, `webkit2gtk-4.1`, `gtk+-3.0`, `libsoup-3.0`, and `dbus-1` development packages. On Debian/Ubuntu these typically come from `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libdbus-1-dev`, and `librsvg2-dev` (plus common Tauri build prerequisites such as a C compiler and `libssl-dev`).
- **Optional runtime tools:** `wmctrl` for client-window listing/focusing; Sober or Vinegar (or a configured executable) for launching Roblox.

## Installation and build

Prebuilt installers (Windows `.exe`, Linux `.deb` and `.AppImage`) are attached to [GitHub Releases](https://github.com/ShervinBabaei2007/althive/releases).

```bash
npm install
npm run build          # Type-check and build the frontend into dist/
npm run tauri build    # Build the native desktop application and bundles
```

For development with hot reload:

```bash
npm run tauri dev
```

`npm run tauri dev` starts the Vite dev server on `http://127.0.0.1:1420` and launches the Tauri shell.

The frontend alone can be validated without desktop libraries:

```bash
npm run typecheck
npm run lint
npm test
npm run build
```

The native shell can be checked directly with:

```bash
cargo check -p althive
```

### Current validation status

The core crate and frontend are fully implemented, linted, tested, and built in the development environment. Native compilation of `src-tauri` is blocked there because the Linux WebKit/GTK/soup/dbus development packages are not installed and cannot be installed without administrator access. See [`DEVELOPMENT.md`](DEVELOPMENT.md) for the exact verified checks, benchmark results, and remaining limitations.

## Data locations and configuration

On Linux, AltHive uses standard XDG directories:

- Data: `${XDG_DATA_HOME:-~/.local/share}/althive/` (`vault.json`, `library.json`, backups)
- Config: `${XDG_CONFIG_HOME:-~/.config}/althive/` (`settings.json`)
- Cache: `${XDG_CACHE_HOME:-~/.cache}/althive/`

Set `ALTHIVE_DATA_DIR=/path/to/dir` to root all application files under a custom directory. Vault, backup, library, and settings files are written atomically with owner-only permissions where supported.

The vault password is required to create or unlock the vault; there is no device-identifier fallback or recovery key. Keep backups of `vault.json` and exported encrypted backups in a safe location.

## Security summary

- Vault and encrypted backups use Argon2id (default 19 MiB, 2 iterations, 1 lane) and AES-256-GCM with a unique nonce per write and authenticated headers.
- Account summaries never include session cookies; secrets are zeroized where practical and `Debug` output redacts tokens.
- Errors returned to the UI use stable codes and sanitized messages without response bodies, cookies, or request headers.
- Tauri CSP restricts scripts, frames, and connections; capabilities allow only `dialog:allow-open` and `dialog:allow-save` for the main window.
- All network calls go to documented Roblox API endpoints configured in one place; tests use local mock servers and synthetic accounts.
- No telemetry, analytics, or external logging services are included.

## Testing

```bash
# Rust core
cargo fmt --all -- --check
cargo clippy -p althive-core --all-targets -- -D warnings
cargo test -p althive-core

# Optional reproducible release benchmark
cargo run --release -p althive-core --example benchmark

# Frontend
npm run typecheck
npm run lint
npm test
npm run build
```

The core suite covers validation, legacy import, encrypted vault round-trips and recovery, Roblox API behavior through a mock HTTP server, launch URI generation, process parsing, window parsing, settings, library storage, and diagnostics. Frontend tests cover vault flows, account/game/backup/settings/diagnostics interactions, localization, and formatting.

## Supported platforms

- **Linux (primary):** Process monitoring (`/proc`), optional `wmctrl` window management, Sober/Vinegar/`xdg-open`/custom launcher detection.
- **macOS and Windows:** Core domain logic and platform-specific launcher paths are implemented behind conditional compilation, but process monitoring returns empty results on non-Linux platforms and these targets have not been runtime-validated. The UI degrades gracefully using capability checks.

## Credits and license

AltHive is original software licensed under **GPL-3.0-or-later**; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

It was informed by studying three GPL-3.0 reference projects (no source code copied):

- Roblox Account Manager by ic3w0lf22
- Roblox Account Manager v4 by niccsprojects (continuation of ic3w0lf22's project)
- Evanovar Roblox Account Manager by Evanovar

AltHive is not affiliated with or endorsed by Roblox Corporation.
