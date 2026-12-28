# Development Status

Last updated: 2026-12-27

## Current status

AltHive implementation is complete for the planned scope: pure-Rust core, React/TypeScript/Tailwind workspace UI, and thin Tauri 2 shell with typed commands and minimal permissions. All core and frontend checks pass. Native compilation and runtime smoke testing of the Tauri shell remain blocked by missing Linux system development libraries in this environment (no sudo available).

The frontend has been redesigned for simplicity: a warm cream/terracotta palette (dark espresso/peach in dark mode), larger friendly controls, plain-language English and German copy, a card-based account list, a simple navigation split between main actions and "More", and collapsible technical details for advanced options.

## Completed milestones

1. **M1 — Audit and repository hygiene:** Extracted all three reference archives, compared architecture/features/security, wrote `docs/AUDIT.md`, added `LICENSE` (GPL-3.0-or-later), `NOTICE`, and `.gitignore`.
2. **M2 — Core domain and storage:** Account model and strict validation, legacy PascalCase/nullable/C# timestamp parsing, atomic private file writes with `.bak` rotation, Argon2id + AES-256-GCM vault with recovery, encrypted backup export/import.
3. **M3 — Roblox services:** Rustls HTTP client with bounded retries and `Retry-After` cap, CSRF handling, cookie validation, auth tickets, game search/details, servers, presence, private-link resolution, launch URI construction, and detached runner detection.
4. **M4 — Local platform services:** Linux `/proc` process monitoring with CPU/memory, optional `wmctrl` window list/focus, validated settings store, favorites/recent game library, sanitized diagnostics export.
5. **M5 — Frontend workspace:** Seven views (Dashboard, Accounts, Games and servers, Running clients, Backup and restore, Settings, Diagnostics), lock/create vault flow, shared accessible modals/components, en/de localization, dark/light/system themes, reduced motion, safe-delete confirmations, and keyboard-accessible navigation.
6. **M6 — Tauri shell:** Shared app state, 27 IPC commands, strict CSP, dialog-only capability permissions, window configuration, generated amber/hive icons, and Tauri CLI script.
7. **M7 — Verification and optimization:** Full Rust/frontend test and lint pass, release benchmark example, dependency/license inventory, documentation, and atomic commits.
8. **M8 — Saved places and releases:** Place IDs entered in the launch dialog are saved (up to 20) with game name and icon as data URLs; GitHub Actions workflow builds Windows `.exe` and Linux packages on version tags.
9. **M9 — Simple, friendly UI:** Warm soothing theme, navigation grouped into Home/My accounts/Play games/Open games/Save a copy/Settings/Help and info, home screen with large action buttons, account cards, plain-language dialogs, and plain en/de copy across every view with advanced fields under "More options" / "More details".
10. **M10 — Continuous integration:** GitHub Actions `CI` workflow runs frontend typecheck, lint, tests, and build plus Rust format, core clippy/tests, and the Tauri shell check on pushes to `main` and pull requests.
11. **M11 — Multiple instances on Windows:** `althive-core::instance` reserves `ROBLOX_singletonMutex` and `ROBLOX_singletonEvent` as mutexes and locks `RobloxCookies.dat` while AltHive is open. Current Roblox clients use the event to close the running client; a mutex with that name blocks the event, so clients run side by side (v0.12.1 fix). Enabled by `Settings -> Run several Roblox games at once`; the Tauri shell takes or releases the lock when settings change and before a launch. Non-Windows platforms return an unsupported error.

12. **M12 — Low-end graphics mode (Windows):** `althive-core::client_settings` writes Fast Flags from Roblox's public allowlist into Roblox's `ClientAppSettings.json` files (the shared `%LOCALAPPDATA%\Roblox\ClientSettings` file and each installed client version folder). Existing user flags are merged and kept; turning the option off removes only the flags AltHive added. Enabled by `Settings -> Low-end mode: reduce Roblox graphics`; the Tauri shell applies the flags on save, at startup, and best-effort before each launch. Non-Windows platforms return an unsupported error.

## Architectural decisions

- **Core-first:** All business logic and tests live in `crates/althive-core` with no Tauri dependency; `src-tauri` only adapts commands and state; React owns presentation and view-local state.
- **Vault security:** Argon2id (19 MiB, t=2, p=1 default) + AES-256-GCM with authenticated headers, unique nonces, zeroized keys/passwords, atomic `0600` writes, and `.bak` recovery. Vault serialization borrows accounts instead of cloning secrets.
- **Errors:** `CoreError` serializes as `{code, message}` with stable codes and sanitized messages; no cookies, headers, or response bodies are exposed.
- **Imports:** Encrypted AltHive backups, plaintext object exports, and legacy top-level `AccountData.json` arrays; merge uses a user-ID index to avoid quadratic scans. Legacy RAM-encrypted files are detected and rejected with an explicit error.
- **Launching:** `roblox-player:1+...` URI construction with URL-encoded launcher parameters; detached process spawn without a shell; runner detection prefers a configured executable, then Linux `sober`/`vinegar`/`xdg-open`.
- **IPC hygiene:** Blocking filesystem/crypto/process work runs on blocking threads; async network work uses shared `reqwest`/Rustls client; frontend calls all commands through a typed bridge with normalized errors.
- **No hidden services:** No telemetry, local HTTP server, WebSocket, updater, or background daemon.

