---
title: Develop
description: "Build the Vanitty terminal from source with Rust and GPUI."
---

Requires the latest stable Rust, [just](https://github.com/casey/just), and what GPUI needs to build:

- **Linux** (Debian and Ubuntu names): `sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libasound2-dev`
- **Windows**: the Visual Studio C++ build tools with a Windows 10 or 11 SDK
- **macOS**: the Xcode command line tools

```sh
just dev
```

Common tasks are recipes in the `justfile`; run `just` to list them.

The code is in `crates/`: `app` is the interface, `term` the terminal, `config` the settings, keybindings and themes, and `host` everything that talks to the system. [CONTRIBUTING.md](https://github.com/stasadance/vanitty/blob/main/CONTRIBUTING.md) has more on each.

## Before opening a pull request

Run `just check` and make sure it passes. It runs the same format, clippy, test and licence checks as CI; `just tools` installs what it needs. `just format` fixes formatting. See [CONTRIBUTING.md](https://github.com/stasadance/vanitty/blob/main/CONTRIBUTING.md) for the rest.

## Stack

[GPUI](https://gpui.rs) and [gpui-kit](https://github.com/longbridge/gpui-kit) for the interface, and [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal) for the terminal.

## Installers

`just build` makes the installers for the system you run it on, in `target/packages`. Run `just tools` first.

## Releases

Versions are `YY.MM.PATCH`, where PATCH is the number of commits on `main` since the month started. To release, run the Release workflow from the Actions tab (or `just release`). It works out the version, tags it and builds Windows (`.msi`, `.exe`) Linux (`.deb`, `.rpm`, `.AppImage`) and macOS (`.dmg`) installers, attached to a GitHub release with notes generated from the merged PRs. It fails if that version is already released, i.e. nothing landed on `main` since the last release.

## This website

The site lives in `website/` and uses Astro with Starlight. It needs Node 22+ and pnpm. Run it locally with:

```sh
just site
```

The table on the [Settings](/docs/settings/) page comes from the app's own list of settings. Run `just settings-docs` after changing one.
