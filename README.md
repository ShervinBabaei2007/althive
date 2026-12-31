<p align="center">
  <img src="docs/banner.svg" width="100%" alt="AltHive — One hive for every Roblox alt.">
</p>

<p align="center">
  A local-first, open-source Roblox account manager for Windows and Linux, built with Rust, Tauri 2, React, and TypeScript.
</p>

<p align="center">
  <a href="https://github.com/ShervinBabaei2007/althive/actions/workflows/ci.yml"><img src="https://github.com/ShervinBabaei2007/althive/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/ShervinBabaei2007/althive/releases/latest"><img src="https://img.shields.io/github/v/release/ShervinBabaei2007/althive?label=release" alt="Latest release"></a>
  <a href="https://github.com/ShervinBabaei2007/althive/releases"><img src="https://img.shields.io/github/downloads/ShervinBabaei2007/althive/total?label=downloads" alt="Total downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/ShervinBabaei2007/althive" alt="GPL-3.0 license"></a>
</p>

<p align="center">
  <a href="https://github.com/ShervinBabaei2007/althive/releases/latest"><img src="https://img.shields.io/badge/Download_latest_release-2EA043?style=for-the-badge&logo=github&logoColor=white" alt="Download latest release"></a>
</p>

AltHive keeps every Roblox account you own in one encrypted vault on your computer. Check which logins still work, search Roblox games and public servers, launch a game with any saved account in two clicks, replay your last game, and watch or focus the Roblox windows that are already open. On Windows it can also run several Roblox windows at once and lower Roblox's graphics settings to save memory and heat.

It is useful for storage accounts, group accounts, trading alts, and any setup where you switch between several accounts often. You are welcome to edit the code and open pull requests if they improve the project.

AltHive intentionally does **not** include botting or auto-rejoin, script execution, remote-control servers, client patching outside Roblox's public Fast Flag allowlist, hidden telemetry, or credential logging.

## See it in use

*All screenshots use synthetic demo data. The vault stays locked with your passphrase until you unlock it.*

![AltHive lock screen](docs/screenshots/lock.png)

**Home** shows who is online, your four most recent accounts, recent games, and one-click **Play again**, with a **View all** button when you have more than four accounts.

![AltHive home](docs/screenshots/home.png)

**My accounts** shows one status and one main action per account, with Roblox headshots, presence, tags, and a labeled menu for editing, updating the account key, checking login, and removing.

![AltHive my accounts](docs/screenshots/accounts.png)

**Play games** searches Roblox, keeps favorite and recent games with real game icons, and starts a game with any saved account or with the signed-in Roblox app.

![AltHive play games](docs/screenshots/games.png)

**Open games** lists every running Roblox window with live CPU and memory use. One click brings a window to the front.

![AltHive open games](docs/screenshots/clients.png)

**Save a copy** exports a password-protected backup with a recovery code, previews imports per account, and can run automatic encrypted backups to a folder you choose.

![AltHive save a copy](docs/screenshots/backup.png)

**Settings** covers colors, language, accessibility options, launch behavior, shortcuts, the auto clicker, updates, and the security options.

![AltHive settings](docs/screenshots/settings.png)

**Safety and privacy** answers, in plain words, what stays on this computer, what AltHive sends anywhere, and how to recover a forgotten passphrase.

![AltHive safety and privacy](docs/screenshots/safety.png)

**Updates** shows every AltHive version and what changed, straight from the changelog bundled with the app, so it works offline.

![AltHive updates](docs/screenshots/updates.png)

## Quick start

