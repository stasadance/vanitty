# AGENTS.md

Commands are in the `justfile`, contribution rules in `CONTRIBUTING.md`. Run `just check` before a PR; it matches CI.

Things the code won't tell you:

- GPUI and gpui-kit must come from crates.io at the versions pinned in `Cargo.toml`. gpui-kit pins GPUI, and two GPUI versions in one build don't work together, so don't add crates that use a fork. The git patches in `Cargo.toml` are the ones GPUI's README asks for.
- Look for a maintained crate before writing generic code. `cargo deny` rejects GPL and AGPL ones. Don't copy code from Zed's `terminal` and `terminal_view` crates; they're GPL.
- `latest.json`, the release file names, the updater's public key, the MSI upgrade code and the setup's switches and registry keys are what installed versions update through, including old ones built on Tauri. Changing any of them cuts those installs off.
- Settings are described once, in `crates/config/src/registry.rs`. The settings tab and the website's table come from it. Run `just settings-docs` after changing it.
- Never bump versions by hand. The Release workflow stamps them at build time.
- Screenshots for the README or site use the default theme, except where they show other themes.
