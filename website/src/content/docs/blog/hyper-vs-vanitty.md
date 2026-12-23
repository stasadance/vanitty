---
title: Hyper vs Vanitty
description: "Hyper vs Vanitty compared: Electron vs native Rust, config, themes, plugins, features and maintenance."
head:
    - tag: title
      content: "Hyper vs Vanitty: terminal comparison"
---

Vanitty started as a port of Hyper, so they look and feel alike. Here's how they differ.

|                          | Hyper                                | Vanitty                                          |
| ------------------------ | ------------------------------------ | ------------------------------------------------ |
| Built with               | Electron (bundles Chromium)          | Rust and GPUI (native, no web view)              |
| Terminal engine          | xterm.js                             | `alacritty_terminal`, drawn on the GPU           |
| Last release             | 3.4.1, January 2023                  | Regular releases, updates itself                 |
| Platforms                | Windows, macOS, Linux                | Windows, macOS, Linux                            |
| Config                   | `.hyper.js` (JavaScript)             | Settings page and JSON file, imports Hyper's     |
| Keybindings              | `keymaps` in the config              | Editor in the settings, and a JSON file          |
| Themes                   | npm packages                         | Built in, with popular Hyper ones, plus JSON     |
| Plugins                  | npm packages with full system access | None                                             |
| Drag tabs to reorder     | No (its most-upvoted issue)          | Yes                                              |
| Theme picker             | No                                   | Yes                                              |
| Open file paths on click | No                                   | <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+Click             |
| Restore last session     | No                                   | Windows, tabs, splits, folders and terminal text |
| Saved layouts            | No                                   | Yes                                              |
| License                  | MIT                                  | MIT                                              |

## When to stay on Hyper

If you depend on a Hyper plugin that has no built-in replacement, or on a theme's custom CSS, Hyper is still the only place it runs.

## When to switch

If you mostly use Hyper for its look, a theme and a few settings, Vanitty gives you the same setup, maintained. It imports your config on first run: [How to move from Hyper to Vanitty](/blog/migrate-from-hyper/).