1. **Download** the [latest release](https://github.com/ShervinBabaei2007/althive/releases/latest) for Windows or Linux.
2. **Create a vault** with a passphrase of at least 12 characters or four words. Save the one-time recovery code and set up three security questions so you can reset a forgotten passphrase later.
3. **Add an account.** Choose **Open in Roblox** to play with the account already signed in on this computer (no key needed), or **Add for later with an account key** and paste your `.ROBLOSECURITY` value.
4. **Play.** Press **Play** on any account, or use **Play again** to repeat your last game and account.

A short welcome guide walks through every page the first time. You can open it again from the question-mark button next to the bell.

## Install

### Windows

1. Open the [latest release](https://github.com/ShervinBabaei2007/althive/releases/latest).
2. Download `AltHive_<version>_x64-setup.exe`.
3. Run the installer and start AltHive.
4. Optional, in **Settings**: **Run several Roblox games at once** and **Low-end mode: reduce Roblox graphics**. Close all Roblox windows before you turn either on.

If Windows SmartScreen warns, run only builds from this repository's releases page.

### Linux

1. Open the [latest release](https://github.com/ShervinBabaei2007/althive/releases/latest).
2. Download `AltHive_<version>_amd64.deb` or `AltHive_<version>_amd64.AppImage`.
3. Install the `.deb` with your package manager, or make the AppImage executable and run it.

For launching Roblox on Linux, install [Sober](https://sober.vinegarhq.org/) or Vinegar. AltHive detects `sober`, `vinegar`, or `xdg-open` automatically, and you can set a custom launcher path in **Settings**.

### From source

Requirements: Rust 1.92 or newer, Node.js 22.12 or newer with npm, and on Linux the Tauri 2 libraries (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libdbus-1-dev`, `librsvg2-dev`, `patchelf`).

```bash
git clone https://github.com/ShervinBabaei2007/althive.git
cd althive
npm install
npm run tauri build      # packaged app
npm run tauri dev        # development with hot reload
```

## Features

### Accounts and vault

| Feature | Description | Where |
| :--- | :--- | :--- |
| Encrypted vault | Argon2id (64 MiB, 3 passes) plus AES-256-GCM, owner-only file permissions, atomic writes, `.bak` recovery, and key slots for passphrase, security-question, or recovery-code unlock | Created on first run |
| Passphrase reset | Answer three bank-style security questions or type your saved recovery code from the lock screen's **Forgot passphrase?** button, then set a new passphrase | Lock screen, Safety and privacy |
| Recovery code | A one-time offline code shown after vault creation and when you make a new one in Safety and privacy; works without security answers | Lock screen, Safety and privacy |
| Account organization | Aliases, groups, descriptions, tags with a tag filter, safe custom fields, avatars (cached with a clear button), bulk actions (check, move group, add/remove tag, remove), search, and group filter | My accounts |
| Session checks | Validates account keys against Roblox and reports Ready to play, Login expired, or Not checked yet | My accounts → Check all accounts |
| Presence and disconnect bell | Shows Offline, Online, In a game, or In Studio for each account, refreshed every 30 seconds; the bell in the top bar lists accounts that went offline during this session | My accounts, Home, top bar |
| Staleness hints | Shows when an account was last played and flags accounts untouched for 20+ days | My accounts |
| Auto-lock | Locks after 5, 15, or 30 idle minutes, or when minimized | Safety and privacy |
| Simple mode | On by default; hides optional notes fields and raw diagnostics until you turn it off | Settings |
| Updated key check | Updating an account key re-verifies it with Roblox before saving; an optional setting clears the clipboard afterwards | My accounts, Settings |

### Games and launching

| Feature | Description | Where |
| :--- | :--- | :--- |
| Games and servers | Search Roblox, browse and favorite public servers, play again on the last server while it still exists, join any public server by ID, or paste a private-server link or code | Play games, play sheet |
| Favorites and recents | Pin favorite games and servers; keeps a capped recent-games list | Play games |
| Play again | Remembers your last game and account (identifiers only) and replays it in one click | Home |
| Open in Roblox | Opens a game in the installed Roblox app or website with the signed-in account; no key needed | Home, Play games |
| Client launching | Launches through the Windows Roblox app, Sober, Vinegar, `xdg-open`, or a custom executable | Play games, My accounts |
| Open games | Lists running Roblox clients with live CPU and memory, lists their windows, and focuses one with one click (Windows and Linux) | Open games |
| Multiple instances | Holds the Roblox instance lock while AltHive is open so clients run side by side (Windows only) | Settings |
| Low-end mode | Writes Fast Flags from Roblox's public allowlist to lower graphics, memory, and GPU heat (Windows only) | Settings |

### Backup, safety, and tools

| Feature | Description | Where |
| :--- | :--- | :--- |
| Encrypted backups | Password-protected export with a recovery code and import preview with per-account selection and merge or replace; imports legacy `AccountData.json` | Save a copy |
| Automatic backups | Optional encrypted backups to a folder you choose, with a keep limit and a status panel | Save a copy, Settings |
| Corrupt-vault recovery | Restores the `.bak` copy with your passphrase while keeping the damaged file aside | Lock screen |
| Update check | Optional check for the newest version at start; shows what changed before opening the download page and a one-time "What's new" summary after an update | Settings, Updates |
| Updates history | Every version and its changes, bundled with the app so it works offline | Updates |
| Auto clicker | Toggle with the button or the global hotkey (`Ctrl+Alt+C` by default); clicks the center of every open Roblox window, a chosen point inside each window, the screen center, or a fixed screen point without raising windows; optional stop timer and on-screen status pill (Windows) | Settings |
| Keyboard shortcuts | Customize every shortcut: command palette (`Ctrl/Cmd+K`), search accounts (`Ctrl/Cmd+F`), lock (`Ctrl/Cmd+L`), shortcut list (`?`), and the global auto clicker key | Settings, sidebar |
| Activity log | Newest 100 non-secret events; copy or clear from Help and info | Help and info |
| Appearance and accessibility | Accent presets, compact density, large text, high contrast, reduced motion, and dark, light, or system themes | Settings |
| Languages | English, German, Spanish, Portuguese, and French (per-language files with key parity tests; Spanish, Portuguese, and French are machine-translated) | Settings |
| Desktop extras | Optional tray icon with a menu to open AltHive or lock the vault, start minimized, and an optional clipboard clear after saving a key | Settings |
| Diagnostics | Sanitized capability report without cookies, identifiers, or paths | Help and info |

## Security

- The vault and encrypted backups use Argon2id (new vaults: 64 MiB memory, 3 passes; older envelopes open within a work cap) and AES-256-GCM with a unique nonce per write and authenticated headers.
- Account summaries never include the account key; secrets are zeroized where practical and `Debug` output redacts tokens.
- Errors shown in the UI use stable codes and sanitized messages without response bodies, cookies, or headers.
- The Tauri shell restricts scripts, frames, and connections through CSP and allows only dialog permissions.
- Network calls go only to documented Roblox endpoints, plus an optional GitHub check for updates. No telemetry, analytics, or log upload.
- Passphrase changes re-encrypt the vault with a new salt and keep a recovery copy; the security-question slot stays valid.
- Security answers are never stored: only their question IDs are in the envelope, and the three answers derive a key that unwraps a copy of the vault data key. Answers are compared after trimming whitespace and lowercasing.
- Recovery codes are never stored: only a salted Argon2id key slot wraps the data key, and the code has a built-in checksum so typos are caught.

> **Warning:** your `.ROBLOSECURITY` cookie (AltHive calls it your **account key**) is your Roblox session key. Anyone who has it can play as you, spend your Robux, or get the account terminated. **Never share your account key, your `vault.json`, or an exported backup with anyone.** AltHive stores the key only in your encrypted local vault and never logs it. If someone asks you for an "rbx-player link" or your key, treat it like a password request.

## Frequently asked questions

### What is an account key?

It is the `.ROBLOSECURITY` cookie Roblox gives your browser when you log in. To add an account, log in to `roblox.com`, open your browser's developer tools, read the cookie for `www.roblox.com`, and paste its value into AltHive. Pasting with or without the `.ROBLOSECURITY=` prefix works. AltHive never shows the key again after saving.

### Can I run more than one Roblox client at once?

On Windows, yes. Close all Roblox windows, turn on **Settings → Run several Roblox games at once**, then launch each account. While AltHive is open it holds both Roblox instance lock names and `RobloxCookies.dat`, so a new client does not close the running one. If AltHive closes, the lock releases. On Linux, Sober allows one client at a time by design. Roblox treats multiple instances as outside its rules and some games ban alts, so use it at your own risk.

### Can AltHive make Roblox run cooler on a weak PC?

On Windows, yes. Close all Roblox windows, then turn on **Settings → Low-end mode: reduce Roblox graphics**. AltHive writes Roblox's own `ClientAppSettings.json` with Fast Flags from Roblox's public allowlist: lowest quality, simpler models, no grass, no anti-aliasing, plain sky, no voxel lighting updates, and Direct3D 11. Your own flags are kept; AltHive removes only the flags it added.

### Can I bring an open Roblox window to the front from AltHive?

Yes. **Open games** lists every running Roblox client and its windows on Windows and Linux, with CPU and memory use. The **Show** button focuses that window. On Windows this works through the documented foreground-activation API; on Linux it needs `wmctrl`.

### Why does my antivirus flag this?

Some engines flag account managers because they handle session cookies and start game processes. AltHive is open source, and the installers are built by GitHub Actions from this repository. Download only from this repository's releases page.

### Where are my files?

- Windows: settings and data in `%APPDATA%\AltHive`, cache in `%LOCALAPPDATA%\io.althive.desktop\cache`. Older versions stored data in `%LOCALAPPDATA%\AltHive`; AltHive moves it on first start.
- Linux: `${XDG_CONFIG_HOME:-~/.config}/althive`, `${XDG_DATA_HOME:-~/.local/share}/althive`, and cache under `${XDG_CACHE_HOME:-~/.cache}/althive`.
- Any platform: set `ALTHIVE_DATA_DIR` to keep everything in one folder you choose.

### I forgot my vault passphrase. Can I get back in?

Choose **Forgot passphrase?** on the lock screen. Answer your three security questions (shown in a random order) or switch to **Use recovery code** and type the code you saved, then set a new passphrase; the vault opens with the same accounts. The questions and recovery code keep working for later resets. AltHive also keeps a recovery copy next to your vault, and encrypted backups can be restored. Without security questions, a recovery code, or a backup, the vault cannot be opened, because nothing is stored in plain text.

### Can I import from Roblox Account Manager?

Yes. AltHive imports plaintext legacy `AccountData.json` exports and its own encrypted backups. Legacy RAM-encrypted files are detected and rejected with a clear message.

### Which operating systems are supported?

Windows and Linux are built and tested. Windows adds multi-instance mode, low-end graphics mode, and the auto clicker. Linux uses Sober or Vinegar to launch Roblox. macOS is not built or tested yet.

### Can I get banned for using AltHive?

AltHive does not automate gameplay or bypass safeguards. Individual games may still restrict alt accounts, so check their rules.

### How do I report a bug or request a feature?

Open an issue with your platform, the steps to reproduce, and any error message shown in the app. Questions are welcome in [Discussions](https://github.com/ShervinBabaei2007/althive/discussions).

## Architecture

```text
crates/althive-core/   Pure-Rust domain logic, persistence, Roblox client, launch/process integration, tests
src-tauri/             Thin Tauri 2 shell: window setup, state, IPC commands, capabilities
src/                   React + TypeScript + Tailwind CSS workspace UI and tests
docs/                  Audit, banner, and README screenshots
```

All business logic lives in `althive-core` so it is testable without a desktop runtime. The Tauri shell only exposes typed commands with minimal permissions. The frontend calls them through `src/bridge.ts`, which normalizes backend errors into structured codes and messages.

## Development and testing

```bash
# Rust core
cargo fmt --all -- --check
cargo clippy -p althive-core --all-targets -- -D warnings
cargo test -p althive-core

# Frontend
npm run typecheck
npm run lint
npm test
npm run build
```

[`DEVELOPMENT.md`](DEVELOPMENT.md) records verified checks, benchmark results, and known limitations. [`CHANGELOG.md`](CHANGELOG.md) lists changes per version.

## Contributing

Contributions are welcome; read [`CONTRIBUTING.md`](CONTRIBUTING.md) for setup, checks, and commit rules. Keep changes small, tested, and documented.

## Credits and license

AltHive is original software licensed under **GPL-3.0-or-later**; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

It was informed by studying three GPL-3.0 reference projects (no source code copied):

- Roblox Account Manager by ic3w0lf22
- Roblox Account Manager v4 by niccsprojects (continuation of ic3w0lf22's project)
- Evanovar Roblox Account Manager by Evanovar

AltHive is not affiliated with or endorsed by Roblox Corporation.
