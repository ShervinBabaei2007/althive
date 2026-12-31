# Development Status

Last updated: 2026-12-30

## Current status

AltHive v0.13.0 is complete: the UX, privacy, and sign-in milestone
(M13-M17; the planning notes are local and gitignored under
`product-notes/`) is implemented on top of the
pure-Rust core, React/TypeScript/Tailwind workspace UI, and thin Tauri 2
shell. All frontend and core checks pass, and for the first time the Rust
side was compiled and tested locally on the Windows development machine:
`cargo fmt`, `cargo clippy -p althive-core`, `cargo test -p althive-core`
(84 tests), and `cargo check -p althive` (the Tauri shell) all pass with
the GNU/MinGW toolchain.

The v0.13 release adds the no-login "Open in Roblox" path, a guided
add-account helper with "account key" naming, one shared three-step play
sheet, unified account status and actions, Play again, a Start here
onboarding card, a Safety and privacy page with auto-lock, the stronger
passphrase policy and Argon2id defaults, an explicit GitHub update check,
and simple mode. Honest privacy wording replaces absolute claims in
English and German.

## Completed milestones

1. **M1 — Audit and repository hygiene:** Extracted all three reference archives, compared architecture/features/security, wrote `docs/AUDIT.md`, added `LICENSE` (GPL-3.0-or-later), `NOTICE`, and `.gitignore`.
2. **M2 — Core domain and storage:** Account model and strict validation, legacy PascalCase/nullable/C# timestamp parsing, atomic private file writes with `.bak` rotation, Argon2id + AES-256-GCM vault with recovery, encrypted backup export/import.
3. **M3 — Roblox services:** Rustls HTTP client with bounded retries and `Retry-After` cap, CSRF handling, cookie validation, auth tickets, game search/details, servers, presence, private-link resolution, launch URI construction, and detached runner detection.
4. **M4 — Local platform services:** Linux `/proc` process monitoring with CPU/memory, optional `wmctrl` window list/focus, validated settings store, favorites/recent game library, sanitized diagnostics export.
5. **M5 — Frontend workspace:** Eight views (Dashboard, Accounts, Games and servers, Running clients, Backup and restore, Settings, Safety and privacy, Diagnostics), lock/create vault flow, shared accessible modals/components, en/de localization, dark/light/system themes, reduced motion, safe-delete confirmations, and keyboard-accessible navigation.
6. **M6 — Tauri shell:** Shared app state, typed IPC commands, strict CSP, dialog-only capability permissions, window configuration, generated amber/hive icons, and Tauri CLI script.
7. **M7 — Verification and optimization:** Full Rust/frontend test and lint pass, release benchmark example, dependency/license inventory, documentation, and atomic commits.
8. **M8 — Saved places and releases:** Place IDs entered in the launch dialog are saved (up to 20) with game name and icon as data URLs; GitHub Actions workflow builds Windows `.exe` and Linux packages on version tags.
9. **M9 — Simple, friendly UI:** Warm soothing theme, navigation grouped into main actions and "More", home screen with large action buttons, account cards, plain-language dialogs, and plain en/de copy across every view.
10. **M10 — Continuous integration:** GitHub Actions `CI` workflow runs frontend typecheck, lint, tests, and build plus Rust format, core clippy/tests, and the Tauri shell check on pushes to `main` and pull requests.
11. **M11 — Multiple instances on Windows:** `althive-core::instance` reserves the Roblox singleton mutex/event and locks `RobloxCookies.dat` while AltHive is open so clients run side by side (v0.12.1).
12. **M12 — Low-end graphics mode (Windows):** `althive-core::client_settings` writes Fast Flags from Roblox's public allowlist into Roblox's `ClientAppSettings.json` files (v0.12.2).
13. **M13 — Verification spikes (v0.13.0):** Dated results recorded in the local spike notes and summarized here: Windows `roblox://` deep link and `https://` fallback verified end-to-end with the installed Roblox app; lock-signal mechanism decided (portable `visibilitychange` best effort, exact sleep hooks deferred); KDF calibration measured (about 290-300 ms per derivation on the dev machine with the new defaults, GNU build); Roblox OAuth doc claims re-verified (13+ authorization requirement, identity-only scopes, no launch-ticket scope).
14. **M14 — Open in Roblox and honest copy (v0.13.0):** No-login launch path from Home, Games, and the play sheet using the validated deep link with the documented web fallback; `null` place opens the Roblox home. Absolute privacy claims replaced with honest wording in English and German.
15. **M15 — Guided helper, account key naming, simple mode (v0.13.0):** Two-choice add-account helper ("Open in Roblox" vs "Add for later with an account key") with four text steps, "Ask a grown-up" and "Why does AltHive need this?" panels, and one-click clipboard clearing after adding. The secret is named "Account key"; `.ROBLOSECURITY` stays discoverable under the details panel. Simple mode (on by default) hides group/notes in the add form, private-server options in the play sheet, and the raw diagnostics report. "Start here" onboarding card ticks itself from local non-secret state.
16. **M16 — Unified status and single play flow (v0.13.0):** One status line and one primary action per account card ("Ready to play", "Login expired", "Not checked yet"), a labeled "More" menu (edit, update account key, check login, remove), an "Update account key" dialog that re-verifies against Roblox, "Check all accounts" with a summary, one shared three-step play sheet (game, who, check) reused from Home/Accounts/Games, and one-click "Play again" backed by the last game and account identifiers.
17. **M17 — Safety page, auto-lock, policy, stronger KDF (v0.13.0):** Safety and privacy page reachable from the sidebar and the lock screen; idle auto-lock (off/5/15/30 minutes, default 15) plus optional lock on minimize/hide; short lockout after repeated wrong guesses; passphrase policy of 12 characters or four words with a local blocklist and strength meter (frontend mirrors the backend, which stays the source of truth); new-vault Argon2id defaults of 64 MiB / t=3 with a read-time work cap, a one-time "Make my vault stronger" upgrade prompt, and a passphrase change that re-encrypts with a new salt and keeps a recovery copy; backup policy, warnings, and legacy-import guidance.
18. **M18 — Windows client monitoring and friendly icons (v0.13.0):** The Open games page works on Windows: `althive-core::process` enumerates processes with the Toolhelp snapshot API and reads CPU (process times over wall time, the same semantics as the `/proc` path) and working-set memory (process status API); `althive-core::window` lists visible Roblox-related top-level windows with the window API and focuses them with the foreground-activation API (a simulated Alt press releases the foreground lock; an input-queue attach is the fallback). Verified end-to-end on the Windows dev machine against the installed Roblox client. Navigation icons were replaced with recognizable shapes (home, people, game controller, monitor, copy, gear, wrench), strokes were thickened, and each nav section received its own accent color for quick identification by children.

