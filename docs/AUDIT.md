# AltHive Source Audit and Architecture Roadmap

## 1. Scope

Three reference archives were extracted without modification into `reference/`:

| Directory | Upstream project | Archive |
| --- | --- | --- |
| `reference/v4` | Roblox Account Manager v4 (niccsprojects) | `Roblox-Account-Manager-4.zip` |
| `reference/ic3w0lf22` | Roblox Account Manager (ic3w0lf22) | `Roblox-Account-Manager-master.zip` |
| `reference/evanovar` | Evanovar Roblox Account Manager | `RobloxAccountManager-main.zip` |

Each codebase was inspected for architecture, feature set, data formats, security posture, licensing, and performance characteristics.

## 2. Reference project summaries

### 2.1 Roblox Account Manager v4 (niccsprojects)

- **Stack:** Rust, Tauri 2, React 19, TypeScript, Tailwind CSS 4, Vite. Roughly 54k tracked source lines.
- **Architecture:** A single Tauri crate (`src-tauri/src`) mixes persistence (`data/`), Roblox HTTP calls (`api/`), platform-specific launching and process tracking (`platform/windows`, `platform/macos`), OS integration, an embedded local HTTP API (`api/server`, Axum), a WebSocket "Nexus" remote-control channel, a JavaScript scripting engine, botting/auto-rejoin, scheduler, and 40+ Tauri commands. The frontend holds most application state in one 2.8k-line `store.tsx` and several large dialog components (up to 3.9k lines).
- **Notable strengths:**
  - Encrypted account vault with Argon2 + XSalsa20-Poly1305 envelope and atomic backup of prior vault files.
  - Cookie validation with retry/backoff and a fallback endpoint.
  - CSRF-aware authenticated requests for auth tickets and private server link resolution.
  - Separate typed modules for Roblox users, games, avatars, presence, private links, and thumbnails.
  - Flexible legacy account JSON deserialization (PascalCase fields, nullable strings, C# timestamps).
  - Server-side account import that deduplicates by `UserID` and reports added/replaced/skipped counts.
  - Localization scaffolding (Crowdin, `react-i18next`), theme editor, and an existing test suite for the account store.
- **Weaknesses and risks:**
  - **Secret-handling gaps:** password hashes and device-derived keys are passed as raw byte vectors without zeroization; on non-Windows platforms, clearing the user password falls back to a key derived from `HOSTNAME` and OS user name, which gives a false sense of at-rest protection.
  - **Error leakage:** several errors embed raw response bodies (cookie validation includes a 200-character body preview; authenticated requests include full bodies), which can expose account details in error strings or logs.
  - **Large attack surface:** `tauri.conf.json` sets `csp: null`, the optional local HTTP server and Nexus WebSocket expose account actions, and the script manager executes JavaScript with Rust command access. Botting, multi-instance bypass, isolation, and hardware-fingerprint rotation features conflict with platform-safeguard expectations.
  - **Platform coverage:** launching and process tracking are Windows/macOS only; Linux has no launcher integration.
  - **Maintainability:** monolithic state store, `include!`-based command modules, very large dialog components, and heavy dependencies (`axum`, `tokio-tungstenite`, `sodiumoxide`, plugins for updater/global shortcuts/autostart).
  - **Dependency choices:** `sodiumoxide` 0.2 is legacy; `csp: null` disables WebView hardening.
- **License:** GNU GPL v3 (`LICENSE`). Attribution: original concept by ic3w0lf22, continued by niccdevs.

### 2.2 Roblox Account Manager (ic3w0lf22, legacy C#)

- **Stack:** C#/.NET Framework WinForms, RestSharp, Newtonsoft.Json, Sodium (libsodium), Microsoft ProtectedData (DPAPI), ObjectListView. Windows-only.
- **Architecture:** A WinForms main form (`AccountManager.cs`, 2k+ lines) directly owns UI state, account CRUD, web server endpoints, browser automation, process watching, and file persistence. Accounts live in `AccountData.json` as a PascalCase JSON array; optional password encryption wraps the JSON with a RAM header + 16-byte salt + 24-byte nonce + secretbox ciphertext (Argon2i moderate). Without a password, files are either plaintext or DPAPI-encrypted with a hard-coded entropy constant.
- **Strengths:**
  - Simple, well-understood legacy account schema (`Valid`, `SecurityToken`, `Username`, `LastUse`, `Alias`, `Description`, `Password`, `Group`, `UserID`, `Fields`, `LastAttemptedRefresh`, `BrowserTrackerID`).
  - Straightforward account grouping, aliasing, descriptions, custom fields, and per-account saved place/job IDs.
  - Game search, server list, favorites, recent games, and context actions.
- **Weaknesses and risks:**
  - **Plaintext-by-default credentials** on disk and DPAPI machine/user binding only on Windows.
  - **In-process local web server** exposes account cookies and actions with weak defaults; `DevMode` unlocks high-risk links.
  - **UI thread coupling** and blocking HTTP calls on UI handlers hurt responsiveness.
  - Password hash retained as a protected blob and re-used for re-encryption; errors surface in message boxes with raw exception text.
  - Obsolete patterns (`.NET Framework`, `packages.config`, hard-coded GitHub raw regex updates).
- **License:** GNU GPL v3 (`LICENSE`).

### 2.3 Evanovar Roblox Account Manager (Python)

- **Stack:** Python 3.15, PySide6 (Qt), Selenium, psutil, pycryptodome, requests, websockets. Roughly 41k tracked lines, including a 10k-line `utils/ui.py` monolith.
- **Architecture:** Python desktop app with feature modules under `src/features`, Qt UI generated/owned in one large UI module, a test suite with unit and UI tests, and Windows-specific automation (WMI machine IDs, window grid, registry, Selenium Chrome profile control, auto-rejoin, WebSocket server).
- **Strengths:**
  - Encrypted account storage using AES-256-GCM with PBKDF2-derived keys and optional hardware-bound identifiers.
  - Strong unit test coverage around encryption, atomic I/O, backups, account import/export, launch URLs, private servers, presence, and cookie validation.
  - Atomic file writes and corrupt-file quarantine behavior.
  - Windows process monitoring with psutil and window management.
- **Weaknesses and risks:**
  - **Platform lock-in:** Windows-only via pywin32/WMI/registry; cannot run natively on Linux.
  - **Resource footprint:** PySide6 + Selenium + Chromium automation is heavy in memory and startup time.
  - **Large monolithic UI module** and duplicated UI patterns hinder maintainability.
  - Hardware-derived encryption keys come from machine identifiers, which are readable by any local process on the same machine.
  - WebSocket control channel adds remote-control risk.
- **License:** GNU GPL v3 (`LICENSE`).

## 3. Feature inventory and decisions

| Feature | Reference coverage | AltHive decision |
| --- | --- | --- |
| Account list, add, edit, remove | All three | **Reimplemented** in Rust core + React UI with strict validation. |
| Account groups / organization | All three | **Improved:** validated group names, search, and group filtering in the accounts view. |
| Secure local credential storage | v4 encrypted vault, legacy encrypted/DPAPI, Evanovar AES-GCM | **Reimplemented:** Argon2id + AES-256-GCM envelope with authenticated headers, zeroized keys, atomic writes + `.bak` recovery. Password is mandatory to unlock; no device-identifier pseudo-secrets. |
| Account session validation | All three | **Improved:** bounded retry/backoff, redacted errors, explicit `Valid` / `Expired` / `Unchecked` health states. |
| Account health indicators | v4 stale-day dots, Evanovar presence | **Retained/improved:** local health and staleness indicators; presence lookup is implemented in the core client but not yet surfaced in the UI. |
| Account import | Legacy `AccountData.json`, v4 imports | **Retained/improved:** import AltHive backups and legacy plaintext `AccountData.json`, tolerate nullable fields and C# timestamps, deduplicate by user ID with a summary. |
| Backup / restore | v4 `.bak`, Evanovar encrypted backups | **Improved:** encrypted backup export (Argon2id + AES-GCM), restore with merge/replace modes, automatic vault `.bak` rotation. |
| Game search and browsing | Legacy/v4/Evanovar search APIs | **Reimplemented:** Roblox search API with tolerant parsing, favorites, and recent games persisted locally. |
| Server list browsing | v4/legacy public & VIP servers | **Reimplemented:** public server list with pagination and direct join; no region probing feature. |
| Favorites and recent activity | All three | **Retained:** local `library.json` store with bounded recent history. |
| Supported client launching | All three (Windows/macOS) | **Reimplemented for Linux first:** build `roblox-player:` URIs and launch through a detected runner (`sober`, `vinegar`, `xdg-open`) or a user-configured command. Cross-platform capability reporting with graceful degradation. |
| Running-client monitoring | Legacy/v4/Evanovar | **Reimplemented:** `/proc` scanning on Linux with CPU/memory metrics, launched-process tracking, and graceful empty results on unsupported platforms. |
| Client window management | Evanovar window grid/renamer, v4 arrange | **Scoped improvement:** optional `wmctrl` integration for listing/focusing windows with capability detection; no automation that renames or injects into windows. |
| Application preferences | All three | **Retained:** validated JSON settings with atomic persistence. |
| Themes and accessibility | v4 theme editor, Evanovar themes | **Consolidated:** system/dark/light themes, amber accent palette, reduced-motion support, keyboard-accessible navigation and focus styles. |
| Localization | v4 (en/de), others English | **Retained:** lightweight typed dictionary for English and German with locale persistence. |
| Diagnostics | All three (v4 detailed diagnostics) | **Reimplemented:** capability report, environment summary, sanitized diagnostics export (no cookies or account identifiers). |
| Error reporting | Message boxes / logs | **Improved:** structured error codes in Rust, translated inline notices in the UI, and redacted error messages; no persistent log files or telemetry. |
| Multiple simultaneous clients | v4/legacy/Evanovar (safeguard workarounds) | **Removed:** not implemented; uses only documented launch behavior. |
| Botting / auto-rejoin / AFK | v4/Evanovar | **Removed:** facilitates artificial engagement. |
| Built-in browser automation / quick login | v4/legacy/Evanovar | **Removed:** unnecessary Selenium/WebView automation and credential exposure. |
| Local HTTP API / WebSocket remote control | v4/legacy/Evanovar | **Removed:** expands attack surface and remote-control risk. |
| Script manager / JavaScript scripting | v4 | **Removed:** arbitrary script execution and command bridging is high risk. |
| Client settings patching / FPS unlock | v4/legacy | **Replaced:** FPS unlocking and non-allowlisted patches removed; opt-in low-end mode (Windows, v0.12.2) sets only Fast Flags from Roblox's public allowlist in Roblox's own settings file. |
| Isolation / hardware ID rotation / version manager | v4 (Windows) | **Removed:** platform-specific safeguard bypass features and out of scope for Linux-first release. |
| Updater / autostart / tray | v4 | **Deferred:** no silent updater or background services; updates remain manual. |
| Legacy encrypted RAM vault import | v4 | **Deferred:** documented limitation; plaintext legacy import and AltHive encrypted backups are supported. |

## 4. License review

- All three reference projects are licensed under **GNU GPL v3**.
- AltHive is an original implementation under **GPL-3.0-or-later**, preserving compatibility with the reference ecosystem.
- No source files from the reference projects are copied into AltHive. Reference behavior, API endpoints, and the public legacy JSON schema were studied for interoperability; attribution is recorded in `README.md` and `NOTICE`.
- The legacy account schema and Roblox public API endpoints are functional interfaces, not copyrightable expression; AltHive's parsing and networking code is independently written.
- Third-party Rust and JavaScript dependencies are selected from permissively licensed, actively maintained crates/packages (MIT/Apache-2.0/BSD), compatible with GPL-3.0.

## 5. Architectural assessment and decisions

- **Why v4 as foundation:** v4 confirms the Rust + Tauri 2 + React + TypeScript stack is workable and provides a useful reference for Roblox endpoints, CSRF flow, and legacy JSON compatibility. Its monolithic state, Windows-only platform code, and high-risk features are not carried over.
- **Core-first architecture:** All business logic lives in `crates/althive-core`, a pure Rust library with no Tauri/GTK dependency. This keeps the core independently testable, cross-platform, and reusable by the thin Tauri shell and any future CLI.
- **Thin desktop shell:** `src-tauri` owns window lifecycle and command registration only; commands delegate to core services and never log secrets.
- **Frontend separation:** React owns presentation and view-local state; data access goes through a small typed API module. Large lists use mime-safe virtualization techniques (`content-visibility`, memoized rows, deferred filtering) without heavyweight dependencies.
- **Persistence:** Versioned JSON envelopes plus atomic writes (temp file + rename) and `.bak` rotation. Vault secrets are never returned in account summaries sent to the UI.
- **Security model:**
  - Argon2id (19 MiB, t=2, p=1 defaults, tunable in envelope) + AES-256-GCM (unique 96-bit nonce per write) with header authenticated as AAD.
  - Vault keys are zeroized on lock/drop; wrong passwords fail via AEAD tag.
  - File permissions `0600` for vault, backups, and settings where supported.
  - Errors never embed cookies, request headers, or response bodies.
  - Tauri CSP restricts content to self; capabilities limited to core window and dialog open.
- **Performance targets:** Startup avoids eager network calls; account list IPC sends summaries; process scanning parses `/proc` directly without external processes; network client reuses connection pools and bounded retries; frontend bundle avoids icon libraries and i18n frameworks.
- **Known environment constraint:** This environment lacks GTK/WebKit development headers required to compile the Tauri shell natively. The core library and frontend are fully built, linted, and tested here; Tauri shell validation is documented as blocked unless headers become available.

## 6. Prioritized implementation roadmap

1. **Milestone 1 — Documentation and repository hygiene:** audit, roadmap, `.gitignore`, license, notice.
2. **Milestone 2 — Core domain and storage:** account model, validation, legacy compatibility parsing, atomic I/O, Argon2id + AES-GCM vault, backup/restore.
3. **Milestone 3 — Roblox services:** HTTP client with retries/redaction, cookie validation and auth tickets, game search/details, servers, presence, private server links, launch URI builder and runner detection.
4. **Milestone 4 — Local platform services:** Linux process monitoring, window manager integration, settings/favorites/recent store, diagnostics.
5. **Milestone 5 — Frontend workspace:** layout/navigation, dashboard, accounts, games/servers, running clients, backup/restore, settings, diagnostics; themes, i18n, accessibility, tests.
6. **Milestone 6 — Tauri shell:** minimal commands and capabilities, dialog integration, build configuration.
7. **Milestone 7 — Verification and optimization:** unit/integration tests, clippy, fmt, typecheck, lint, frontend tests/build, release benchmarks, dependency audit, documentation of limitations.
