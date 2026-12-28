# Contributing to AltHive

Thanks for your interest in AltHive. Bug reports, fixes, translations, and small focused improvements are welcome.

## Report a bug or request a feature

- Use the [Issues](https://github.com/ShervinBabaei2007/althive/issues) page and pick the matching template.
- Search first to avoid duplicates.
- Never post your `.ROBLOSECURITY` cookie, `vault.json`, backups, or screenshots that show them. Use synthetic data in reports.
- For questions and general ideas, use [Discussions](https://github.com/ShervinBabaei2007/althive/discussions).

## Development setup

Requirements:

- Rust 1.92 or newer
- Node.js 22.12 or newer with npm
- On Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libdbus-1-dev`, `librsvg2-dev`, and `patchelf`

```bash
git clone https://github.com/ShervinBabaei2007/althive.git
cd althive
npm install
npm run tauri dev
```

## Checks before you open a pull request

```bash
cargo fmt --all -- --check
cargo clippy -p althive-core --all-targets -- -D warnings
cargo test -p althive-core

npm run typecheck
npm run lint
npm test
npm run build
```

All of these checks also run on GitHub Actions for every push and pull request.

## Guidelines

- Keep business logic in `crates/althive-core`. The Tauri shell only adapts commands and state. React owns presentation and view state.
- Prefer the simplest correct code. Use clear names and shallow control flow.
- Add or update a test when you change business logic or fix a bug.
- Do not add telemetry, analytics, hidden network calls, or credential logging.
- Do not add Roblox Fast Flags outside Roblox's public allowlist.
- Do not add features that break Roblox's rules, such as botting, auto-rejoin, or script execution.
- Keep comments short and explain why, not what.
- Use Conventional Commits, one logical change per commit, for example `fix(vault): reject empty password on create`. Stage files by explicit path.

## License

By contributing, you agree that your work is licensed under GPL-3.0-or-later, the same license as the project.
