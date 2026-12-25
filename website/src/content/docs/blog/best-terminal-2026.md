---
title: How to choose a terminal in 2026
description: "Ghostty, kitty, WezTerm, Alacritty, iTerm2, Windows Terminal, Warp and Vanitty compared: what each runs on, what it's good at and when to pick another."
head:
    - tag: title
      content: "Best terminal emulators in 2026: how to choose one"
---

We make one of these, so read this knowing that. For many people, another one on the list is the better pick, and we say when.

## The short version

| If you want                                    | Try              |
| ---------------------------------------------- | ---------------- |
| A native Mac app with every feature            | iTerm2           |
| A fast, polished terminal on Mac or Linux      | Ghostty          |
| To do everything from the keyboard and scripts | kitty            |
| To write your setup as code, on any system     | WezTerm          |
| Just a terminal, with tmux doing the rest      | Alacritty        |
| Something good that Windows already has        | Windows Terminal |
| An AI agent built in                           | Warp             |
| The same app on all three, set up by clicking  | Vanitty          |

## What runs where

As of December 25, 2026:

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

## A few words on each

**Alacritty** leaves out tabs and splits on purpose. Its makers say those are [best left to a window manager or tmux](https://github.com/alacritty/alacritty). If you already live in tmux, that's a strength.

**Ghostty** uses each system's own interface parts, so it feels at home on a Mac and on GNOME. It has no Windows app, and [none is planned](/blog/ghostty-on-windows/).

**iTerm2** has had years to collect features, and it shows, in a good way. It's only for Macs.

**kitty** invented the graphics and keyboard protocols that many other terminals now use. You set it up in a text file and can script nearly all of it.

**WezTerm** is set up in Lua and has its own multiplexer. Its last stable release is from February 2024, but its code still changes and there are nightly builds. Use one of those.

**Warp** calls itself an agentic development environment. Its code has been open since April 2026, under the AGPL and MIT licenses, while its cloud services aren't open.

**Windows Terminal** is the safe choice on Windows. It shows images with Sixel, and version 1.25 added kitty's keyboard protocol.

**Vanitty** has the same settings and [themes](/docs/themes/) on all three systems. You change them in a [settings tab](/docs/settings/) with a live preview, not in a config file. It can also [reopen your last session](/blog/restore-terminal-tabs/), with its tabs, splits, folders and text.

## When not to pick Vanitty

- **You want plugins or scripting.** There are none. kitty and WezTerm are great at both.
- **You need kitty's graphics or keyboard protocol.** Vanitty shows [Sixel and iTerm2 images](/blog/images-in-the-terminal/) only, and <kbd>Shift+Enter</kbd> sends a plain Enter.
- **You're on Linux on ARM.** Our Linux builds are for x86_64.
- **You want something with years behind it.** Our native version is from December 2026.
- **You look at pictures on Windows.** They [may not show up](/blog/images-in-the-terminal/#if-nothing-shows-up) in Vanitty there. Windows Terminal is the better choice for that.

## What about speed?

Published numbers for the same terminals disagree with each other, because the computers, settings and tests differ. We haven't run a fair comparison ourselves, so there's no chart here. Try two or three for a day. You'll notice a slow one, and if you don't, it doesn't matter.

[Install Vanitty](/docs/install/) if you'd like it to be one of them.
