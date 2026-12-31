# Changelog

All notable changes to AltHive are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.14.2] - 2026-12-31

### Fixed

- **Uninstall now removes saved accounts on every version.** On Windows, AltHive stored its vault next to the installed program in `%LOCALAPPDATA%\AltHive`, so uninstalling an older version left the vault behind and a new install asked for the old passphrase. Data now lives in `%APPDATA%\AltHive`, apart from the program folder, and moves there on first start.
- The Windows uninstaller now removes data from both the new and old folders, plus the cache and WebView data, for the current user.

## [0.14.1] - 2026-12-31

### Added

- **One-time passphrase change without the old one.** A user with no security questions yet can set a new passphrase once from Safety and privacy without typing the old one. The security-question setup opens next and reuses the new passphrase. Later changes require the current passphrase.

### Changed

- Uninstalling on Windows, or removing the Linux .deb package, now deletes saved accounts, settings, cache, and WebView data so a new install starts at the password setup screen.

## [0.14.0] - 2026-12-30

### Added

- **All updates page.** A new "Updates" page below Safety and privacy shows every AltHive version and what changed, from the changelog bundled with the app, so it works offline. Your current version is marked.
- **Guided welcome guide.** A docked bar walks through every page (Home, My accounts, Play games, Open games, Save a copy, Settings, Safety and privacy, Help and info) and switches to that page on Next or Back. Re-open it from the question-mark button next to the bell.
- **Game icons.** Game results, favorites, recent games, and saved places show the real Roblox game icon, with a letter tile as a fallback.
- **Presence and disconnect bell.** Account cards show online, in a game, or in Studio. A bell in the top bar lists accounts that went offline while AltHive was open.
- **Offline recovery code, security questions, and passphrase reset.** New recovery codes and three security questions let a forgotten passphrase be reset on the lock screen. Recovery codes can be created again from Safety and privacy.
- **Faster auto clicker.** 1 ms minimum interval (up to 1000 clicks per second), 1 ms Windows timer resolution while running, cached click points, and a fixed click schedule. Click points can be a chosen spot in each Roblox window or a screen point, with an optional stop timer.
- **Avatar headshots and tags.** Account cards show cached Roblox headshots with initials as a fallback. Accounts can have tags and safe custom fields, with tag filters and bulk actions.
- **Import preview, automatic backups, tray, and languages.** Backups show a preview before importing, automatic encrypted backups run on account changes, the app can stay in the tray, and Spanish, Portuguese, and French interfaces were added.
- **Update prompts and update log.** Before AltHive opens a new version's download page, a pop-up shows the version change and its summary. After AltHive starts in a new version, a small "What's new" window shows the release summary once. Release notes now come from this file when a release is built.

### Changed

- The update and "What's new" dialogs now show release notes as headings and bullet lists, with real spacing, instead of raw markdown text.
- The auto clicker interval now accepts 1 to 5000 milliseconds (previously 20 to 5000), with 1 ms as the default for new installs.
- Settings panel spacing, the sidebar footer, and the Safety and privacy subtitle were aligned, and the welcome guide uses a stronger amber highlight with a separate "Try this" box.
- Account cards that are in use show a red "In use" badge and the game being played instead of "Ready to play" and last played.

### Fixed

- Accounts with active presence no longer show "Ready to play" at the same time.
- The active view and account list stay usable while the welcome guide is open.

## [0.13.0] - 2026-12-28

### Added

