# Changelog

All notable changes to AltHive are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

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
