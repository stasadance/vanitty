---
title: How to move from Hyper to Vanitty
description: "Move from Hyper to Vanitty in a minute: your .hyper.js or hyper.json settings, themes and keymaps are imported on first run."
head:
    - tag: title
      content: "Migrate from Hyper terminal to Vanitty: config, themes and keymaps"
---

Vanitty reads your Hyper config on first run, so most people don't have to do anything. Here's what happens and what to check.

## 1. Install Vanitty

```sh
# macOS and Linux
curl -fsSL https://vanitty.dev/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://vanitty.dev/install.ps1 | iex
```

You can keep Hyper installed. Vanitty only reads its config and never changes it.

## 2. Open Vanitty

On first run it looks for your Hyper config, `.hyper.js` or Hyper 4's `hyper.json`. If it finds one, it writes two files to `~/.config/vanitty` (`%APPDATA%\Vanitty` on Windows):

- `settings.json` with your Hyper `config`. Option names are the same, so `fontSize`, `fontFamily`, `cursorShape`, `padding`, `shell` and the rest carry over as is.
- `keybindings.json` with your Hyper `keymaps`, in a VS Code-style format.

A notice tells you what was imported and anything it skipped. You can run it again later from the settings window.

## 3. Check your themes

Vanitty doesn't run Hyper's theme packages, but has its own versions of popular ones built in, such as Snazzy, Dracula and Nord. If your `plugins` list names one of those, you get the matching theme.

Otherwise, pick another from the gallery in the settings window, or put your colors in a [theme file](/docs/themes/). The `css` and `termCSS` options have no effect.

## 4. Replace other plugins

Hyper plugins don't run in Vanitty, and the import notice lists the ones it skipped. Check the [feature list](/docs/) first, since a lot is built in, including some of Hyper's most-requested features:

- Drag tabs to reorder them
- A theme gallery in the settings window
- <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+Click to open file paths
- Ligatures with the bundled FiraCode Nerd Font Mono
- Copying to your clipboard from tmux, vim and remote shells (OSC 52)
- Profiles, reopening your last session, and saved layouts

If something you need is missing, [open an issue](https://github.com/stasadance/vanitty/issues).

## 5. Things that work differently

- You change settings in a window, and they're saved as JSON, not JavaScript.
- Keybindings have their own page there, and their own file, `keybindings.json`. Command names are Hyper's, and `"-tab:new"` removes a default. See [Keybindings](/docs/keybindings/).
- The `hyper` CLI is replaced by `vanitty`. See [Command line](/docs/command-line/).