## Improvement notes pass (2026-12-30)

Implemented from `improvement/` (local, gitignored):

- `improvements.md` items 1-4: masked account-key fields with Show/Hide and Paste key, key state cleared after save, Clear clipboard in the update-key dialog, real `UNSUPPORTED` reasons with next steps, low-end graphics failure surfaces as a launch warning (`LaunchResult.warning`), plus regression tests; item 6 (presence) is still open.
- `improvements2.md` items 5, 6 and 7: rolling redacted activity log (100 entries, Help and info view), accent presets / compact density / large text / high contrast, in-app shortcuts (`Ctrl/Cmd+K`, `Ctrl/Cmd+F`, `Ctrl/Cmd+L`, `?`). Items 1-4, 8-12 are still open.
- `improvements3.md`: full palette pass: light/dark faint and accent contrast fixes, true amber dark accent, light accent fill vs text roles, `--control-line` for controls, stronger selection highlight, and one light palette resolved in JavaScript. Ratios checked with the WCAG formula; light white-on-amber is no longer used (dark ink on amber is 7.95:1).
- `improvements4.md` (offline recovery key, v2 envelope key slots) is not implemented yet.
- New auto clicker (Windows): global `Ctrl+Alt+C` hotkey, clicks the center of each visible Roblox window (or screen center) via `SendInput`-style mouse events without raising or focusing windows; settings for interval and target; off by default; runtime-only state.

