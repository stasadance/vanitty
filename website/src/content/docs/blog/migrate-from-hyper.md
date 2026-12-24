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

The first time it runs, Vanitty looks for your Hyper config, `.hyper.js` or Hyper 4's `hyper.json`, and brings over:

- your settings, such as the font, cursor, padding and shell
- your keyboard shortcuts
- your theme, if Vanitty has its own version of it

A notice tells you what was imported and anything it skipped. You can run it again later from the settings.

## 3. Check your themes

Vanitty doesn't run Hyper's theme packages, but has its own versions of popular ones built in, such as Snazzy, Dracula and Nord. If your `plugins` list names one of those, you get the matching theme.

Otherwise, pick another from the gallery in the settings, and [change any color](/docs/themes/#change-the-colors) you like. Custom CSS doesn't carry over.

## 4. Replace other plugins

Hyper plugins don't run in Vanitty, and the import notice lists the ones it skipped. Check the [feature list](/docs/) first, since a lot is built in, including some of Hyper's most-requested features:

- Drag tabs to reorder them
- A theme gallery in the settings
- <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+Click to open file paths
- Ligatures with the bundled FiraCode Nerd Font Mono
- Copying to your clipboard from tmux, vim and remote shells (OSC 52)
- Profiles, reopening your last session, and saved layouts

If something you need is missing, [open an issue](https://github.com/stasadance/vanitty/issues).

## 5. Things that work differently

- You change [settings](/docs/settings/) in a tab instead of a JavaScript file.
- You change [shortcuts](/docs/keybindings/) there too, by pressing the new keys.
- The `hyper` CLI is replaced by `vanitty`. See [Command line](/docs/command-line/).
