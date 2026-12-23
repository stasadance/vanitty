---
title: A Hyper terminal alternative that's still maintained
description: "Vanitty is a free, open-source Hyper alternative for Windows, macOS and Linux. It keeps Hyper's look and config, rebuilt as a native app with Rust and GPUI instead of Electron."
head:
    - tag: title
      content: "Hyper terminal alternative: Vanitty, a maintained open-source rewrite"
---

If you liked Hyper's clean look and its JSON-style config, but you're tired of waiting for updates, Vanitty is built for you. It started as a port of [Hyper](https://github.com/vercel/hyper) and keeps what made it nice, on a smaller and faster base.

## Why look for a Hyper alternative

Hyper's last stable release, 3.4.1, came out in January 2023, and its last canary build in July 2023. Its most-upvoted issues are still open, like dragging tabs to reorder them and slow tab switching on macOS 26, and two of the top ones just ask whether Hyper is still developed. See [Is Hyper terminal still maintained?](/blog/is-hyper-terminal-still-maintained/) for the details.

## What Vanitty keeps from Hyper

- **Your config.** On first run Vanitty imports your `.hyper.js` or `hyper.json`: settings, themes and keymaps. Option names are the same as Hyper's.
- **Your theme.** Vanitty has its own versions of popular Hyper themes, like Snazzy and Dracula, and picks the matching one when it imports your config.
- **The look.** Same minimal window, tabs and splits.

## What's different

- **No Electron.** Vanitty is a native app built with Rust and [GPUI](https://gpui.rs). There's no Chromium or web view in it.
- **Themes are data.** Hyper themes are plugins with full access to your machine. A Vanitty theme is a JSON file of colors and fonts, so nothing in it runs. There are no plugins.
- **Hyper's top requests, built in:** drag tabs to reorder them, a theme gallery, Cmd/Ctrl+Click to open file paths, working ligatures, copying from tmux and vim (OSC 52), and reopening your last session or a saved layout with all its tabs and splits.
- **Profiles:** each one with its own shell, arguments, environment and colors, opened from the new tab menu.
- **A settings tab.** Every option and shortcut has a proper control, with a theme gallery and a live preview. They're saved in `settings.json` and a VS Code-style `keybindings.json`.
- **Maintained.** Regular releases, and Vanitty updates itself in the background.

## Try it

```sh
# macOS and Linux
curl -fsSL https://vanitty.dev/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://vanitty.dev/install.ps1 | iex
```

Other options are on the [install page](/docs/install/). Moving over takes a minute: [How to move from Hyper to Vanitty](/blog/migrate-from-hyper/).