Checks on 2026-12-30 (Windows dev machine): `cargo fmt --check` pass, `cargo clippy -p althive-core --all-targets -D warnings` pass, `cargo test -p althive-core` 96 passed, `cargo check -p althive` pass, `npm run typecheck` pass, `npm run lint` pass, `npm test` 55 passed, `npm run build` pass (JS 379.89 kB / 107.07 kB gzip, CSS 38.45 kB / 8.45 kB gzip). The auto clicker and hotkey were not exercised on a real desktop in this session.

## Feature completion pass (2026-12-30)

Implemented the remaining items in `improvement/improvements2.md`, `improvements3.md`, `improvements4.md`, and `improvements.md` (all work is uncommitted):

- Avatars: batched Roblox avatar headshots cached on disk (`avatar_cache`, 256 KiB per image, 32 MiB cap, PNG/JPEG checks), initials fallback, clear cache button, refresh every 10 minutes.
- Tags and safe custom fields: tags normalized and capped (8 tags, 24 chars), custom fields capped (12 fields) and rejecting cookie/key-like names or values; tag filter on My accounts.
- Bulk actions: selection mode, check selected, move group, add/remove tag, remove with a confirmation listing names.
- Import preview: guided preview with new vs. will-replace status, per-account checkboxes, recovery-code input, merge/replace, legacy file rejection.
- Automatic encrypted backups: choose a folder and keep count (1-50), backup after account changes, dated files, pruning, status and Back up now in Save a copy; files reuse the vault envelope so the vault passphrase, security slot, and recovery slot open them.
- Backup recovery slots: manual v2 backups add a recovery slot and show the recovery code after export; print view for recovery codes.
- Corrupt-vault recovery: unlock fails visibly with `VAULT_CORRUPT`; lock screen offers to restore `vault.bak` with the passphrase (broken file moved aside, not deleted) or open the data folder.
- Recovery-code hardening: typed code zeroized, tampered recovery-slot test, persistent Dashboard reminder when no recovery code exists.
- Tray: optional tray icon with Open AltHive / Lock vault now, close-to-tray, and start minimized.
- Languages: split dictionaries into `src/i18n/{en,de,es,pt,fr}.ts` with key and placeholder parity tests; Spanish, Portuguese, and French were machine-translated and need native review.
- Clipboard: optional clear-clipboard-after-saving-a-key setting.
- Skin/accessibility: checkbox and radio controls use `--control-line` with custom drawn indicators.
- Not done: Passkey/WebAuthn PRF vault slot (deferred).

Checks on 2026-12-30 (Windows dev machine): `cargo fmt --all -- --check` pass, `cargo clippy -p althive-core --all-targets -- -D warnings` pass, `cargo test -p althive-core` 132 passed, `cargo check -p althive` pass, `npm run typecheck` pass, `npm run lint` pass, `npm test -- --run` 63 passed across 4 files, `npm run build` pass. Not verified on a real desktop in this session: tray icon behavior, real avatar downloads, native folder/file dialogs, print dialog, automatic backup trigger on a real vault, and live Roblox launches.

## Architectural decisions

- **Core-first:** All business logic and tests live in `crates/althive-core` with no Tauri dependency; `src-tauri` only adapts commands and state; React owns presentation and view-local state.
- **Vault security:** Argon2id (new vaults: 64 MiB, t=3, p=1; legacy envelopes open within a work cap of `memory_kib * iterations <= 524_288`) + AES-256-GCM with authenticated headers, unique nonces, zeroized keys/passwords, atomic `0600` writes, and `.bak` recovery. Vault serialization borrows accounts instead of cloning secrets.
- **Errors:** `CoreError` serializes as `{code, message}` with stable codes and sanitized messages; no cookies, headers, or response bodies are exposed.
- **Imports:** Encrypted AltHive backups, plaintext object exports, and legacy top-level `AccountData.json` arrays; merge uses a user-ID index to avoid quadratic scans. Legacy RAM-encrypted files are detected and rejected with an explicit error.
- **Launching:** `roblox-player:1+...` URI construction with URL-encoded launcher parameters for account-key launches; `roblox://placeId=` deep links and `https://www.roblox.com` fallbacks for the no-login path; detached process spawn without a shell (`cmd /C start` on Windows, Sober/Vinegar/xdg-open on Linux).
- **IPC hygiene:** Blocking filesystem/crypto/process work runs on blocking threads; async network work uses shared `reqwest`/Rustls client; frontend calls all commands through a typed bridge with normalized errors.
- **No hidden services:** No telemetry, local HTTP server, WebSocket, or background daemon. The optional update check (Settings, on by default) queries the GitHub latest-release endpoint at start and nowhere else.
- **Simple mode scope cap:** Exactly three surfaces (add-account form, play sheet, raw diagnostics display); it is not a re-skin of the views.