- **Open in Roblox, no account needed.** Home, Games, and the play sheet can open a game in the installed Roblox app (`roblox://placeId=` deep link) or the Roblox website (`roblox.com/games/start`, and the Roblox home for "Just want to play?"). AltHive never sees an account key on this path.
- **Guided add-account helper.** Adding an account now starts with a clear choice: "Open in Roblox" (no key needed) or "Add for later with an account key". The key flow shows four short steps, an "Ask a grown-up for help" panel, a "Why does AltHive need this?" panel, and a one-click "Clear clipboard" button afterwards. The secret is renamed "Account key" and is never shown again after saving.
- **One shared Play sheet.** Playing a game now uses one three-step flow (choose a game, choose who plays, confirm) from Home, My accounts, and Play games, replacing the separate picker and launch dialogs. Private-server options live under "More options".
- **Play again.** AltHive remembers the last game and account (identifiers only, never secrets) and replays it in one click from Home. Expired accounts show "Fix login to play again" instead.
- **Start here card.** Home shows three onboarding steps that tick themselves as you add an account, pick a game, and press Play.
- **Clearer account cards.** One status per card ("Ready to play", "Login expired", "Not checked yet") with one primary action each, a labeled "More" menu (edit, update account key, check login, remove), plain-text group and last-played lines, and an "Update account key" dialog that re-verifies the new key with Roblox before saving.
- **Safety and privacy page.** Reachable from the sidebar and from the lock screen ("Is this safe?"). It explains what stays on this computer, what is sent to Roblox, and what to do if the passphrase is forgotten, and it offers auto-lock (off, 5, 15, or 30 minutes), lock when minimized or hidden, and a passphrase change that re-encrypts the vault with a new salt and keeps a recovery copy.
- **Stronger passphrase policy.** New vaults and backups require at least 12 characters or four words, with a local common-password blocklist, a local strength meter, a show/hide toggle, and a short lockout after repeated wrong guesses. The backend stays the source of truth.
- **Stronger encryption defaults.** New vaults use Argon2id with 64 MiB and 3 passes. Reading an envelope applies a work cap, and a "Make my vault stronger" prompt appears once for vaults created with older settings.
- **Optional update check.** With one Settings switch (on by default), AltHive asks GitHub for the newest version at start and shows a banner with "Get the update" and "Skip this version". Nothing else is sent anywhere.
- **Simple mode.** On by default for new installs, it hides technical details: group and notes fields in the add-account form, private-server options in the play sheet, and the raw diagnostics report. Turn it off in Settings at any time.
- **Open games works on Windows.** The Open games page now lists running Roblox clients on Windows with live CPU and memory use, shows each client's Roblox windows, and brings a window to the front with one click (previously Windows showed an empty page). Process data comes from the Windows process snapshot API and memory/CPU from the process status API; window focus uses the documented foreground-activation API.
- **Friendlier, clearer icons.** Navigation icons are now easy-to-recognize shapes (home, people, game controller, monitor, copy, gear, wrench) with thicker strokes, and every section has its own accent color so children and new users can find pages quickly.

### Changed

- Honest privacy wording everywhere: the workspace says "Locked with your passphrase" instead of "Your accounts are safe", and the lock screen explains that anyone who knows the passphrase can open the vault.
- "Check all" is now "Check all accounts" and reports a summary such as "12 ready, 2 need a new login".
- Group and notes moved under "More options" in the add-account form; nicknames stay visible.
- Account cards show "Last played 24 days ago"-style text instead of a stale badge.

### Fixed

- Windows builds from source no longer fail with the GNU linker's "export ordinal too large" error when linking the Tauri library (tauri-apps/tauri#10843).

### Documentation

- Development status now records the dated verification results for launch links, lock signals, KDF calibration, and the Roblox OAuth doc re-check.

## [0.12.2] - 2026-12-28

### Added

- Windows low-end graphics mode (**Settings -> Low-end mode: reduce Roblox graphics**). It writes Fast Flags from Roblox's public allowlist into Roblox's `ClientAppSettings.json` files to lower graphics, memory use, and GPU heat.
- Low-end mode merges with existing user flags and removes only the flags AltHive added when turned off.

### Documentation

- README now covers Windows features, multi-instance mode, and low-end mode.

## [0.12.1] - 2026-12-28

### Fixed

- Launching a new account no longer closes or logs out the running Roblox window. AltHive now reserves both `ROBLOX_singletonMutex` and `ROBLOX_singletonEvent` while the multi-instance option is on.

## [0.12.0] - 2026-12-28

### Added

- Windows multi-instance option (**Settings -> Run several Roblox games at once**). AltHive holds the Roblox instance lock while open so several Roblox windows can run side by side.

## Earlier versions

See the [Releases](https://github.com/ShervinBabaei2007/althive/releases) page for `0.11.0` and `0.1.0`.
