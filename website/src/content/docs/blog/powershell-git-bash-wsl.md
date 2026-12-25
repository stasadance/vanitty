---
title: PowerShell, Git Bash and WSL in one window
description: "Use PowerShell, Command Prompt, Git Bash and every WSL system as tabs and splits in one Windows terminal. Vanitty finds them for you."
head:
    - tag: title
      content: "One Windows terminal for PowerShell, Git Bash and WSL"
---

Windows has a lot of shells. There's PowerShell and the newer PowerShell 7, Command Prompt, Git Bash if you installed Git, and a Linux system or two in WSL. Some open in windows of their own, each with other fonts, colors and shortcuts.

They can all be tabs in one window.

## Vanitty finds them for you

Start [Vanitty](/) and click the arrow next to the new tab button. The menu lists what it found:

- PowerShell and PowerShell 7
- Command Prompt
- Git Bash
- every WSL system, under its own name

There's nothing to add or edit. If you install another WSL system later, it shows up the next time you start Vanitty.

![The Profiles page of the settings, with a list of shells and servers](../../../assets/shots/profiles.png)

## Pick the one you start with

Open the settings with <kbd>Ctrl+,</kbd>, go to **Profiles**, and choose yours under **Default profile**. New windows, tabs and splits use it from then on.

## Make them look different

It's easy to type a Linux command into PowerShell when both are black. Pick a profile under **Scope** at the top of the Appearance page, then choose a theme. Now only that shell has it.

## Use them side by side

**Split Right** (<kbd>Ctrl+Shift+D</kbd>) and **Split Down** (<kbd>Ctrl+Shift+E</kbd>) put shells next to each other. You could have your server running in Ubuntu on one side and Git Bash on the other.

## Useful commands between the two worlds

Open the current Linux folder in File Explorer, from WSL:

```sh
explorer.exe .
```

Run one Linux command from PowerShell:

```powershell
wsl ls -la
```

See which WSL systems you have, and which are running:

```powershell
wsl --list --verbose
```

Start one of them [as another user](https://learn.microsoft.com/en-us/windows/wsl/basic-commands), such as `root`:

```powershell
wsl --distribution Ubuntu --user root
```

If you use that last one a lot, make it a profile. Set **Shell** to `wsl.exe` and **Arguments** to `--distribution`, `Ubuntu`, `--user` and `root`, one at a time.

## How it compares to Windows Terminal

Windows Terminal is good, and it also adds PowerShell and WSL by itself. Git Bash is one you may have to [add in its settings file](https://learn.microsoft.com/en-us/windows/terminal/dynamic-profiles).

Vanitty makes more sense if you also use a Mac or Linux and want the [same terminal everywhere](/blog/cross-platform-terminal/), or if you want your [tabs, splits and their text back](/blog/restore-terminal-tabs/) after a restart.

One thing to know: on Windows, new tabs open in the profile's folder, not in the one you're in. That only works on macOS and Linux for now.

## Install

```powershell
irm https://vanitty.dev/install.ps1 | iex
```

It installs for your user, so there's no admin prompt. There are also `.exe` and `.msi` downloads. See [Install](/docs/install/).