## Verified checks (2026-12-28, Windows development machine)

Toolchain: Node v26.15.1, Rust 1.101.0 (stable-x86_64-pc-windows-gnu,
MinGW-W64 16.2.0), git 2.56.1.

| Check | Command | Result |
| --- | --- | --- |
| Rust format | `cargo fmt --all -- --check` | Pass |
| Rust lint | `cargo clippy -p althive-core --all-targets -- -D warnings` | Pass |
| Rust tests | `cargo test -p althive-core` | 88 passed, 0 failed |
| Tauri shell compile | `cargo check -p althive` | Pass (first local shell compile; previously CI-only) |
| TypeScript | `npm run typecheck` | Pass |
| ESLint | `npm run lint` | Pass |
| Frontend tests | `npm test` | 49 passed across 4 files |
| Frontend production build | `npm run build` | Pass |
| npm vulnerability audit | `npm audit --audit-level=high` | 0 vulnerabilities |

Frontend build outputs for v0.13.0: JS 362.34 kB (102.92 kB gzip), CSS
36.53 kB (7.92 kB gzip).

Windows client monitoring (M18), measured with the release benchmark
while a Roblox client was running and the machine was busy: the
process scan medians 22.4 ms (min 12.1 ms) and the window list 21.4 ms
(min 11.0 ms). Both run once per refresh cycle (default 2 s), so the
steady-state cost is small; the historical Linux `/proc` figure is
4.71 ms.

Notes:

- Windows client monitoring was verified end-to-end on 2026-12-28: a temporary
  scan example listed the installed `RobloxPlayerBeta.exe` (pid, ~9-88 % CPU
  while loading, working-set memory), listed its "Roblox" window, and
  `focus_window` succeeded on a control window (direct `SetForegroundWindow`
  is blocked by the foreground lock; a simulated Alt press releases it).
- The 0.13 core commits had never been compiled before 2026-12-28 (no Rust
  toolchain on the dev machine); local verification found and fixed a
  `concat!` misuse in the update check, an invalid format-string expression
  in a launch test, an unused test parameter, rustfmt drift, and two
  password-policy test fixtures that contradicted the 12-characters-or-four-
  words rule ("three word phrase" is 17 characters and acceptable on
  length; "banana12345" is 11 characters and below the minimum).
- Linux CI (fmt, clippy, core tests, shell check) runs on push; the GNU
  toolchain results above are host-specific and do not replace the CI run.

### Runtime smoke test

`npm run tauri dev` on Windows (2026-12-28): Pass. Vite started in about
0.5 s, the debug shell compiled and launched, and the "AltHive" main
window appeared and stayed responsive for about two minutes (about
41 MB working set) with no runtime errors in the log. The only warning
is the GNU ld `.rsrc merge failure: multiple non-default manifests`
notice from Tauri's generated manifest colliding with the MinGW default;
the app runs normally, and the release bundles are validated by CI.

## Performance measurements

Environment for v0.13 numbers: Intel Core i7-14650HX (Windows), Node
v26.15.1, Rust 1.101.0 x86_64-pc-windows-gnu, MinGW-W64 16.2.0, release
build. Reproduce with `cargo run --release -p althive-core --example
benchmark`. Median of repeated iterations (single run for fixed import),
milliseconds, with the new KDF defaults (64 MiB / t=3 / p=1):

