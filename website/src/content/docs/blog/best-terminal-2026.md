---
title: How to choose a terminal in 2026
description: "Ghostty, kitty, WezTerm, Alacritty, iTerm2, Windows Terminal, Warp and Vanitty compared: what each runs on, what it's good at and when to pick another."
head:
    - tag: title
      content: "Best terminal emulators in 2026: how to choose one"
---

Vanitty is ours, so we're not neutral. It's in the tables with everything else, and the end of this page lists reasons not to use it.

| Terminal                                                  | Windows | macOS | Linux | Tabs and splits | Latest stable release       |
| --------------------------------------------------------- | :-----: | :---: | :---: | :-------------: | --------------------------- |
| [Alacritty](https://github.com/alacritty/alacritty)       |   Yes   |  Yes  |  Yes  |       No        | 0.17.0, April 2026          |
| [Ghostty](https://ghostty.org)                            |   No    |  Yes  |  Yes  |       Yes       | 1.4.0, October 2026         |
| [iTerm2](https://iterm2.com)                              |   No    |  Yes  |  No   |       Yes       | 3.7.10, December 2026       |
| [kitty](https://sw.kovidgoyal.net/kitty/)                 |   No    |  Yes  |  Yes  |       Yes       | 0.51.1, November 2026       |
| [Vanitty](/)                                              |   Yes   |  Yes  |  Yes  |       Yes       | 26.12.16, December 2026     |
| [Warp](https://github.com/warpdotdev/warp)                |   Yes   |  Yes  |  Yes  |       Yes       | Updated often               |
| [WezTerm](https://github.com/wezterm/wezterm)             |   Yes   |  Yes  |  Yes  |       Yes       | February 2024               |
| [Windows Terminal](https://github.com/microsoft/terminal) |   Yes   |  No   |  No   |       Yes       | 1.25, updated November 2026 |

Checked on December 25, 2026.

## Mac or Linux

Start with Ghostty. It uses native tabs and windows on both, and the defaults are good enough that you may never write a config file. Its latest version needs GTK 4.18, so it won't run on Ubuntu 24.04 without extra work.

Pick kitty if you want to script your terminal. It's configured in a text file and can be controlled from the command line. Its image and keyboard protocols have been adopted by several of the others here.

On a Mac, iTerm2 is still the one with the longest list of settings.

## Windows

Windows Terminal comes with Windows 11 and is a good terminal. It shows Sixel images, and version 1.25 added kitty's keyboard protocol, which is what makes <kbd>Shift+Enter</kbd> work in Claude Code.

Ghostty has [no Windows version](/blog/ghostty-on-windows/).

## All three

WezTerm is configured in Lua and has its own multiplexer, which can replace tmux. Don't be put off by the 2024 release date. Development goes on, and you should use a nightly build.

Alacritty has no tabs or splits, and [its FAQ](https://github.com/alacritty/alacritty) sends you to a window manager or tmux for those.

Warp has a coding agent built in. The app has been open source since April 2026 (AGPL, with parts under MIT). The cloud side isn't.

Vanitty is set up in a [settings tab](/docs/settings/) with a live preview, so there's no config file to learn. It has 29 themes, finds the shells on your Windows machine, and [reopens your last session](/blog/restore-terminal-tabs/) with the text that was on screen.

## Reasons not to use Vanitty

- It has no plugins or scripting.
- It doesn't support kitty's graphics or keyboard protocol. <kbd>Shift+Enter</kbd> sends a plain Enter.
- Images [may not show up on Windows](/blog/images-in-the-terminal/#nothing-shows-up).
- Linux builds are x86_64 only.
- The native version came out in December 2026, so expect bugs that older terminals fixed years ago.

## Speed

We left out benchmarks. The published ones contradict each other, and we haven't run our own.
