---
title: "From Tauri to GPUI: what changed in Vanitty"
description: "Vanitty replaced its Tauri web view with a native Rust interface on GPUI. What changed, what got bigger, and what broke."
head:
    - tag: title
      content: "Tauri to GPUI: rewriting a terminal's interface in native Rust"
---

Vanitty 26.12.16 has no web view. Up to 26.12.12 it was a [Tauri](https://tauri.app) app, with a React and xterm.js interface on top of Rust. The interface is now Rust as well, built on [GPUI](https://gpui.rs), the framework behind the Zed editor.

## Trouble with the web view

Tauri uses the browser engine that comes with the system, which means WebView2 on Windows, WebKit on macOS and WebKitGTK on Linux. On Linux, drawing at the monitor's refresh rate on NVIDIA cards took 280 lines of workaround. Playing the bell crashed WebKitGTK in the AppImage until GStreamer, a complete media framework, was bundled to play one short MP3.

## The new stack

[GPUI](https://crates.io/crates/gpui) 0.3 draws with Metal on macOS, Direct3D 11 on Windows, and Vulkan or OpenGL on Linux. Buttons, text fields and the like come from [gpui-kit](https://github.com/longbridge/gpui-kit). [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal) parses the output and holds the grid.

The code that draws the grid is Vanitty's own. It caches the shaped glyphs of each row by content, so scrolling doesn't shape the same text twice. Box-drawing and Powerline characters are drawn as shapes instead of glyphs, because fonts leave gaps between them at larger line heights.

## Download sizes

| Download             | Tauri (26.12.12) | GPUI (26.12.16) |
| -------------------- | ---------------: | --------------: |
| Linux AppImage       |          99.9 MB |         23.3 MB |
| Linux `.deb`         |          10.5 MB |         23.9 MB |
| Linux `.rpm`         |          10.5 MB |         13.7 MB |
| macOS `.dmg`         |          19.9 MB |         35.7 MB |
| Windows setup `.exe` |           9.2 MB |         10.2 MB |
| Windows `.msi`       |          10.2 MB |         18.4 MB |

The AppImage used to contain a copy of WebKit. Everything else relied on the system's web view and has grown, since the renderer is now in the app.

## Frame rate

Until shortly before the release, a 6 ms wait between updates capped output at about 166 per second. Vanitty now waits for the window's next frame instead, so output follows the monitor's refresh rate.

[Cap](https://cap.so/blog/rebuilding-cap-in-gpui), a screen recorder that made the same move, measured 77% less CPU and 88% less memory during playback in its editor.

## The release that didn't ship

The first attempt to release this published nothing. The AppImage tool rejected a file with the wrong permissions, and the Windows `.msi` failed because its shortcut keys were in the wrong part of the registry. Pull requests had never built the installers, so nothing caught it earlier. They build the Windows and Linux ones now.

Updating was the other risk. Installed copies had to accept an update to a completely different app, so Tauri's signing key and update file format had to stay. A check on every pull request installs 26.12.12 on Windows, updates it to the new build, starts it and uninstalls it.

## Removed

JavaScript plugins, custom CSS and npm themes needed a browser and are gone. There are 29 built-in themes, and they contain only colors. The [settings tab](/docs/settings/) and the searchable [menu](/docs/basics/) are new.

## Is GPUI worth it?

For something that redraws a grid of text all day, yes. For an app made of forms, stay with a web view: GPUI is at 0.3, its API still changes, and you'll build things yourself that a browser gives you for free.

The code is on [GitHub](https://github.com/stasadance/vanitty).