| Operation | Median | Min |
| --- | ---: | ---: |
| Vault create (Argon2id + write) | 302.49 ms | 263.70 ms |
| Vault unlock, 1,000 accounts | 290.17 ms | 282.61 ms |
| Encrypted backup export, 1,000 accounts | 290.48 ms | 280.59 ms |
| Encrypted backup import, 1,000 accounts | 285.01 ms | 275.32 ms |
| Vault import 1,000 accounts (replace) | 15.63 ms | 15.63 ms |
| Merge 1,000 into 5,000 (update + encrypt/save) | 31.86 ms | 27.16 ms |
| Vault summaries, 5,000 accounts | 1.54 ms | 1.42 ms |
| Legacy plaintext JSON import, 1,000 accounts | 4.76 ms | 4.14 ms |
| Launch URI build, 1,000 calls | 1.07 ms | 1.05 ms |
| Parse 100 `wmctrl` rows, 100 iterations | 0.067 ms | 0.064 ms |

The historical Linux figure for the `/proc` process scan is 4.71 ms;
on Windows the M18 Toolhelp scan replaces the old always-empty result.

Historical context — previous KDF defaults (19 MiB / t=2) on Linux:
create 26.74 ms, unlock 30.26 ms, backup export 29.83 ms, backup import
35.76 ms. The new settings use about 5x the Argon2id work and land near
290-300 ms per derivation on this fast machine; the 250-500 ms target
applies to the slowest supported computer, so re-measure on low-end
hardware.

Optimizations applied during M7 (still in effect): vault save/encrypted
export serialize borrowed account slices; merge import uses a `HashMap`
user-ID index; Tailwind source scanning is restricted to `index.html` and
`src/**/*.{ts,tsx}`.

## Dependency and license audit

- **npm (`package-lock.json`):** `npm audit --audit-level=high` reports 0 vulnerabilities (2026-12-28).
- **Reference projects:** All three archives are GPL-3.0; no reference source code was copied. Attribution is recorded in `NOTICE` and README.
- `cargo-audit`/`cargo-deny` were not installed, so a RustSec advisory scan was not run.

## Recent commits

- v0.13.0: M13-M17 UX, privacy, and sign-in milestone (launch links, helper,
  play sheet, status/actions, safety page, auto-lock, passphrase policy,
  KDF defaults, update check, simple mode) plus the local-verification
  fixes described above. See `git log` for the atomic commits.
- `22fb73a`..`1cfadd3` v0.12.1 multi-instance fix and release notes
- `a9224b7`..`0c9df43` v0.12.2 low-end graphics mode, version bump, and release notes

## Latest pass — shortcuts, discoverability, and passphrase reset

- **Security-question passphrase reset:** vault envelopes moved to version 2 with a random data key and wrapped key slots (`passphrase`, optional `security`). Three bank-style questions (pool of eight) are chosen in Safety and privacy; answers are normalized, never stored, and derive an Argon2id key that unwraps the data key. The lock screen's **Forgot passphrase?** flow shows the three questions in random order, then sets a new passphrase. Version 1 vaults and backups still open and rewrite as version 2 on the next save. Core tests cover wrong answers, missing answers, tampered slots, wrong current passphrase, old passphrase rejection, and keeping questions valid across resets and passphrase changes.
- **Custom keyboard shortcuts:** `AppSettings.shortcuts` holds five bindings with defaults (`Mod+K`, `Mod+F`, `Mod+L`, `?`, global `Ctrl+Alt+C`). Rust validates and normalizes them (`shortcut.rs`); the auto clicker hotkey is re-registered through `RegisterHotKey` when saved. Settings has a **Keyboard Shortcuts** section with a press-keys recorder, conflict check, and reset-to-defaults.
- **Discoverability:** the auto clicker panel shows a three-step how-to with large key caps, the sidebar has a shortcut-help button with its key cap, the shortcut modal lists current bindings and links to Settings, and the command palette lists shortcut help and auto clicker settings. README and Safety copy were updated for security questions.
- **Bug fix (blank screen on `?`):** Rust serialized the global binding as `toggleAutoclicker` while the frontend read `toggleAutoClicker`, so the shortcut modal passed `undefined` to `KeyCombo` and React unmounted the app. The Rust field is now `toggle_auto_clicker` with serde `rename = "toggleAutoClicker"` and `alias = "toggleAutoclicker"` (a serialization test guards the key name); `parseCombo`, `comboKeycaps`, `KeyCombo`, and `ShortcutsModal` now tolerate missing bindings. Verified in the live WebView against an isolated test vault: pressing `?` opens the Keyboard shortcuts modal with all five bindings and no JavaScript errors.
- **Security questions onboarding and wrong-try recovery:** after a passphrase is created, the security-questions modal opens automatically; it reuses the passphrase just entered, so the user does not type it again. Unlocking a vault that has no questions yet shows the same modal, and it can be skipped with a warning. Three wrong passphrase attempts automatically open the recovery questions (shuffled, all three required). The modal is now a shared component (`src/components/SecurityQuestionsModal.tsx`) used by App and SafetyView; 61 frontend tests pass (new: create onboarding, unconfigured unlock prompt, auto recovery after three failures), JS 404.39 kB / 113.27 kB gzip. Not clicked through on the desktop with a real vault.
- **Not yet verified on the desktop:** real-window auto clicker toggle with a custom hotkey, the Security questions modal against a real vault, and the lock-screen recovery flow were not clicked through in the running app.

