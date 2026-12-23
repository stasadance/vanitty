---
title: Introduction
description: "Vanitty is a free, open-source terminal emulator for Windows, macOS and Linux, built with Rust and GPUI."
head:
    - tag: title
      content: "Vanitty docs: open-source terminal emulator, a Hyper alternative"
---

Vanitty is a fast, native terminal. It's built with Rust and [GPUI](https://gpui.rs), and draws its whole interface on the GPU, with no web view.

![Vanitty with tabs and a split running neofetch, git log and code](../../../assets/window-hero.png)

## Features

- Tabs, split panes (drag dividers, double-click to even them out), pane and tab navigation
- Search in scrollback (case, whole word, regex)
- Clickable links, inline images, GPU rendering
- Ships with FiraCode Nerd Font Mono, with ligatures (`disableLigatures` turns them off)
- [Profiles](/docs/settings/#profiles): a shell or server with its own command, folder, colors and icon, opened from the new tab menu. On Windows, Vanitty finds PowerShell, Git Bash and your WSL systems itself
- Main menu (☰, Linux and Windows) with the things you do most and a search over every command; the same commands are in the menu bar on macOS
- New tabs and splits open in the current directory (`preserveCWD`, macOS and Linux)
- Reopen Last Session brings back your windows, tabs, splits, folders and terminal text (<kbd>⌘⇧T</kbd>, <kbd>Ctrl+Shift+Alt+T</kbd> on Linux and Windows). Press it again for the session before; the last five are kept. In bash, each pane also gets back the commands that ran in it, so the up arrow brings them back first (`restorePaneHistory` turns this off). Set `restoreSession` to reopen them on every launch. Window size is remembered too.
- Saved layouts: Save Layout names this window's tabs, splits and folders, and Open Layout (<kbd>⌘⇧L</kbd>, <kbd>Ctrl+Shift+L</kbd> on Linux and Windows) opens one again with fresh shells. They live in `layouts.json` next to your settings.
- Zoom, full screen, always on top, copy on select, quick edit, bell sound
- Drag files onto a terminal to paste their paths
- Rounded, frameless window on Linux and Windows; native rounded window on macOS
- [Settings tab](/docs/settings/) for every option, with a theme gallery, a live preview and a keybinding editor
- See-through windows: lower the background opacity and the tabs, title bar and settings fade too
- 29 built-in [themes](/docs/themes/) that color the whole window, including versions of popular Hyper ones, and your own as JSON

## Not supported

- [Plugins](/docs/plugins/), Hyper themes from npm, and custom CSS
- The `hyper` command and the Windows Explorer context menu entry
