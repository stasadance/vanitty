---
title: Introduction
description: "Vanitty is a free, open-source terminal emulator for Windows, macOS and Linux, built with Rust and GPUI."
head:
    - tag: title
      content: "Vanitty docs: open-source terminal emulator, a Hyper alternative"
---

Vanitty is a fast, native terminal. It's built with Rust and [GPUI](https://gpui.rs), and draws its whole interface on the GPU, with no web view.

## Features

- Tabs, split panes (drag dividers, double-click to even them out), pane and tab navigation
- Search in scrollback (case, whole word, regex)
- Clickable links, inline images, GPU rendering
- Ships with FiraCode Nerd Font Mono, with ligatures (`disableLigatures` turns them off)
- Profiles: per-profile shell, args, env and colors, picked from the new-tab menu
- New tabs and splits open in the current directory (`preserveCWD`, macOS and Linux)
- Shell > Reopen Last Session brings back your windows, tabs, splits, folders and terminal text (<kbd>⌘⇧T</kbd>, <kbd>Ctrl+Shift+Alt+T</kbd> on Linux and Windows). Press it again for the session before; the last five are kept. In bash, each pane also gets back the commands that ran in it, so the up arrow brings them back first (`restorePaneHistory` turns this off). Set `restoreSession` to reopen them on every launch. Window size is remembered too.
- Saved layouts: Shell > Save Layout… names this window's tabs, splits and folders, and Shell > Open Layout… (<kbd>⌘⇧L</kbd>, <kbd>Ctrl+Shift+L</kbd> on Linux and Windows) opens one again with fresh shells. They live in `layouts.json` next to your settings.
- Zoom, full screen, always on top, copy on select, quick edit, bell sound
- Drag files onto a terminal to paste their paths
- Rounded, frameless window on Linux and Windows; native rounded window on macOS
- [Settings window](/docs/settings/) for every option, with a theme gallery and a keybinding editor
- Built-in [themes](/docs/themes/), including versions of popular Hyper ones, and your own as JSON

## Not supported

- [Plugins](/docs/plugins/), Hyper themes from npm, and custom CSS
- The `hyper` command and the Windows Explorer context menu entry