## Latest pass — recovery code, presence, click points, and clicker timer (2026-12-30)

- **Offline recovery code:** `crates/althive-core/src/recovery_key.rs` adds 160-bit Crockford base32 codes (grouped `XXXX-XXXX-...`, two-byte checksum, case/space/0-O/1-I-L tolerant). Vault envelopes (v2) gain an optional `keySlots.recovery` slot that wraps the data key with Argon2id over the code; the code is never stored. `Vault::create_with_recovery_code` returns the one-time code, `regenerate_recovery_code` replaces it with the current passphrase, and `reset_with_recovery_key` resets a forgotten passphrase. `create_vault` now returns `{accounts, recoveryCode}`; new `regenerate_recovery_code` and `reset_passphrase_with_recovery_key` commands are registered. The frontend shows `RecoveryKeyModal` (copy, save checkbox, Done/Skip) right after vault creation, then opens the security-questions onboarding modal. Safety and privacy has a Recovery code panel with status and Create/Make new code (`RecoveryKeySetupModal` asks the current passphrase). The lock screen RecoveryPanel switches between security questions and the recovery code when both exist. Existing v2 vaults without a recovery slot keep working and can create a code.
- **Presence:** new `get_presence` Tauri command wraps `RobloxClient::get_presence` (public, read-only) with deduplication. `src/usePresence.ts` fetches presence for the visible accounts and refreshes every 30 seconds; `PresenceBadge` (Offline / Online / In a game with location / In Studio) appears on account cards in My accounts and on Home's recent accounts. Failures keep the last known result.
- **Auto clicker click points:** `AutoClickerTarget` adds `roblox_windows_point` (percent of each window, 0-100) and `screen_point` (pixels, clamped to the primary screen). Settings store `autoclicker_point_x`, `autoclicker_point_y` (validated per target), and `autoclicker_duration_seconds` (0 or 1-3600). Settings UI adds the two target options, X/Y fields with target-specific labels and hints, and a Stop-after field.
- **Auto clicker timer and status pill:** `AutoClicker` stores a deadline on start, caps each sleep to the remaining time, and stops itself at the end; `AutoClickerStatus` adds `pointX`, `pointY`, `durationSeconds`, and `remainingMs`. App polls `get_autoclicker_status` every second while unlocked and shows a fixed top-right pill (amber dot, "Clicker on", seconds left, current hotkey key caps) whenever the clicker is running, including when toggled by the global hotkey.
- **Checks on 2026-12-30 (Windows dev machine):** `cargo fmt --all` pass, `cargo clippy -p althive-core --all-targets -- -D warnings` pass, `cargo test -p althive-core` 122 passed, `cargo check -p althive` pass, `npm run typecheck` pass, `npm run lint` pass, `npm test -- --run` 63 passed, `npm run build` pass (JS 421.28 kB / 117.03 kB gzip, CSS 42.38 kB / 9.06 kB gzip). Not exercised on the real desktop: the recovery-code reset against an existing vault, presence against the live Roblox API, click points on real windows, and the clicker auto-stop with real clicks.

## Latest pass — Home layout, notification bell, and server IDs (2026-12-30)

