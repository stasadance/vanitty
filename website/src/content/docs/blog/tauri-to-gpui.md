---
title: "From Tauri to GPUI: what changed in Vanitty"
description: "Vanitty replaced its Tauri web view with a native Rust interface on GPUI. How it's built now, and what's new."
head:
    - tag: title
      content: "Tauri to GPUI: rewriting a terminal's interface in native Rust"
---

Vanitty is a native app as of version 26.12.16. It used to be a [Tauri](https://tauri.app) app, with a React and xterm.js interface in a web view on top of Rust. Now the interface is Rust as well, built on [GPUI](https://gpui.rs), the framework behind the Zed editor.

## Why not a web view

Tauri uses the browser engine that comes with the system, which means WebView2 on Windows, WebKit on macOS and WebKitGTK on Linux. That's three engines to support for one interface, and a lot of browser between a program's output and the screen.

On Linux, the AppImage also had to carry its own copy of WebKit. Without it, that download went from 99.9 MB to 23.3 MB.

## The new stack

[GPUI](https://crates.io/crates/gpui) 0.3 draws with Metal on macOS, Direct3D 11 on Windows, and Vulkan or OpenGL on Linux. Buttons, text fields and the like come from [gpui-kit](https://github.com/longbridge/gpui-kit). [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal) parses the output and holds the grid.

The code that draws the grid is Vanitty's own. It caches the shaped glyphs of each row by content, so scrolling doesn't shape the same text twice. Box-drawing and Powerline characters are drawn as shapes instead of glyphs, because fonts leave gaps between them at larger line heights. New output waits for the window's next frame, so it follows the monitor's refresh rate.

## New in this version

Every option is in a [settings tab](/docs/settings/) with a live preview, and the [menu](/docs/basics/) searches all commands. The 29 built-in themes color the whole window, including the tabs and settings.

Themes contain only colors now. JavaScript plugins, custom CSS and npm themes went away with the web view.

## Is GPUI worth it?

For something that redraws a grid of text all day, yes. For an app made of forms, stay with a web view: GPUI is at 0.3, its API still changes, and you'll build things yourself that a browser gives you for free.

The code is on [GitHub](https://github.com/stasadance/vanitty).