## Verified checks (2026-12-27)

| Check | Command | Result |
| --- | --- | --- |
| Rust format | `cargo fmt --all -- --check` | Pass |
| Rust lint | `cargo clippy -p althive-core --all-targets -- -D warnings` | Pass |
| Rust tests | `cargo test -p althive-core` (CI) | 72 passed on Linux, 66 passed on Windows, 0 failed |
| TypeScript | `npm run typecheck` | Pass |
| ESLint | `npm run lint` | Pass |
| Frontend tests | `npm test` | 29 passed across 3 files |
| Frontend production build | `npm run build` | Pass |
| npm vulnerability audit | `npm audit --audit-level=high` | 0 vulnerabilities |
| Tauri CLI config inspection | `npm run tauri -- info` | Config parsed; CSP/devUrl/framework detected |
| Tauri shell Rust logic type-check | Temporary stub harness compiling `state.rs`/`commands.rs` against `althive-core` | Pass (not a substitute for full Tauri compilation) |

Frontend build outputs after the M9 UI redesign: JS 314.98 kB (91.72 kB gzip), CSS 32.85 kB (7.25 kB gzip). Frontend typecheck, lint, 28 tests, and build were re-run on 2026-12-27 after the final M9 commit. The GitHub Actions `CI` run on `a5838b1` passed both jobs: frontend checks and build, plus `cargo fmt --all -- --check`, core clippy/tests, and `cargo check -p althive`.

### Native shell blocker

`cargo check -p althive` fails before compiling application code because system development libraries are absent:

- Missing pkg-config modules: `webkit2gtk-4.1`, `gtk+-3.0`, `libsoup-3.0`, `dbus-1` (build stops at `libdbus-sys v0.2.7`).
- No sudo is available in this environment, so system packages cannot be installed.
- As a result, the Tauri shell binary and bundles have not been compiled or smoke-tested here; Tauri proc-macros and runtime behavior remain unverified until built on a machine with the prerequisites.

## Performance measurements

Environment: Intel Core i7-14650HX (Linux 7.0.0-48-generic x86_64), Node 26.13.0, Rust 1.100.1, release build, offline. Reproduce with `cargo run --release -p althive-core --example benchmark`. Values are median of repeated iterations (single run for fixed import), milliseconds:

| Operation | Median | Min |
| --- | ---: | ---: |
| Vault create (Argon2id + write) | 26.74 ms | 26.44 ms |
| Vault unlock, 1,000 accounts | 30.26 ms | 29.16 ms |
| Vault import 1,000 accounts (replace) | 3.42 ms | 3.42 ms |
| Vault summaries, 5,000 accounts | 0.76 ms | 0.73 ms |
| Merge 1,000 accounts into 5,000 (update + encrypt/save) | 13.64 ms | 13.62 ms |
| Encrypted backup export, 1,000 accounts | 29.83 ms | 29.34 ms |
| Encrypted backup import, 1,000 accounts | 35.76 ms | 29.99 ms |
| Legacy plaintext JSON import, 1,000 accounts | 2.50 ms | 2.41 ms |
| Linux `/proc` process scan (live system) | 4.71 ms | 4.30 ms |
| Launch URI build, 1,000 calls | 0.86 ms | 0.83 ms |
| Parse 100 `wmctrl` rows, 100 iterations | 0.034 ms | 0.033 ms |

Notes: Argon2id dominates vault create/unlock and backup operations (~27–30 ms per derivation), which is intentional memory-hard protection. Release benchmark example compilation from clean dependencies took 30.2 s. Process-scan time varies with the number of live `/proc` entries. The merge benchmark includes full encryption, fsync, and backup rotation.

Optimizations applied during M7: vault save/encrypted export now serialize borrowed account slices instead of cloning secrets; merge import uses a `HashMap` user-ID index instead of repeated linear scans; Tailwind source scanning is restricted to `index.html` and `src/**/*.{ts,tsx}` so docs and fixtures do not add unused CSS.

## Dependency and license audit