- **Settings centering:** the Settings form column now centers inside the main content area with `mx-auto w-full max-w-2xl`.
- **Simplified Home:** replaced the hero, three large action cards, metric cards, and five-row recent list with a compact welcome bar (Play a game and Add account), a three-item summary strip (accounts, online now, open games), and two columns: My accounts (up to four rows with presence and expired badges) and recent games with the last-played card. The My accounts panel shows a **View all** button when there are more than four accounts and opens My accounts.
- **Shared presence and disconnect bell:** `usePresence` now runs once in App and is passed to Home and My accounts, avoiding duplicate polling. It detects online-to-offline changes through `findDisconnectedAccounts` and adds a notice for the top-bar bell (`NotificationBell`), which shows unread count, account names, usernames, times, Mark all read, Clear, and Open My accounts. Notices clear on vault lock.
- **Visible server IDs:** the play sheet now shows **Have a game ID?** as an always-visible panel; the check step always shows **Server ID or private server** with Public server (optional Server ID) and Private server (link or code) choices, regardless of simple mode. Simple mode still hides optional notes fields and raw diagnostics; its hint text was updated.
- **Translations:** added English, German, Spanish, Portuguese, and French strings for the new keys with key and placeholder parity tests.
- **Checks on 2026-12-30 (Windows):** `npm run typecheck` pass, `npm run lint` pass, `npm test -- --run` 70 passed across 6 files, `npm run build` pass (JS 567.64 kB / 159.15 kB gzip, CSS 47.71 kB / 9.89 kB gzip). Not viewed on the real desktop: the redesigned Home, the Settings centering, the bell dropdown with a live disconnect, and the server ID panels in the running window.

## Latest pass — welcome guide, update prompts, and faster auto clicker (2026-12-30)

- **Welcome guide:** `OnboardingModal` is now a docked amber bar under the top bar (not a modal), with nine steps covering every page. Next and Back switch the workspace to the page each step explains. Each step shows an "On this page" label, a plain description, and a highlighted "Try this" tip. Re-open it from the question-mark button beside the bell.
- **Update prompts and update log:** the GitHub release body is fetched as cleaned release notes (capped at 4000 characters) and added to `UpdateCheck.releaseNotes`. "Get the update" now opens an `UpdateInstallModal` that shows the version change and notes before the download page opens. On a version change, `App` records `settings.lastSeenVersion` and shows a one-time `WhatsNewModal` with the release notes. `CHANGELOG.md` gained an Unreleased section, and `release.yml` reads the matching changelog section as the GitHub release body for future tags.
- **Auto clicker speed:** minimum and default interval is 1 ms (up to 1000 clicks per second), Windows timer resolution is raised to 1 ms while clicking, click points are cached for 250 ms, and clicks follow a fixed schedule. The Settings text and limit checks now say 1 to 5000 ms.
- **UI fixes:** the in-use account badge and presence text replace "Ready to play"; game icons use the Roblox icon endpoint with a letter fallback; settings panel spacing and side padding were aligned.
- **Checks on 2026-12-30 (Windows):** `cargo fmt --all` pass, `cargo clippy -p althive-core --all-targets -- -D warnings` pass, `cargo test -p althive-core` 138 passed, `cargo check -p althive` pass, `npm run typecheck` pass, `npm run lint` pass, `npm test -- --run` 73 passed across 6 files, `npm run build` pass. Not exercised on a real desktop in this session: the update pop-ups against a real GitHub release, the What's new dialog after a real install, and the real click rate of the auto clicker.

## Latest pass — readable notes, updates history, and v0.14.0 (2026-12-30)

- **Readable release notes:** `src/releaseNotes.ts` turns GitHub release notes into headings, bullet lists, and paragraphs; `UpdateModals` renders them as amber section labels, spaced bullets, bold lead-ins, and code spans, and both update dialogs are wider.
- **All updates page:** new "Updates" page below Safety and privacy (`src/views/UpdatesView.tsx`) reads the changelog bundled into the core crate (`update::CHANGELOG`, command `get_changelog`), lists every version with dates and your current version badge, and hides an empty Unreleased section. The bundled changelog (`include_str!`) is compiled into the binary, so the page is not live-reloaded after a changelog edit without a rebuild; nothing else is fetched.
- **Release:** version bumped to 0.14.0 (`Cargo.toml`, `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`), and the Unreleased notes moved into `## [0.14.0] - 2026-12-30`.
- **Checks on 2026-12-30 (Windows):** `npm run typecheck` pass, `npm run lint` pass, `npm test -- --run` 77 passed across 7 files, `npm run build` pass, `cargo fmt --all -- --check` pass, `cargo clippy -p althive-core --all-targets -- -D warnings` pass, `cargo test -p althive-core` 139 passed, `cargo check -p althive` pass. Not viewed in the live window: the Updates page and the reformatted update dialogs.

