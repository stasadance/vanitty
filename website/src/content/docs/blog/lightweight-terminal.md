---
title: A lightweight terminal without Electron
description: "Vanitty is a lightweight, open-source terminal emulator built with Rust and GPUI. It has no Chromium and no web view: the whole interface is native."
head:
    - tag: title
      content: "Lightweight terminal emulator without Electron: Vanitty (Rust + GPUI)"
---

Web-based terminals are easy to theme and extend, but most of them are Electron apps: each one ships its own copy of Chromium. That makes the download big and every update heavy.

Vanitty has no browser in it at all.

## How it's built

- **Rust and [GPUI](https://gpui.rs).** The interface is native code that draws on the GPU, with the UI framework made for the Zed editor.
- **Alacritty's terminal core.** What programs print goes through [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal), the library behind the Alacritty terminal.
- **One program.** There's no web view to install or keep up to date.

## Still easy to customize

- A [settings tab](/docs/settings/) for every option, saved in `settings.json`
- A gallery of 29 themes, and your own [themes](/docs/themes/) as plain JSON
- Your own [keybindings](/docs/keybindings/)
- Ships with FiraCode Nerd Font Mono and ligatures

## Install

```sh
# macOS and Linux
curl -fsSL https://vanitty.dev/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://vanitty.dev/install.ps1 | iex
```

Vanitty updates itself in the background. See [Install](/docs/install/) for other options.
