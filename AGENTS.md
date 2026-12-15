# AGENTS.md

Commands are in the `justfile`, contribution rules in `CONTRIBUTING.md`. Run `just check` before a PR; it matches CI.

Things the code won't tell you:

- Cargo embeds the built UI at compile time, so run `just build-ui` once on a fresh clone before any `cargo` command.
- The React Compiler handles memoization. Don't add `useMemo`, `useCallback` or `memo`.
- Linux renders with WebKitGTK, not Chromium. Check CSS and web APIs work there.
- The Linux and Windows 1.2 UI scale (`uiScale`) and the NVIDIA `__NV_DISABLE_EXPLICIT_SYNC` workaround are deliberate. Don't remove or replace them. Don't go back to webview zoom for the scale: a fractional devicePixelRatio blurs WebGL text.
- `src-tauri/gen/schemas` is generated but committed on purpose; crates.io publishing needs it.
- Never bump versions by hand. The Release workflow stamps them at build time.
- Screenshots for the README or site use the default theme.