- **Rust (Linux target, `cargo metadata --filter-platform x86_64-unknown-linux-gnu`):** 344 packages, no missing license fields. All third-party licenses are permissive or weak-copyleft compatible with GPL-3.0 (MIT, Apache-2.0, BSD, ISC, Unicode-3.0, MPL-2.0, Zlib, Unlicense, CC0, CDLA-Permissive-2.0); workspace packages are GPL-3.0-or-later.
- **npm (`package-lock.json`):** 290 installed packages, no missing license fields (MIT, Apache-2.0, ISC, BSD, MPL-2.0, 0BSD, CC-BY-4.0, BlueOak-1.0.0). `npm audit --audit-level=high` reported 0 vulnerabilities.
- **Reference projects:** All three archives are GPL-3.0; no reference source code was copied. Attribution is recorded in `NOTICE` and README.
- `cargo-audit`/`cargo-deny` were not installed, so a RustSec advisory scan was not run.

## Recent commits

- `2f2042c` docs(audit): document reference source audit and roadmap
- `75819dc` feat(vault): add encrypted vault, recovery, and backup import/export
- `5201653` feat(roblox): add API client, validation, games, servers, presence, and private links
- `fd8acac` feat(launch): build Roblox launch URIs and detect Linux launchers
- `4af1b24` feat(platform): add process monitoring, windows, settings, library, and diagnostics
- `66deb69` feat(frontend): add typed Tauri bridge and UI helpers
- `0855cb9` feat(accounts): add vault, dashboard, account, and backup views
- `32eef88` feat(workspace): add game discovery, clients, settings, and diagnostics views
- `0691328` feat(app): wire workspace state, navigation, and launch flows
- `163f703` test(app): cover vault access and workspace interactions
- `2c27906`..`6868b98` Tauri shell scaffold, config, icons, commands/state, and frontend contract fixes
- `57027d9`..`61efcc7` vault/import optimizations, reproducible benchmark example, Tauri CLI script, audit alignment, and project documentation
- `ef7a992`..`429d511` Tailwind source scanning optimization and documentation update
- `189f0ce`..`b24129c` documentation updates for saved places and release downloads
- `2752ff8` style(theme): use warm soothing colors and friendlier controls
- `d16ecd5` feat(home): simplify navigation, home screen, and vault wording
- `a8d7557` feat(accounts): use friendly account cards and plain-language dialogs
- `026c7f6` feat(views): simplify remaining views with friendly cards and plain wording
- `0c638e6` docs(development): record simplified UI milestone and current checks
- `a5838b1` ci(build): validate frontend and Rust checks on pushes and pull requests
- `22fb73a`..`1cfadd3` v0.12.1 multi-instance fix and release notes
- `a9224b7`..`0c9df43` v0.12.2 low-end graphics mode, version bump, and release notes

## Remaining issues and limitations

1. **Native shell unbuilt in this environment:** see blocker above. First action on a machine with Tauri prerequisites: `cargo check -p althive`, then `npm run tauri build` and a desktop smoke test.
2. **No end-to-end desktop runtime test:** frontend tests run in jsdom with a mocked bridge; WebKit rendering, native dialogs, CSP enforcement, and process/memory footprint of the packaged app are unmeasured.
3. **Live Roblox APIs not exercised:** cookie validation, auth tickets, game search, servers, presence, and private links are verified against the local mock server using synthetic accounts. Real endpoint behavior may change over time.
4. **Platform coverage:** Linux process monitoring and `wmctrl` window management are implemented; macOS/Windows launcher candidates exist behind `cfg` but are untested, and process monitoring returns empty results there.
5. **Legacy encrypted imports unsupported:** RAM-encrypted legacy files are detected and rejected; plaintext legacy `AccountData.json` and AltHive encrypted backups are supported.
6. **Presence not surfaced in UI:** `RobloxClient::get_presence` exists and is tested in core, but no view displays presence or online status.
7. **No persistent log store:** user-facing errors use inline notices and toasts only; there is no log file or ring buffer.
8. **Rust advisory scanning:** not run because `cargo-audit` is unavailable; add to CI when practical.
9. **Bundle configuration:** Tauri `bundle.targets` is `"all"`; only Linux is prioritized, and installer/package generation has not been validated.
10. **Low-end mode untested against a real Roblox client:** the flag list matches Roblox's public allowlist and the JSON merge/remove logic has unit tests, but the real effect on memory use and GPU temperature was not measured in this environment. The in-game FPS cap cannot be set by AltHive because Roblox ignores non-allowlisted FPS flags.

## Recommended next steps

1. Install Tauri Linux prerequisites, run `cargo check -p althive`, fix any macro/runtime issues, and smoke-test `npm run tauri dev` (create/unlock vault, add account against a mock or test endpoint, launch flow, dialogs, process/window views).
2. Extend CI with `cargo audit`/`npm audit` security scanning and run the release build for Windows and Linux on version tags.
3. Measure packaged startup time, idle RSS, and idle CPU on Linux; tune monitor polling if needed.
4. Optionally surface core presence data in the accounts/dashboard views and add keyboard shortcut hints if user testing shows a need.
5. Validate Windows/macOS runner detection and packaging only when those platforms are available for testing.