## Latest pass — uninstall data cleanup (v0.14.1, 2026-12-31)

- **Root cause:** Windows builds stored `vault.json`, `library.json`, and `activity.json` in `%LOCALAPPDATA%\AltHive`, the same folder Tauri installs `althive.exe` into. The v0.14.1 uninstaller hook should delete that folder, but the installed copy on the test machine was still v0.13.0 (registry and file version), whose uninstaller has no cleanup hook.
- **Data move:** Windows `data_dir` is now `%APPDATA%\AltHive` (same as settings), the cache is `%LOCALAPPDATA%\io.althive.desktop\cache`, and `AppPaths::migrate_legacy_windows_data` moves existing vault, backup, library, and activity files on first start. `ALTHIVE_DATA_DIR` portable installs skip the migration.
- **Uninstaller:** the NSIS `POSTUNINSTALL` hook sets the current-user shell context and removes both old and new data folders plus WebView data.
- **Checks (Windows dev machine):** `cargo fmt --all -- --check`, `cargo clippy -p althive-core --all-targets -- -D warnings`, `cargo test -p althive-core` (143 passed, 2 new path migration tests), `cargo check -p althive`, `npm run typecheck`, `npm run lint`, `npm test -- --run` (78 passed), and `npm run build` all pass. Not verified end to end: building and running the v0.14.1 NSIS installer and uninstaller; a fresh uninstall test is needed after the release.

## Remaining issues and limitations

1. **Linux runtime still untested:** CI builds the Linux target but no Linux desktop session exists in this environment; Sober/Vinegar launch, `wmctrl` windows, and the webview behavior need a Linux machine.
2. **No end-to-end desktop runtime test of the packaged app:** the dev-mode smoke test (if recorded above) covers compilation and startup only; native dialogs, CSP enforcement, and packaged footprint remain unmeasured.
3. **Live Roblox APIs not exercised:** cookie validation, auth tickets, game search, servers, presence, and private links are verified against the local mock server with synthetic accounts. The Windows deep link was verified with the real Roblox app, but no real account key was used for an account-key launch.
4. **Platform coverage:** Windows multi-instance, low-end mode, and (since M18) client/process/window monitoring are implemented with unit tests; the Windows monitoring path was verified end-to-end on the dev machine against the installed Roblox client. macOS process monitoring still returns empty results by design.
5. **Sleep/screen-lock detection is best effort:** `visibilitychange` covers minimize and most lock transitions; exact OS sleep hooks are deferred.
6. **Legacy encrypted imports unsupported:** RAM-encrypted legacy files are detected and rejected; plaintext legacy `AccountData.json` and AltHive encrypted backups are supported.
7. **Disconnect notices are in-memory:** presence is surfaced on account cards and Home, and disconnects appear in the bell, but notices reset on lock or restart and only cover accounts observed online during this session.
8. **No persistent log store:** user-facing errors use inline notices and toasts only.
9. **Rust advisory scanning:** not run because `cargo-audit` is unavailable; add to CI when practical.
10. **KDF target unverified on slow hardware:** the new defaults measure about 290-300 ms per derivation on a fast laptop CPU; confirm the 250-500 ms target on low-end machines.
11. **User testing pending:** the milestone plan asks for sessions with children aged 10-12 and adults using synthetic accounts; not yet scheduled.

## Recommended next steps

1. Push and let CI validate the Linux target, then run a Linux desktop smoke test (Sober/Vinegar launch, wmctrl, auto-lock behavior).
2. Tag v0.13.0 and confirm the release workflow produces Windows and Linux bundles; verify the installed app on both platforms.
3. Re-measure vault unlock on low-end hardware and adjust KDF defaults if the 250-500 ms target is missed.
4. Schedule the user-test sessions from the milestone plan; fix the top hesitation points.
5. Optionally surface core presence data in the accounts/dashboard views.