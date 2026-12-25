# Contributing to Vanitty

Thanks for helping out. Bug reports, fixes and features are all welcome.

## Reporting bugs and asking for features

Open an [issue](https://github.com/stasadance/vanitty/issues). For bugs, include your OS, the Vanitty version, what you did, what you expected and what happened. A screenshot or your `settings.json` helps if the bug is visual or config related.

For a large change, open an issue first so we can agree on the approach before you spend time on it.

## Setting up

Requires the latest stable Rust, [just](https://github.com/casey/just), and what GPUI needs to build:

- **Linux** (Debian and Ubuntu names): `sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libasound2-dev`
- **Windows**: the Visual Studio C++ build tools with a Windows 10 or 11 SDK
- **macOS**: the Xcode command line tools

On Windows, `cargo xtask conpty target/debug` adds the console host that the installers ship. Without it, `just dev` can't show Sixel images.

```sh
just dev
```

Common tasks are recipes in the `justfile`; run `just` to list them.

The code is in `crates/`:

- `app`: the windows, terminal view and settings, drawn with [GPUI](https://gpui.rs)
- `term`: the terminal itself, on [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal)
- `config`: settings, keybindings and themes
- `host`: shells, sessions, layouts, the `vanitty` command and updates
- `xtask`: packaging and release tasks, run with `cargo xtask`

Installer files are in `packaging/`, and the website in `website/` (needs Node 22+ and pnpm).

## Before opening a pull request

Run `just check` and make sure it passes. It runs the same format, clippy, test and licence checks as CI; `just tools` installs what it needs. `just format` fixes formatting. If you changed the website or docs, run `just check-site` too.

Then try your change in `just dev`. Say in the pull request which OS you tested on.

## Pull requests

- Branch from `main` and keep each pull request to one change.
- Write the title as a short imperative sentence, like `Fix cursor blink after resize`. It becomes the commit message on `main`.
- Describe what changed and why. Link the issue it fixes, if any.
- Pull requests are squash merged, so `main` gets one commit per pull request. Commits inside your branch can be as messy as you like.
- Don't bump the version or edit release files; releases are cut separately (see the README).

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
