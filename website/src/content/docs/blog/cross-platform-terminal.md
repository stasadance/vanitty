---
title: One terminal for Windows, macOS and Linux
description: "Vanitty is a free cross-platform terminal emulator. Use the same settings, themes and keybindings on Windows, macOS and Linux."
head:
    - tag: title
      content: "Cross-platform terminal emulator for Windows, macOS and Linux: Vanitty"
---

If you work on more than one operating system, you probably use a different terminal on each: Windows Terminal at work, iTerm2 or Terminal.app on a Mac, whatever your Linux desktop ships with. Each has its own settings, themes and shortcuts.

Vanitty runs on all three, so you set it up once.

## The same setup everywhere

- **Same settings.** The settings tab is the same on every system, with a control for every option.
- **Take them with you.** Your settings are in one folder. [Copy it](/docs/settings/#move-your-settings-to-another-computer) to set up another computer.
- **Same font everywhere.** Vanitty ships with FiraCode Nerd Font Mono, so prompts, icons and ligatures look the same without installing fonts on each machine.
- **Same themes.** 29 built-in themes, picked in the settings.

## Different shells, one place

Profiles let each tab run a different shell with its own arguments, environment and colors. On Windows, Vanitty finds PowerShell, PowerShell 7, Command Prompt, Git Bash and each WSL distro on its own and lists them in the new tab menu.

You can add your own too, such as one for each server. See [Profiles](/docs/profiles/).

## Install

```sh
# macOS and Linux
curl -fsSL https://vanitty.dev/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://vanitty.dev/install.ps1 | iex
```

There are also `.deb`, `.rpm`, AppImage, `.dmg`, `.msi` and `.exe` downloads. See [Install](/docs/install/).
