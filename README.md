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
  <a href="https://github.com/ShervinBabaei2007/althive/releases/latest"><img src="https://img.shields.io/badge/Download_Latest_release-2EA043?style=for-the-badge&logo=github&logoColor=white" alt="Download latest release"></a>
</p>

AltHive lets you keep your Roblox accounts in one encrypted vault, check which sessions are still valid, browse games and public servers, and launch supported clients through the Windows Roblox app, Sober, Vinegar, or a launcher you choose. It is useful for storage accounts, group accounts, and any setup where you switch between several accounts often. On Windows it can also run several Roblox windows at once and has a low-end graphics mode that lowers memory use and GPU heat.

You are welcome to edit the code and open pull requests if they improve the project.

AltHive intentionally does **not** include botting or auto-rejoin, script execution, remote-control servers, client patching outside Roblox's public Fast Flag allowlist, hidden telemetry, or credential logging.

# WARNING

Your `.ROBLOSECURITY` cookie is your Roblox session key. Anyone who has it can use your account, spend your Robux, or get the account terminated. **Never share your cookie, your `vault.json`, or an exported backup with anyone.** AltHive stores the cookie only in your encrypted local vault and never logs it.

# Download

Download AltHive from [Releases](https://github.com/ShervinBabaei2007/althive/releases). For a list of changes in each version, see [`CHANGELOG.md`](CHANGELOG.md).

### Windows

1. Open the [latest release](https://github.com/ShervinBabaei2007/althive/releases/latest).
2. Download `AltHive_<version>_x64-setup.exe`.
3. Run the installer and start AltHive.
4. Optional Windows features are in **Settings**: **Run several Roblox games at once** and **Low-end mode: reduce Roblox graphics**. Close all Roblox windows before you turn them on.

If Windows SmartScreen warns, only run builds from the official releases page and check the release tag first.

### Linux

1. Open the [latest release](https://github.com/ShervinBabaei2007/althive/releases/latest).
2. Download `AltHive_<version>_amd64.deb` or `AltHive_<version>_amd64.AppImage`.
3. Install the `.deb` with your package manager, or make the AppImage executable and run it.

For launching Roblox on Linux, install [Sober](https://sober.vinegarhq.org/) or Vinegar. AltHive detects `sober`, `vinegar`, or `xdg-open` automatically, and you can set a custom launcher path in **Settings**.

### Run from source

Requirements:

- Rust 1.92 or newer
- Node.js 22.12 or newer with npm
- Linux Tauri 2 libraries: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libdbus-1-dev`, `librsvg2-dev`, and `patchelf`

```bash
git clone https://github.com/ShervinBabaei2007/althive.git
cd althive
npm install
npm run tauri build
```

For development with hot reload:

```bash
npm run tauri dev
```

# Features

| Feature | Description | How to |
| :--- | :--- | :--- |
| Encrypted Vault | Accounts are stored locally with Argon2id and AES-256-GCM, owner-only file permissions, atomic writes, and `.bak` recovery | Create a vault password on first start |
| Add Accounts | Add an account with a validated `.ROBLOSECURITY` cookie and optional alias, group, and description | Accounts -> `Add account` |
| Account Organization | Groups, aliases, descriptions, search, and group filter | Edit an account or use the toolbar |
| Session Validation | Check cookies against Roblox and show health as Healthy, Needs re-login, or Unchecked | `Validate` or `Validate all` |
| Staleness Indicator | Marks accounts not used for over 20 days | Shown automatically in the account list |
| Backup and Restore | Export and import password-protected encrypted backups with merge or replace modes | Backup and restore |
| Legacy Import | Import plaintext legacy `AccountData.json` exports | Backup and restore -> Import |
| Games and Servers | Search Roblox games, browse public servers with pagination, and join a server | Games and servers |
| Saved Places | Saves up to 20 manually entered place IDs with game name and icon for one-click joins | Accounts -> `Launch` -> Saved places |
| Favorites and Recent | Pin favorite games and keep a capped recent-games list | Games and servers |
| Client Launching | Launch through the Windows Roblox app, Sober, Vinegar, `xdg-open`, a custom executable, or the platform opener | Accounts -> `Launch` or Games -> `Play` |
| Multiple Instances (Windows) | Runs several Roblox windows at once by holding the Roblox instance lock while AltHive is open | Settings -> `Run several Roblox games at once` |
| Low-end Mode (Windows) | Lowers Roblox graphics, memory use, and GPU heat with Fast Flags from Roblox's public allowlist | Settings -> `Low-end mode: reduce Roblox graphics` |
| Private Servers | Join a private server from a share link or code | Accounts -> `Launch` -> Private server |
| Running Clients | Linux `/proc` scan for Roblox-compatible processes with CPU and memory usage | Running clients |
| Window Management | List and focus client windows when `wmctrl` is installed | Running clients |
| Themes | Dark, light, and system themes with an amber accent and reduced-motion support | Settings |
| Localization | English and German interface | Settings -> Language |
| Diagnostics | Sanitized capability report that never includes cookies, account identifiers, or filesystem paths | Diagnostics |

# Frequently Asked Questions

## **Q:** What is a `.ROBLOSECURITY` cookie?

**A:** It is the cookie Roblox gives your browser when you log in. It acts as your session key. To add an account, log in to `roblox.com`, open your browser developer tools, go to the cookies for `https://www.roblox.com`, copy the value of `.ROBLOSECURITY`, and paste it into AltHive. You can paste it with or without the `.ROBLOSECURITY=` prefix.

## **Q:** Can I launch more than one Roblox client at a time?

**A:** On Windows, yes. Close all Roblox windows first. Then turn on **Settings -> Run several Roblox games at once** and launch each account from AltHive. While AltHive is open it reserves both Roblox instance lock names, so a new client does not close or log out the running one. It also locks `RobloxCookies.dat` to avoid Roblox error 773. If AltHive closes, the lock is released and a new client can take over. If Roblox is open when you turn the option on, AltHive shows an error until you close all Roblox windows.

On Linux, Sober allows only one Roblox client at a time. This is a design limit in Sober, and the Sober team does not support multiple instances. Close the first client before launching the next account.

Roblox considers multiple instances against its rules, and some games ban alt accounts. Use this option at your own risk.

## **Q:** Can AltHive make Roblox use less memory and run cooler on a low-end PC?

**A:** On Windows, yes. Close all Roblox windows first, then turn on **Settings -> Low-end mode: reduce Roblox graphics**. AltHive writes Roblox's own `ClientAppSettings.json` with Fast Flags from Roblox's public allowlist only: lowest texture and graphics quality, simpler models at a short distance, no grass, no anti-aliasing, a plain sky, no voxel lighting updates, and Direct3D 11. The flags take effect the next time Roblox starts. They apply to Roblox for all games until you turn the option off, and AltHive removes only the flags it added. Your other flags in that file are kept. AltHive does not change the frame rate cap because Roblox ignores FPS flags that are not on its allowlist; keep **Maximum Frame Rate** at 60 and leave **Graphics Quality** at 1 in the Roblox menu.

## **Q:** Sober says "An instance of Sober is already running" but no Roblox window is open.

**A:** A leftover Sober process is stuck. Run `flatpak kill org.vinegarhq.Sober` in a terminal, then try again.

## **Q:** Sober shows "Failed to fetch remote manifest required for operation".

**A:** Sober cannot reach its update manifest. Check your internet connection, change your DNS to Cloudflare (`1.1.1.1` and `1.0.0.1`), try without a VPN, or update or reinstall Sober. If Sober is a Flatpak with proxy settings, clear them with `flatpak override --user --unset-env=...`.

## **Q:** Why is this program detected as a virus?

**A:** Some antivirus engines flag account managers as suspicious because they handle session cookies and start game processes. AltHive is open source, and the Windows installer is built by GitHub Actions from this repository. Only download from the official releases page, and avoid re-uploaded binaries from third-party sites.

## **Q:** Where are my accounts stored?

**A:** On Linux, AltHive uses standard XDG directories:

- Data: `${XDG_DATA_HOME:-~/.local/share}/althive/` (`vault.json`, `library.json`, backups)
- Config: `${XDG_CONFIG_HOME:-~/.config}/althive/` (`settings.json`)
- Cache: `${XDG_CACHE_HOME:-~/.cache}/althive/`

Set `ALTHIVE_DATA_DIR=/path/to/dir` to keep all application files in a custom folder. On Windows, files are stored under `%APPDATA%\AltHive` and `%LOCALAPPDATA%\AltHive`.

## **Q:** I forgot my vault password. Can I recover it?

**A:** No. The vault password encrypts your accounts locally and cannot be recovered. Keep backups of `vault.json` and exported encrypted backups in a safe place.

## **Q:** Can I import accounts from Roblox Account Manager?

**A:** Yes. AltHive imports plaintext legacy `AccountData.json` exports and its own encrypted backups. Legacy RAM-encrypted files are detected and rejected with an explicit error.

## **Q:** Can I use AltHive on Windows or macOS?

**A:** Yes on both, with limits. The Releases page has a Windows `.exe` installer and Linux `.deb` and `.AppImage` packages. Windows includes multi-instance mode and low-end graphics mode. Running-client monitoring and window management work on Linux only; on Windows those lists stay empty. macOS is not built or tested.

## **Q:** Can you get banned for using this?

**A:** AltHive does not bypass platform safeguards or automate gameplay. Some games disallow alt accounts, so check the rules of the games you play.

## **Q:** How do I report a bug or request a feature?

**A:** Open an issue on the [Issues](https://github.com/ShervinBabaei2007/althive/issues) page. Include your platform, the steps to reproduce the problem, and any error message shown in the app.

# Architecture

```text
crates/althive-core/   Pure-Rust domain logic, persistence, Roblox client, launch/process integration, tests
src-tauri/             Thin Tauri 2 shell: window setup, state, IPC commands, capabilities
src/                   React + TypeScript + Tailwind CSS workspace UI and tests
docs/AUDIT.md          Reference source audit, feature decisions, license review, and roadmap
docs/banner.svg        README banner artwork
```

Business logic lives in `althive-core` so it can be tested without a desktop runtime. The Tauri shell only exposes typed commands and minimal dialog permissions. The frontend calls those commands through `src/bridge.ts` and normalizes backend errors into structured codes and messages.

# Security

- Vault and encrypted backups use Argon2id (default 19 MiB, 2 iterations, 1 lane) and AES-256-GCM with a unique nonce per write and authenticated headers.
- Account summaries never include session cookies; secrets are zeroized where practical and `Debug` output redacts tokens.
- Errors returned to the UI use stable codes and sanitized messages without response bodies, cookies, or request headers.
- Tauri CSP restricts scripts, frames, and connections; capabilities allow only `dialog:allow-open` and `dialog:allow-save` for the main window.
- All network calls go to documented Roblox API endpoints configured in one place; tests use local mock servers and synthetic accounts.
- No telemetry, analytics, or external logging services are included.

# Development and testing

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

See [`DEVELOPMENT.md`](DEVELOPMENT.md) for verified checks, benchmark results, and remaining limitations.

# Contributing

Contributions are welcome. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) for setup steps, checks, and rules. Report bugs and request features on [Issues](https://github.com/ShervinBabaei2007/althive/issues), and ask questions in [Discussions](https://github.com/ShervinBabaei2007/althive/discussions).

# Credits and license

AltHive is original software licensed under **GPL-3.0-or-later**; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

It was informed by studying three GPL-3.0 reference projects (no source code copied):

- Roblox Account Manager by ic3w0lf22
- Roblox Account Manager v4 by niccsprojects (continuation of ic3w0lf22's project)
- Evanovar Roblox Account Manager by Evanovar

AltHive is not affiliated with or endorsed by Roblox Corporation.
