---
title: "From Tauri to GPUI: what changed in Vanitty"
description: "Vanitty replaced its Tauri web view with a native Rust interface on GPUI. What changed, what got bigger, what broke and what we haven't measured."
head:
    - tag: title
      content: "Tauri to GPUI: rewriting a terminal's interface in native Rust"
---

Until December 2026, Vanitty was a [Tauri](https://tauri.app) app: Rust underneath, with an interface in React and xterm.js running in the system's web view. Version 26.12.16 replaced all of that with native Rust on [GPUI](https://gpui.rs), the UI framework made for the Zed editor.

This is what we learned, including the parts that didn't get better.

## What a web view means for a terminal

Tauri doesn't bundle Chromium like Electron does. It uses the browser engine the system has: WebView2 on Windows, WebKit on macOS and WebKitGTK on Linux. So one interface runs in three engines, and each one's problems become yours.

Two of ours, both on Linux:

- On NVIDIA cards, we needed 280 lines of our own code to draw at the monitor's refresh rate.
- The AppImage had to include GStreamer, a whole media framework, because playing the bell sound crashed WebKit without it.

Neither has anything to do with terminals, and both are gone now.

## What replaced it

- **[GPUI](https://crates.io/crates/gpui) 0.3** opens the windows and draws everything on the GPU: Metal on macOS, Direct3D 11 on Windows, and Vulkan or OpenGL on Linux.
- **[gpui-kit](https://github.com/longbridge/gpui-kit)** has ready-made interface parts, such as buttons and text fields.
- **[`alacritty_terminal`](https://crates.io/crates/alacritty_terminal)**, the library behind Alacritty, reads what programs print and keeps the screen.

The part in between is ours: turning a grid of characters into something the GPU draws. It keeps the shaped text of each row, so a row that comes back unchanged isn't worked out again. It also draws box and Powerline characters itself, so lines join up at any line height.

## The downloads mostly got bigger

You might expect a native app to be smaller. For us that was true once:

| Download             | Tauri (26.12.12) | GPUI (26.12.16) |
| -------------------- | ---------------: | --------------: |
| Linux AppImage       |          99.9 MB |         23.3 MB |
| Linux `.deb`         |          10.5 MB |         23.9 MB |
| Linux `.rpm`         |          10.5 MB |         13.7 MB |
| macOS `.dmg`         |          19.9 MB |         35.7 MB |
| Windows setup `.exe` |           9.2 MB |         10.2 MB |
| Windows `.msi`       |          10.2 MB |         18.4 MB |

The AppImage shrank because it no longer carries a copy of WebKit. The others never did, as they used the one on your system. Now they bring their own renderer instead.

## Drawing at your monitor's speed

Shortly before the release, we found our own code waiting 6 ms between updates. That capped output at about 166 updates a second, whatever the screen could do. Now each update waits for the window's next frame.

We tested that on a virtual Linux screen, without a graphics card. A small window with one changing number drew 61 times a second on a 60 Hz screen, and 400 times on a 500 Hz one. That shows it follows the screen. It doesn't tell you how fast it is on your computer.

## What we haven't measured

We have no before-and-after numbers for memory, startup or typing delay, so we don't claim any. Another team does: [Cap](https://cap.so/blog/rebuilding-cap-in-gpui) moved its screen recorder from Tauri to GPUI, and reported 77% less CPU and 88% less memory while playing a recording in its editor. A video editor isn't a terminal, so don't expect the same here.

## What broke

- **The first release published nothing.** Packing the Linux AppImage and the Windows `.msi` both failed. Our checks on pull requests had never built an installer, so nothing warned us. Now every pull request builds the Windows and Linux installers.
- **Early test builds had silly bugs.** The one we remember best is a tab's ✕ that disappeared when you pointed at it.
- **Old versions had to find the new one.** The updater kept the same signing key and file format, so that installed copies could update across the rewrite. Our checks install the last Tauri version on Windows, update it, start it and uninstall it.

## What we dropped, and what's new

JavaScript plugins, custom CSS and themes from npm needed a browser, so they're gone. The 29 themes that ship with Vanitty are only data: colors, with nothing to run.

New are a [settings tab](/docs/settings/) for every option with a live preview, a [menu](/docs/basics/) that searches every command, and themes that color the whole window.

## Should you do the same?

GPUI's interface can still change between versions, and it has far fewer ready-made parts than the web. If your app is mostly forms and text, a web view is still a good choice. If it redraws a dense grid all day, as a terminal does, drawing it yourself is worth a look.

The code is [on GitHub](https://github.com/stasadance/vanitty) under the MIT license. To try it, see [Install](/docs/install/).
