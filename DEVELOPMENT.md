# Development Status

Last updated: 2026-12-28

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

## Remaining issues and limitations

1. **Linux runtime still untested:** CI builds the Linux target but no Linux desktop session exists in this environment; Sober/Vinegar launch, `wmctrl` windows, and the webview behavior need a Linux machine.
2. **No end-to-end desktop runtime test of the packaged app:** the dev-mode smoke test (if recorded above) covers compilation and startup only; native dialogs, CSP enforcement, and packaged footprint remain unmeasured.
3. **Live Roblox APIs not exercised:** cookie validation, auth tickets, game search, servers, presence, and private links are verified against the local mock server with synthetic accounts. The Windows deep link was verified with the real Roblox app, but no real account key was used for an account-key launch.
4. **Platform coverage:** Windows multi-instance, low-end mode, and (since M18) client/process/window monitoring are implemented with unit tests; the Windows monitoring path was verified end-to-end on the dev machine against the installed Roblox client. macOS process monitoring still returns empty results by design.
5. **Sleep/screen-lock detection is best effort:** `visibilitychange` covers minimize and most lock transitions; exact OS sleep hooks are deferred.
6. **Legacy encrypted imports unsupported:** RAM-encrypted legacy files are detected and rejected; plaintext legacy `AccountData.json` and AltHive encrypted backups are supported.
7. **Presence not surfaced in UI:** `RobloxClient::get_presence` exists and is tested in core, but no view displays presence or online status.
8. **No persistent log store:** user-facing errors use inline notices and toasts only.
9. **Rust advisory scanning:** not run because `cargo-audit` is unavailable; add to CI when practical.
10. **KDF target unverified on slow hardware:** the new defaults measure about 290-300 ms per derivation on a fast laptop CPU; confirm the 250-500 ms target on low-end machines.
11. **User testing pending:** the milestone plan asks for sessions with children aged 10-12 and adults using synthetic accounts; not yet scheduled.

## Recommended next steps

1. Push and let CI validate the Linux target, then run a Linux desktop smoke test (Sober/Vinegar launch, wmctrl, auto-lock behavior).
2. Tag v0.13.0 and confirm the release workflow produces Windows and Linux bundles; verify the installed app on both platforms.
3. Re-measure vault unlock on low-end hardware and adjust KDF defaults if the 250-500 ms target is missed.
4. Schedule the user-test sessions from the milestone plan; fix the top hesitation points.
5. Optionally surface core presence data in the accounts/dashboard views and add keyboard shortcut hints if user testing shows a need.